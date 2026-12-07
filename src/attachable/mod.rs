//! What can be attached to documents.

mod built_in;

use std::any::Any;
use std::borrow::Cow;

use globalid::GlobalIdentification;
use laravel::model::Model;
use laravel::view::Html;

pub use self::built_in::{ContentAttachment, MissingAttachable, RemoteFile, RemoteImage};
use crate::attachment::AttachmentAttributes;

/// What attachments' Signed Global IDs are for. The PHP package's are for the same.
pub(crate) const SGID_PURPOSE: &str = "rich-text-laravel";

/// Something that can be attached to documents, such as a user who's mentioned in them.
///
/// Register a model with
/// [`RichTextServiceProvider::attachable`](crate::RichTextServiceProvider::attachable):
///
/// ```no_run
/// use laravel::model::model;
/// use laravel::view::{Html, data, view};
/// use rich_text::{Attachable, RenderOptions, RichTextServiceProvider};
///
/// #[model]
/// pub struct User {
///     pub id: i64,
///     pub name: String,
/// }
///
/// impl Attachable for User {
///     fn render(&self, _: &RenderOptions) -> laravel::Result<Html> {
///         view("users.mention", data! { name => self.name }).render()
///     }
///
///     fn plain_text(&self, _: Option<&str>) -> String {
///         format!("@{}", self.name)
///     }
/// }
///
/// let provider = RichTextServiceProvider::new().attachable::<User>();
/// ```
pub trait Attachable: Any + Send + Sync {
    /// Renders the attachment in a document. The HTML isn't sanitized.
    ///
    /// # Errors
    ///
    /// Returns an error when rendering fails.
    fn render(&self, options: &RenderOptions) -> laravel::Result<Html>;

    /// Renders the attachment in the editor, the same way as in a document by default.
    ///
    /// # Errors
    ///
    /// Returns an error when rendering fails.
    fn editor_content(&self) -> laravel::Result<Html> {
        self.render(&RenderOptions::default())
    }

    /// Returns the attachment as plain text, its caption by default.
    fn plain_text(&self, caption: Option<&str>) -> String {
        caption.unwrap_or_default().to_owned()
    }

    /// Returns the attachment as Markdown, its caption by default.
    fn markdown(&self, caption: Option<&str>) -> String {
        caption.unwrap_or_default().to_owned()
    }

    /// Returns the content type of the attachment.
    fn content_type(&self) -> Cow<'_, str> {
        "application/octet-stream".into()
    }

    /// Returns whether the editor can preview the attachment as an image.
    fn previewable(&self) -> bool {
        false
    }

    /// Returns the name of the attached file.
    fn filename(&self) -> Option<String> {
        None
    }

    /// Returns the size of the attached file in bytes.
    fn filesize(&self) -> Option<u64> {
        None
    }

    /// Returns the width of the attached image.
    fn width(&self) -> Option<u32> {
        None
    }

    /// Returns the height of the attached image.
    fn height(&self) -> Option<u32> {
        None
    }

    /// Loads what rendering needs into every attachable of this type in a document at once, such
    /// as the avatars of the users it mentions.
    ///
    /// # Errors
    ///
    /// Returns an error when loading fails.
    fn load(attachables: &mut [Self]) -> impl Future<Output = laravel::Result<()>> + Send
    where
        Self: Sized,
    {
        let _ = attachables;

        async { Ok(()) }
    }
}

/// How to render an attachment.
#[derive(Debug, Clone, Copy, Default)]
#[non_exhaustive]
pub struct RenderOptions {
    /// Whether the attachment is in a gallery.
    pub in_gallery: bool,
}

/// An [`Attachable`] that's built from its attachment's attributes, for what isn't a model.
///
/// Register it with
/// [`RichTextServiceProvider::custom_attachable`](crate::RichTextServiceProvider::custom_attachable).
/// The attributes come from users and nothing verifies them.
pub trait FromAttachment: Attachable + Sized {
    /// Returns the attachable, or `None` when the attachment is something else.
    fn from_attachment(attributes: &AttachmentAttributes) -> Option<Self>;
}

/// The methods of every model that's [`Attachable`].
pub trait AttachableModel: Attachable {
    /// Returns the Signed Global ID that attaches the model to a document. It never expires.
    ///
    /// # Panics
    ///
    /// Panics outside of an application, or without an `APP_KEY`.
    fn to_rich_text_sgid(&self) -> String;

    /// Returns the attributes that attach the model to a document.
    ///
    /// # Panics
    ///
    /// Panics outside of an application, or without an `APP_KEY`.
    fn to_attachment_attributes(&self) -> AttachmentAttributes {
        let attributes = AttachmentAttributes::new()
            .with("sgid", self.to_rich_text_sgid())
            .with("content-type", self.content_type());

        [
            ("previewable", self.previewable().then(|| "true".to_owned())),
            ("filename", self.filename()),
            ("filesize", self.filesize().map(|size| size.to_string())),
            ("width", self.width().map(|width| width.to_string())),
            ("height", self.height().map(|height| height.to_string())),
        ]
        .into_iter()
        .filter_map(|(name, value)| Some((name, value?)))
        .fold(attributes, |attributes, (name, value)| attributes.with(name, value))
    }
}

impl<M: Attachable + Model> AttachableModel for M {
    fn to_rich_text_sgid(&self) -> String {
        self.to_signed_global_id()
            .for_purpose(SGID_PURPOSE)
            .never_expires()
            .to_string()
    }
}
