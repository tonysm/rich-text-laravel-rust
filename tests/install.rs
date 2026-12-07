use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use laravel::Application;
use laravel::process::{self, ProcessFake};
use laravel::testing::TestCommandResult;
use laravel::testing::prelude::*;
use rich_text::RichTextServiceProvider;

const ENTRY: &str = "import '../css/app.css';\nimport { go } from './go';\n\ngo();\n";

/// A temporary application folder, removed when dropped.
struct Project(PathBuf);

impl Project {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let name = format!(
            "rich-text-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        let project = Self(std::env::temp_dir().join(name));
        project.write("resources/js/app.tsx", ENTRY);
        project
    }

    fn write(&self, path: &str, contents: &str) {
        let path = self.0.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, contents).unwrap();
    }

    fn read(&self, path: &str) -> String {
        std::fs::read_to_string(self.0.join(path)).unwrap()
    }

    fn app(&self, env: &[(&str, &str)]) -> Application {
        let builder = Application::configure()
            .for_testing(&self.0)
            .with_env("DATABASE_URL", "sqlite::memory:")
            .with_providers(|providers| {
                providers.add(RichTextServiceProvider::new());
            });

        env.iter()
            .fold(builder, |builder, (name, value)| builder.with_env(*name, *value))
            .create()
    }

    async fn run(&self, command: &str, env: &[(&str, &str)], check: impl FnOnce(&ProcessFake, &TestCommandResult)) {
        let app = self.app(env);

        app.scope(async || {
            let processes = process::fake();
            let result = app.command(command).await;
            check(&processes, &result);
        })
        .await;
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[tokio::test]
async fn installs_lexxy() {
    let project = Project::new();
    project.write(".env", "APP_NAME=x\n");

    project
        .run("rich-text:install", &[], |processes, result| {
            result.assert_successful();
            processes.assert_ran("npm install @37signals/lexxy");
        })
        .await;

    let script = project.read("resources/js/libs/lexxy.js");
    assert!(script.contains("attachmentTagName: 'rich-text-attachment'"), "{script}");
    assert_eq!(
        project.read("resources/js/app.tsx"),
        "import '../css/app.css';\nimport { go } from './go';\nimport './libs/lexxy';\n\ngo();\n"
    );
    assert_eq!(project.read(".env"), "APP_NAME=x\n");
}

#[tokio::test]
async fn installs_trix() {
    let project = Project::new();
    project.write(".env", "APP_NAME=x\nRICH_TEXT_EDITOR=lexxy\n");
    project.write(".env.example", "APP_NAME=x\n");
    project.write("pnpm-lock.yaml", "");

    project
        .run("rich-text:install --editor=trix", &[], |processes, result| {
            result.assert_successful();
            processes.assert_ran("pnpm add trix");
        })
        .await;

    assert!(project.read("resources/js/libs/trix.js").contains("import 'trix';"));
    assert!(project.read("resources/js/app.tsx").contains("import './libs/trix';"));
    assert_eq!(project.read(".env"), "APP_NAME=x\nRICH_TEXT_EDITOR=trix\n");
    assert_eq!(project.read(".env.example"), "APP_NAME=x\n\nRICH_TEXT_EDITOR=trix\n");
}

#[tokio::test]
async fn installs_the_configured_editor() {
    let project = Project::new();
    project.write(".env", "RICH_TEXT_EDITOR=trix\n");

    project
        .run(
            "rich-text:install",
            &[("RICH_TEXT_EDITOR", "trix")],
            |processes, result| {
                result.assert_successful();
                processes.assert_ran("npm install trix");
            },
        )
        .await;
}

#[tokio::test]
async fn lexxy_uses_the_configured_tag() {
    let project = Project::new();

    project
        .run(
            "rich-text:install",
            &[("RICH_TEXT_ATTACHMENT_TAG", "my-tag")],
            |_, result| {
                result.assert_successful();
            },
        )
        .await;

    assert!(project.read("resources/js/libs/lexxy.js").contains("'my-tag'"));
}

#[tokio::test]
async fn files_are_only_replaced_when_forced() {
    let project = Project::new();
    project.write("resources/js/libs/lexxy.js", "mine");

    let no_install = "rich-text:install --no-install";
    project
        .run(no_install, &[], |processes, result| {
            result.assert_successful();
            processes.assert_nothing_ran();
        })
        .await;
    let entry = project.read("resources/js/app.tsx");
    assert_eq!(project.read("resources/js/libs/lexxy.js"), "mine");

    project
        .run(&format!("{no_install} --force"), &[], |_, result| {
            result.assert_successful();
        })
        .await;
    assert_ne!(project.read("resources/js/libs/lexxy.js"), "mine");
    assert_eq!(project.read("resources/js/app.tsx"), entry);
}

#[tokio::test]
async fn it_needs_an_entry_point() {
    let project = Project::new();
    std::fs::remove_file(project.0.join("resources/js/app.tsx")).unwrap();

    project
        .run("rich-text:install", &[], |processes, result| {
            result.assert_failed();
            processes.assert_nothing_ran();
        })
        .await;
}
