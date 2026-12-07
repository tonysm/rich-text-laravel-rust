use laravel::foundation::ApplicationBuilder;
use laravel::testing::prelude::*;
use rich_text::RichTextServiceProvider;

laravel::db::migrations!(fn migrations = "tests/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_env("DATABASE_URL", "sqlite::memory:")
        .with_migrations(migrations())
        .refresh_database()
        .with_providers(|providers| {
            providers.add(globalid::GlobalIdServiceProvider);
            providers.add(RichTextServiceProvider::new());
        })
}

#[allow(dead_code)]
pub fn create() -> Application {
    configure().create()
}
