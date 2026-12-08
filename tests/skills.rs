#[path = "common/project.rs"]
mod project;

use std::path::Path;

use project::Project;

const SKILLS: [&str; 2] = ["rich-text-basics", "rich-text-attachables"];

fn shipped(path: &str) -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("app-skills").join(path)).unwrap()
}

#[tokio::test]
async fn it_publishes_every_skill_and_the_agents_section() {
    let project = Project::new();
    project.write("AGENTS.md", "# App\n\nUse resource handlers.\n");

    project
        .run("rich-text:skills", &[], |_, result| {
            result
                .assert_successful()
                .assert_error_output_contains("Wrote .agents/skills/rich-text-basics/SKILL.md")
                .assert_error_output_contains("Updated the Rich Text Laravel section of AGENTS.md");
        })
        .await;

    for skill in SKILLS {
        assert_eq!(
            project.read(&format!(".agents/skills/{skill}/SKILL.md")),
            shipped(&format!("{skill}/SKILL.md")),
        );
    }
    assert_eq!(
        project.read(".agents/skills/rich-text-basics/scripts/docs-path.mjs"),
        shipped("rich-text-basics/scripts/docs-path.mjs"),
    );

    let agents = project.read("AGENTS.md");
    assert!(agents.starts_with("# App\n\nUse resource handlers.\n\n<!-- rich-text-laravel -->\n"));
    assert!(agents.contains("Activate the `rich-text-attachables` skill"));
    assert!(agents.ends_with("<!-- /rich-text-laravel -->\n"));
}

#[tokio::test]
async fn running_it_again_changes_nothing() {
    let project = Project::new();
    project.write("AGENTS.md", "# App\n");
    project
        .run("rich-text:skills", &[], |_, result| {
            result.assert_successful();
        })
        .await;
    let agents = project.read("AGENTS.md");

    project
        .run("rich-text:skills", &[], |_, result| {
            result
                .assert_successful()
                .assert_error_output_contains("Skipped .agents/skills/rich-text-attachables/SKILL.md: it's up to date.")
                .assert_error_output_contains("Skipped AGENTS.md")
                .assert_error_output_missing("Wrote")
                .assert_error_output_missing("Updated");
        })
        .await;

    assert_eq!(project.read("AGENTS.md"), agents);
}

#[tokio::test]
async fn it_updates_changed_skills_and_the_agents_section() {
    let project = Project::new();
    project.write(".agents/skills/rich-text-attachables/SKILL.md", "an older version\n");
    project.write(
        "AGENTS.md",
        "# App\n\n<!-- rich-text-laravel -->\nAn older section.\n<!-- /rich-text-laravel -->\n\n## Deploying\n",
    );

    project
        .run("rich-text:skills", &[], |_, result| {
            result
                .assert_successful()
                .assert_error_output_contains("Updated .agents/skills/rich-text-attachables/SKILL.md");
        })
        .await;

    assert_eq!(
        project.read(".agents/skills/rich-text-attachables/SKILL.md"),
        shipped("rich-text-attachables/SKILL.md")
    );
    let agents = project.read("AGENTS.md");
    assert!(!agents.contains("An older section."));
    assert!(agents.starts_with("# App\n\n<!-- rich-text-laravel -->\n## Rich Text Laravel\n"));
    assert!(agents.ends_with("<!-- /rich-text-laravel -->\n\n## Deploying\n"));
    assert_eq!(agents.matches("<!-- rich-text-laravel -->").count(), 1);
}

#[tokio::test]
async fn it_removes_stale_managed_skills_but_keeps_the_apps_own() {
    let project = Project::new();
    project.write(
        ".agents/skills/rich-text-old/SKILL.md",
        "---\nname: rich-text-old\n---\n\n<!-- Managed by rich-text-laravel. Run `laravel rich-text:skills` to update it. -->\n",
    );
    project.write(
        ".agents/skills/rich-text-our-conventions/SKILL.md",
        "---\nname: rich-text-our-conventions\n---\n",
    );
    project.write(
        ".agents/skills/database-and-models/SKILL.md",
        "---\nname: database-and-models\n---\n",
    );

    project
        .run("rich-text:skills", &[], |_, result| {
            result
                .assert_successful()
                .assert_error_output_contains("Removed .agents/skills/rich-text-old");
        })
        .await;

    assert!(!project.has(".agents/skills/rich-text-old"));
    assert!(project.has(".agents/skills/rich-text-our-conventions/SKILL.md"));
    assert!(project.has(".agents/skills/database-and-models/SKILL.md"));
}

#[tokio::test]
async fn it_warns_without_agents_md() {
    let project = Project::new();

    project
        .run("rich-text:skills", &[], |_, result| {
            result
                .assert_successful()
                .assert_error_output_contains("Couldn't find AGENTS.md");
        })
        .await;

    assert!(!project.has("AGENTS.md"));
    assert!(project.has(".agents/skills/rich-text-basics/SKILL.md"));
}

#[test]
fn the_script_prints_the_docs() {
    let root = env!("CARGO_MANIFEST_DIR");
    let script = "app-skills/rich-text-basics/scripts/docs-path.mjs";
    let output = std::process::Command::new("node")
        .arg(script)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");

    let docs = String::from_utf8(output.stdout).unwrap();
    assert_eq!(Path::new(docs.trim()), Path::new(root).join("docs"));
}

#[test]
fn the_skills_point_to_docs_that_exist() {
    let docs = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs");

    for skill in SKILLS {
        let contents = shipped(&format!("{skill}/SKILL.md"));
        let guides: Vec<_> = contents.split('`').filter(|code| code.ends_with(".md")).collect();

        assert!(!guides.is_empty());
        for guide in guides {
            assert!(docs.join(guide).is_file(), "{skill} points to {guide}");
        }
    }
}
