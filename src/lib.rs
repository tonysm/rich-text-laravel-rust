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
mod error;
mod fragment;
pub mod markdown;
mod plain_text;
mod provider;
mod registry;
mod render;
mod resolve;
mod sanitize;

pub use crate::attachable::{Attachable, AttachableModel, FromAttachment, RenderOptions};
pub use crate::attachment::{Attachment, AttachmentAttributes, AttachmentGallery};
pub use crate::config::{RichTextConfig, attachment_tag};
pub use crate::content::Content;
pub use crate::editor::Editor;
pub use crate::error::Error;
pub use crate::fragment::{Element, Fragment, Replace};
pub use crate::provider::RichTextServiceProvider;
