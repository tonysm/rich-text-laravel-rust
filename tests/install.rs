#[path = "common/project.rs"]
mod project;

use project::Project;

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

#[tokio::test]
async fn it_publishes_the_agent_skills() {
    let skill = ".agents/skills/rich-text-basics/SKILL.md";

    let project = Project::new();
    project
        .run("rich-text:install --without-skills", &[], |_, result| {
            result.assert_successful();
        })
        .await;
    assert!(!project.has(skill));

    project
        .run("rich-text:install", &[], |_, result| {
            result.assert_successful();
        })
        .await;
    assert!(project.has(skill));
}
