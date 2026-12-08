use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use laravel::Application;
use laravel::process::{self, ProcessFake};
use laravel::testing::TestCommandResult;
use laravel::testing::prelude::*;
use rich_text::RichTextServiceProvider;

pub const ENTRY: &str = "import '../css/app.css';\nimport { go } from './go';\n\ngo();\n";

/// A temporary application folder, removed when dropped.
pub struct Project(pub PathBuf);

impl Project {
    pub fn new() -> Self {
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

    pub fn write(&self, path: &str, contents: &str) {
        let path = self.0.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, contents).unwrap();
    }

    pub fn read(&self, path: &str) -> String {
        std::fs::read_to_string(self.0.join(path)).unwrap()
    }

    #[allow(dead_code)]
    pub fn has(&self, path: &str) -> bool {
        self.0.join(path).exists()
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

    pub async fn run(&self, command: &str, env: &[(&str, &str)], check: impl FnOnce(&ProcessFake, &TestCommandResult)) {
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
