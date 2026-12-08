//! `rich-text:skills`, which publishes the agent skills in `app-skills/` to an application's
//! `.agents/skills/`, and the Rich Text Laravel section of its `AGENTS.md`.

use std::path::Path;

use laravel::ErrorContext as _;
use laravel::console::{Console, clap};

/// The skills, by name, each with its `SKILL.md`. The docs they point to stay in the installed
/// crate, where `docs-path.mjs` finds them.
const SKILLS: [(&str, &str); 2] = [
    (
        "rich-text-basics",
        include_str!("../app-skills/rich-text-basics/SKILL.md"),
    ),
    (
        "rich-text-attachables",
        include_str!("../app-skills/rich-text-attachables/SKILL.md"),
    ),
];

/// The script that prints the directory of the installed crate's docs.
const SCRIPT: (&str, &str) = (
    "rich-text-basics/scripts/docs-path.mjs",
    include_str!("../app-skills/rich-text-basics/scripts/docs-path.mjs"),
);

/// The section of `AGENTS.md` that points agents to the skills.
const GUIDELINE: &str = include_str!("../app-skills/guideline.md");

/// What every managed `SKILL.md` contains, so stale ones can be told from the application's own.
const MANAGED: &str = "<!-- Managed by rich-text-laravel.";

const BLOCK_START: &str = "<!-- rich-text-laravel -->";
const BLOCK_END: &str = "<!-- /rich-text-laravel -->";

/// Publish the rich text agent skills to `.agents/skills/`, replacing older versions.
#[derive(clap::Parser)]
#[command(name = "rich-text:skills")]
pub(crate) struct Skills;

#[laravel::console::command]
impl Skills {
    async fn handle(self, console: &mut Console) -> laravel::Result<()> {
        publish(&laravel::config().app.base_path, console)
    }
}

/// Writes the skills and the `AGENTS.md` section to the application at `base`, and removes the
/// managed skills this version no longer ships.
pub(crate) fn publish(base: &Path, console: &mut Console) -> laravel::Result<()> {
    let show = |path: &Path| path.strip_prefix(base).unwrap_or(path).display().to_string();
    let skills = base.join(".agents/skills");

    for (name, contents) in SKILLS {
        let path = skills.join(name).join("SKILL.md");
        report(console, &show(&path), sync(&path, contents)?);
    }

    let script = skills.join(SCRIPT.0);
    report(console, &show(&script), sync(&script, SCRIPT.1)?);

    for stale in stale_skills(&skills)? {
        std::fs::remove_dir_all(&stale).with_context(|| format!("failed to remove `{}`", stale.display()))?;
        console.info(format!(
            "Removed {}: rich-text-laravel no longer ships it.",
            show(&stale)
        ));
    }

    let agents = base.join("AGENTS.md");
    if agents.is_file() {
        let contents = read(&agents)?;
        match with_block(&contents) {
            Some(updated) => {
                write(&agents, &updated)?;
                console.info("Updated the Rich Text Laravel section of AGENTS.md");
            }
            None => console.info("Skipped AGENTS.md: its Rich Text Laravel section is up to date."),
        }
    } else {
        console.warn("Couldn't find AGENTS.md, so agents won't hear about the rich text skills unless your instructions mention them.");
    }

    Ok(())
}

/// What writing a file did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Written,
    Updated,
    Unchanged,
}

/// Writes `contents` to `path` unless it holds them already.
fn sync(path: &Path, contents: &str) -> laravel::Result<Outcome> {
    let outcome = match std::fs::read_to_string(path) {
        Ok(existing) if existing == contents => return Ok(Outcome::Unchanged),
        Ok(_) => Outcome::Updated,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Outcome::Written,
        Err(error) => return Err(error).with_context(|| format!("failed to read `{}`", path.display())),
    };
    write(path, contents)?;
    Ok(outcome)
}

fn report(console: &mut Console, path: &str, outcome: Outcome) {
    match outcome {
        Outcome::Written => console.info(format!("Wrote {path}")),
        Outcome::Updated => console.info(format!("Updated {path}")),
        Outcome::Unchanged => console.info(format!("Skipped {path}: it's up to date.")),
    }
}

/// The `rich-text-*` skill folders that rich-text-laravel wrote but no longer ships. Folders without the
/// managed marker are the application's own, and stay.
fn stale_skills(skills: &Path) -> laravel::Result<Vec<std::path::PathBuf>> {
    let Ok(entries) = std::fs::read_dir(skills) else {
        return Ok(Vec::new());
    };

    let mut stale = Vec::new();
    for entry in entries {
        let entry = entry.with_context(|| format!("failed to read `{}`", skills.display()))?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if !name.starts_with("rich-text-") || SKILLS.iter().any(|(skill, _)| *skill == name) {
            continue;
        }
        let managed = std::fs::read_to_string(entry.path().join("SKILL.md")).is_ok_and(|skill| skill.contains(MANAGED));
        if managed {
            stale.push(entry.path());
        }
    }
    stale.sort();
    Ok(stale)
}

/// `contents` with the Rich Text Laravel section replaced, or added at the end, or `None` when it's
/// up to date.
fn with_block(contents: &str) -> Option<String> {
    let block = format!("{BLOCK_START}\n{}\n{BLOCK_END}", GUIDELINE.trim_end());

    let updated = match (contents.find(BLOCK_START), contents.find(BLOCK_END)) {
        (Some(start), Some(end)) if start < end => {
            format!("{}{block}{}", &contents[..start], &contents[end + BLOCK_END.len()..])
        }
        _ if contents.trim().is_empty() => format!("{block}\n"),
        _ => format!("{}\n\n{block}\n", contents.trim_end()),
    };

    (updated != contents).then_some(updated)
}

fn read(path: &Path) -> laravel::Result<String> {
    std::fs::read_to_string(path).with_context(|| format!("failed to read `{}`", path.display()))
}

fn write(path: &Path, contents: &str) -> laravel::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).with_context(|| format!("failed to create `{}`", parent.display()))?;
    }
    std::fs::write(path, contents).with_context(|| format!("failed to write `{}`", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_skill_is_managed_and_named_after_its_folder() {
        for (name, contents) in SKILLS {
            assert!(contents.contains(MANAGED), "{name} lacks the managed marker");
            assert!(
                contents.contains(&format!("\nname: {name}\n")),
                "{name}'s front matter names another skill"
            );
        }
    }

    #[test]
    fn the_section_is_added_once_and_replaced_in_place() {
        let added = with_block("# App\n\nNotes.\n").unwrap();
        assert!(added.starts_with("# App\n\nNotes.\n\n<!-- rich-text-laravel -->\n## Rich Text Laravel\n"));
        assert!(added.ends_with("<!-- /rich-text-laravel -->\n"));
        assert_eq!(with_block(&added), None);

        let old = "# App\n\n<!-- rich-text-laravel -->\nOld.\n<!-- /rich-text-laravel -->\n\n## More\n";
        let replaced = with_block(old).unwrap();
        assert!(replaced.starts_with("# App\n\n<!-- rich-text-laravel -->\n## Rich Text Laravel\n"));
        assert!(replaced.ends_with("<!-- /rich-text-laravel -->\n\n## More\n"));
        assert!(!replaced.contains("Old."));
    }
}
