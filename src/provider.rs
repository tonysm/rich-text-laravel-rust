use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use globalid::{GlobalIdServiceProvider, Locate};
use laravel::config::app::Environment;
use laravel::config::{Config, Env};
use laravel::container::{Container, Registrar};
use laravel::foundation::ServiceProvider;

use crate::attachable::{Attachable, FromAttachment};
use crate::config::RichTextConfig;
use crate::editor::Editor;
use crate::encryption::Cipher;
use crate::install::Install;
use crate::registry::{Custom, Model, Registry};
use crate::skills::Skills;

laravel::db::migrations!(fn migrations = "database/migrations");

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
/// It also registers what [`GlobalIdServiceProvider`] does, so the application doesn't have to add that
/// provider. It may, in any order.
///
/// The application won't boot when the [configuration](RichTextConfig) isn't valid.
#[derive(Default)]
pub struct RichTextServiceProvider {
    registry: Registry,
    without_migrations: bool,
}

impl RichTextServiceProvider {
    /// Creates the provider, with the Lexxy and Trix editors.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a model that can be attached to documents.
    #[must_use]
    pub fn attachable<T: Attachable + Locate>(mut self) -> Self {
        self.registry.models.push(Model::of::<T>());
        self
    }

    /// Registers something else that can be attached to documents, which is built from its
    /// attachment's attributes.
    #[must_use]
    pub fn custom_attachable<T: FromAttachment>(mut self) -> Self {
        self.registry.custom.push(Custom::of::<T>());
        self
    }

    /// Changes the HTML that's allowed in documents when they're rendered.
    ///
    /// ```no_run
    /// use rich_text::RichTextServiceProvider;
    ///
    /// let provider = RichTextServiceProvider::new().sanitize_using(|builder| {
    ///     builder.add_tags(["video"]).add_tag_attributes("video", ["src", "controls"]);
    /// });
    /// ```
    #[must_use]
    pub fn sanitize_using(mut self, customize: impl Fn(&mut ammonia::Builder<'_>) + Send + Sync + 'static) -> Self {
        self.registry.sanitizer = Some(Arc::new(customize));
        self
    }

    /// Changes how [`EncryptedContent`](crate::EncryptedContent) is encrypted. It uses the
    /// application's key by default.
    #[must_use]
    pub fn encrypt_using(mut self, cipher: impl Cipher) -> Self {
        self.registry.cipher = Arc::new(cipher);
        self
    }

    /// Leaves the `rich_texts` table to the application's own migrations.
    #[must_use]
    pub fn without_migrations(mut self) -> Self {
        self.without_migrations = true;
        self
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
        GlobalIdServiceProvider.config(config, env);

        config.discover(env!("CARGO_CRATE_NAME"), env);
        config.set(self.registry.clone());
    }

    fn register(&self, app: &mut Registrar) {
        GlobalIdServiceProvider.register(app);

        app.views().namespace("rich-text", laravel::embed!("resources/views"));

        app.routing().assets("rich-text", laravel::embed!("resources/assets"));

        // An editor that isn't registered is reported by `boot`...
        let config = app.config();
        let editor = config.section::<RichTextConfig>().editor.clone();
        let input_view = config
            .section::<Registry>()
            .editor(&editor)
            .map(|editor| editor.input_view().to_owned())
            .ok();
        app.views().share(
            "rich_text",
            BTreeMap::from([("editor", Some(editor)), ("input_view", input_view)]),
        );

        if matches!(app.config().app.env, Environment::Local | Environment::Testing) {
            app.commands().add::<Install>();
            app.commands().add::<Skills>();
        }

        if !self.without_migrations {
            app.migrations().add(migrations());
        }
    }

    async fn boot(&self, app: &Container) -> laravel::Result<()> {
        GlobalIdServiceProvider.boot(app).await?;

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
