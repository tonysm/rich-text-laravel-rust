//! `rich-text:install`, which sets up an editor in an application's frontend.

use std::fs;
use std::path::{Path, PathBuf};

use laravel::ErrorContext as _;
use laravel::console::{Console, clap};
use laravel::process::Process;

use crate::config::RichTextConfig;

/// Install a rich text editor: its npm package, and the JavaScript and styles that start it, and the agent skills.
#[derive(clap::Parser)]
#[command(name = "rich-text:install")]
pub(crate) struct Install {
    /// The editor to install, instead of the configured one.
    #[arg(long)]
    editor: Option<Choice>,
    /// Replace `resources/js/libs/{lexxy,trix}.js` if it exists.
    #[arg(long)]
    force: bool,
    /// Don't install the npm package.
    #[arg(long)]
    no_install: bool,
    /// Don't publish the agent skills.
    #[arg(long)]
    without_skills: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
enum Choice {
    Lexxy,
    Trix,
}

impl Choice {
    fn of(name: &str) -> Option<Self> {
        [Self::Lexxy, Self::Trix]
            .into_iter()
            .find(|editor| editor.name() == name)
    }

    fn name(self) -> &'static str {
        match self {
            Self::Lexxy => "lexxy",
            Self::Trix => "trix",
        }
    }

    fn package(self) -> &'static str {
        match self {
            Self::Lexxy => "@37signals/lexxy",
            Self::Trix => "trix",
        }
    }

    fn script(self, attachment_tag: &str) -> String {
        match self {
            Self::Lexxy => include_str!("../resources/js/lexxy.js").replace("{attachment_tag}", attachment_tag),
            Self::Trix => include_str!("../resources/js/trix.js").to_owned(),
        }
    }
}

#[laravel::console::command]
impl Install {
    async fn handle(self, console: &mut Console) -> laravel::Result<u8> {
        let config = laravel::config();
        let rich_text = config.section::<RichTextConfig>();
        let base = config.app.base_path.clone();
        let js = config.app.resource_path("js");
        let show = |path: &Path| path.strip_prefix(&base).unwrap_or(path).display().to_string();

        let Some(editor) = self.editor.or_else(|| Choice::of(&rich_text.editor)) else {
            console.error(format!(
                "The configured editor is \"{}\", which this command can't install. Pass --editor=lexxy or --editor=trix.",
                rich_text.editor
            ));
            return Ok(1);
        };

        let Some(entry) = entry(&js) else {
            console.error(
                "Couldn't find resources/js/app.ts, app.tsx, app.js or app.jsx. Create one, then run \
                 `rich-text:install` again.",
            );
            return Ok(1);
        };

        let script = js.join(format!("libs/{}.js", editor.name()));
        if script.exists() && !self.force {
            console.info(format!(
                "Skipped {}: it exists. Pass --force to replace it.",
                show(&script)
            ));
        } else {
            write(&script, &editor.script(&rich_text.attachment_tag))?;
            console.info(format!("Wrote {}", show(&script)));
        }

        match with_import(&read(&entry)?, &format!("./libs/{}", editor.name())) {
            Some(updated) => {
                write(&entry, &updated)?;
                console.info(format!("Updated {}", show(&entry)));
            }
            None => console.info(format!("Skipped {}: it imports the editor already.", show(&entry))),
        }

        if editor.name() != rich_text.editor {
            for file in [".env", ".env.example"].map(|file| base.join(file)) {
                if file.is_file() {
                    write(&file, &with_variable(&read(&file)?, "RICH_TEXT_EDITOR", editor.name()))?;
                    console.info(format!("Updated {}", show(&file)));
                }
            }
        }

        if !self.without_skills {
            crate::skills::publish(&base, console)?;
        }

        if !self.no_install {
            let command = add_command(&base, editor.package());
            console.step(format!("Running `{}`...", command.join(" ")));

            let quiet = console.is_quiet();
            let result = Process::new(command.clone())
                .path(&base)
                .forever()
                .on_output(move |output| {
                    if !quiet {
                        eprint!("{}", output.text());
                    }
                })
                .run()
                .await?;

            if result.failed() {
                console.error(format!(
                    "`{}` failed. Run it yourself to finish installing.",
                    command.join(" ")
                ));
                return Ok(1);
            }
        }

        console.success("Rich text installed.");
        console.note(
            "Next steps",
            "Run the migrations with `laravel migrate`.\nAdd `rich_text_styles()` to your layout, and \
             `rich_text_input(..)` to a form.",
        );

        Ok(0)
    }
}

fn entry(js: &Path) -> Option<PathBuf> {
    ["app.ts", "app.tsx", "app.js", "app.jsx"]
        .iter()
        .map(|file| js.join(file))
        .find(|path| path.is_file())
}

fn read(path: &Path) -> laravel::Result<String> {
    fs::read_to_string(path).with_context(|| format!("failed to read `{}`", path.display()))
}

fn write(path: &Path, contents: &str) -> laravel::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).with_context(|| format!("failed to create `{}`", parent.display()))?;
    }

    fs::write(path, contents).with_context(|| format!("failed to write `{}`", path.display()))
}

/// The command that adds an npm package, with the package manager of the application's lockfile.
fn add_command(base: &Path, package: &str) -> Vec<String> {
    let has = |file: &str| base.join(file).is_file();

    let (program, verb) = if has("pnpm-lock.yaml") {
        ("pnpm", "add")
    } else if has("yarn.lock") {
        ("yarn", "add")
    } else if has("bun.lock") || has("bun.lockb") {
        ("bun", "add")
    } else {
        ("npm", "install")
    };

    [program, verb, package].map(str::to_owned).to_vec()
}

/// Adds an import after the file's last one, with a semicolon if that one has one. Returns `None`
/// when the module is imported already.
fn with_import(source: &str, module: &str) -> Option<String> {
    let is_imported = ["", ".js"].iter().any(|extension| {
        ['\'', '"']
            .iter()
            .any(|quote| source.contains(&format!("{quote}{module}{extension}{quote}")))
    });

    if is_imported {
        return None;
    }

    let mut lines: Vec<&str> = source.lines().collect();
    let mut after = 0;
    let mut in_import = false;

    for (index, line) in lines.iter().enumerate() {
        let line = line.trim_start();
        in_import |= line.starts_with("import ") || line.starts_with("import{");

        // An import ends at its module, which may come lines after `import {`...
        let ends = line.contains(" from ") || ["} from", "import '", "import \""].iter().any(|s| line.starts_with(s));

        if in_import && ends {
            in_import = false;
            after = index + 1;
        }
    }

    let bare = after > 0 && !lines[after - 1].trim_end().ends_with(';');
    let import = format!("import '{module}'{}", if bare { "" } else { ";" });

    if after == 0 && !lines.is_empty() {
        lines.insert(0, "");
    }
    lines.insert(after, &import);

    Some(lines.join("\n") + "\n")
}

/// Sets a variable in a `.env` file.
fn with_variable(source: &str, name: &str, value: &str) -> String {
    let variable = format!("{name}={value}");
    let is_set = |line: &str| line.split_once('=').is_some_and(|(key, _)| key.trim() == name);
    let mut lines: Vec<&str> = source.lines().collect();

    match lines.iter_mut().find(|line| is_set(line)) {
        Some(line) => *line = &variable,
        None => lines.extend(["", &*variable]),
    }

    lines.join("\n") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_go_after_the_last_one() {
        for (source, expected) in [
            ("", "import './x';\n"),
            ("go();\n", "import './x';\n\ngo();\n"),
            ("import 'a'\ngo()\n", "import 'a'\nimport './x'\ngo()\n"),
            (
                "import {\n    a,\n} from 'a';\n\ngo();\n",
                "import {\n    a,\n} from 'a';\nimport './x';\n\ngo();\n",
            ),
        ] {
            assert_eq!(with_import(source, "./x").as_deref(), Some(expected));
            assert_eq!(with_import(expected, "./x"), None);
        }

        assert_eq!(with_import("import \"./x.js\"", "./x"), None);
    }

    #[test]
    fn variables_are_replaced_or_added() {
        assert_eq!(with_variable("A=1\n", "B", "2"), "A=1\n\nB=2\n");
        assert_eq!(with_variable("B=1\nAB=1\n", "B", "2"), "B=2\nAB=1\n");
    }
}
