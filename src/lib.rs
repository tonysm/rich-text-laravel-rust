//! # Rich Text for Laravel Rust
//!
//! Rich text for [Laravel Rust](https://laravel.com/rust), with the Lexxy and Trix editors. It's
//! the Rust port of [Rich Text Laravel](https://github.com/tonysm/rich-text-laravel).
//!
//! Install the package by registering its service provider in `src/app.rs`:
//!
//! ```no_run
//! use laravel::Application;
//! use rich_text::RichTextServiceProvider;
//!
//! Application::configure()
//!     .with_providers(|providers| {
//!         providers.add(RichTextServiceProvider::new());
//!     });
//! ```

#![warn(missing_docs)]

pub use ammonia;

pub mod attachable;
mod attachment;
mod config;
mod content;
pub mod editor;
mod encryption;
mod error;
mod fragment;
mod install;
pub mod markdown;
mod models;
mod plain_text;
mod provider;
mod registry;
mod render;
mod resolve;
mod sanitize;
mod skills;

pub use crate::attachable::{Attachable, AttachableModel, FromAttachment, RenderOptions};
pub use crate::attachment::{Attachment, AttachmentAttributes, AttachmentGallery};
pub use crate::config::{RichTextConfig, attachment_tag};
pub use crate::content::Content;
pub use crate::editor::Editor;
pub use crate::encryption::{Cipher, EncryptedContent};
pub use crate::error::Error;
pub use crate::fragment::{Element, Fragment, Replace};
pub use crate::models::{EncryptedRichText, RichText};
pub use crate::provider::RichTextServiceProvider;

/// Stores `#[rich_text]` fields of a model in the `rich_texts` table.
///
/// It goes above `#[model]`:
///
/// ```no_run
/// use laravel::model::{HasOne, create, model};
/// use rich_text::{EncryptedRichText, RichText, has_rich_text};
///
/// #[has_rich_text]
/// #[model]
/// pub struct Post {
///     pub id: i64,
///     pub title: String,
///     #[rich_text]
///     pub body: HasOne<Option<RichText>>,
///     #[rich_text]
///     pub notes: HasOne<Option<EncryptedRichText>>,
/// }
///
/// # async fn example() -> laravel::Result<()> {
/// let post = create!(Post { title: "Hi", body: RichText { body: "<p>Hi</p>" } }).await?;
///
/// let mut post = Post::query().with(Post::body).find_or_fail(post.id).await?;
/// post.update_body("<p>Hello</p>").await?;
///
/// if let Some(text) = &*post.body {
///     let html = text.body.render().await?;
/// }
/// # Ok(())
/// # }
/// ```
///
/// Each field is a relationship, with a method that saves it, such as `update_body`. The method
/// also sets the model's `updated_at`, if there's one.
///
/// Deleting a model doesn't delete its rich text.
///
/// # Your own model
///
/// [`RichText`] belongs to models with `i64` keys. For other keys, declare your own model and
/// migration for the `rich_texts` table, name the model in the field, and call
/// [`RichTextServiceProvider::without_migrations`].
pub use rich_text_laravel_macros::has_rich_text;

/// Tests the examples in the documentation.
#[cfg(doctest)]
mod documentation {
    #[doc = include_str!("../README.md")]
    mod readme {}
    #[doc = include_str!("../docs/documents.md")]
    mod documents {}
    #[doc = include_str!("../docs/attachments.md")]
    mod attachments {}
    #[doc = include_str!("../docs/editors.md")]
    mod editors {}
    #[doc = include_str!("../docs/testing.md")]
    mod testing {}
    #[doc = include_str!("../docs/php.md")]
    mod php {}
}
