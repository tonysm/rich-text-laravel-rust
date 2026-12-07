use laravel::foundation::ApplicationBuilder;
use laravel::testing::prelude::*;
use rich_text::RichTextServiceProvider;

laravel::db::migrations!(fn migrations = "tests/migrations");

pub fn without_providers() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_env("DATABASE_URL", "sqlite::memory:")
        .with_migrations(migrations())
        .refresh_database()
}

#[allow(dead_code)]
pub fn configure() -> ApplicationBuilder {
    configure_with(RichTextServiceProvider::new())
}

pub fn configure_with(provider: RichTextServiceProvider) -> ApplicationBuilder {
    without_providers().with_providers(|providers| {
        providers.add(provider);
    })
}

#[allow(dead_code)]
pub fn create() -> Application {
    configure().create()
}
