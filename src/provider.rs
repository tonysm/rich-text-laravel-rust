use std::fmt;
use std::sync::Arc;

use laravel::config::{Config, Env};
use laravel::container::Container;
use laravel::foundation::ServiceProvider;

use crate::config::RichTextConfig;
use crate::editor::Editor;
use crate::registry::Registry;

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
#[derive(Default)]
pub struct RichTextServiceProvider {
    registry: Registry,
}

impl RichTextServiceProvider {
    /// Creates the provider, with the Lexxy and Trix editors.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers an editor. `RICH_TEXT_EDITOR` picks the one to use by its name.
    #[must_use]
    pub fn editor(mut self, editor: impl Editor) -> Self {
        self.registry.editors.push(Arc::new(editor));
        self
    }
}

impl ServiceProvider for RichTextServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
        config.set(self.registry.clone());
    }

    async fn boot(&self, app: &Container) -> laravel::Result<()> {
        let config = app.config().section::<RichTextConfig>();

        config.validate()?;
        app.config().section::<Registry>().editor(&config.editor)?;

        Ok(())
    }
}

impl fmt::Debug for RichTextServiceProvider {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("RichTextServiceProvider")
            .finish_non_exhaustive()
    }
}
