use laravel::config::{Config, Env};
use laravel::container::Container;
use laravel::foundation::ServiceProvider;

use crate::config::RichTextConfig;

/// Registers rich text with a Laravel application.
///
/// ```no_run
/// use laravel::Application;
/// use rich_text::RichTextServiceProvider;
///
/// Application::configure()
///     .with_providers(|providers| {
///         providers.add(RichTextServiceProvider::new());
///     });
/// ```
///
/// The application won't boot when the [configuration](RichTextConfig) isn't valid.
#[derive(Debug, Default)]
#[non_exhaustive]
pub struct RichTextServiceProvider;

impl RichTextServiceProvider {
    /// Creates the provider.
    #[must_use]
    pub fn new() -> Self {
        Self
    }
}

impl ServiceProvider for RichTextServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    async fn boot(&self, app: &Container) -> laravel::Result<()> {
        app.config().section::<RichTextConfig>().validate()?;

        Ok(())
    }
}
