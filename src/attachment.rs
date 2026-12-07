use std::any::Any;
use std::fmt;
use std::sync::Arc;

use crate::attachable::Attachable;
use crate::fragment::{Element, escape};

/// The attributes that editors may set on an attachment.
pub(crate) const ATTRIBUTES: [&str; 13] = [
    "sgid",
    "content-type",
    "url",
    "href",
    "filename",
    "filesize",
    "width",
    "height",
    "previewable",
    "presentation",
    "alt",
    "caption",
    "content",
];

/// The attributes of an attachment in a stored document.
///
/// ```
/// use rich_text::AttachmentAttributes;
///
/// let attributes = AttachmentAttributes::new()
///     .with("content-type", "image/png")
///     .with("url", "https://example.com/cat.png");
///
/// assert_eq!(attributes.get("content-type"), Some("image/png"));
/// assert_eq!(
///     attributes.to_html("rich-text-attachment"),
///     r#"<rich-text-attachment content-type="image/png" url="https://example.com/cat.png"></rich-text-attachment>"#,
/// );
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AttachmentAttributes(Vec<(String, String)>);

impl AttachmentAttributes {
    /// Creates an empty set of attributes.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the attributes of an element.
    #[must_use]
    pub fn of(element: &Element<'_>) -> Self {
        Self(element.attrs())
    }

    /// Sets an attribute. Its name must be a valid attribute name, since it isn't escaped.
    #[must_use]
    pub fn with(mut self, name: &str, value: impl Into<String>) -> Self {
        let value = value.into();

        match self.0.iter_mut().find(|(existing, _)| existing == name) {
            Some((_, existing)) => *existing = value,
            None => self.0.push((name.to_owned(), value)),
        }

        self
    }

    /// Returns an attribute, or `None` when it's missing or empty.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(existing, _)| existing == name)
            .map(|(_, value)| value.as_str())
            .filter(|value| !value.is_empty())
    }

    /// Returns whether there are no attributes.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Returns the HTML in the `content` attribute, or `None` when it's blank.
    ///
    /// Trix stores the HTML as it is and Lexxy stores it as a JSON string. This reads both.
    #[must_use]
    pub fn content(&self) -> Option<String> {
        let content = self.get("content")?;
        let html = serde_json::from_str::<String>(content).unwrap_or_else(|_| content.to_owned());

        Some(html.trim().to_owned()).filter(|html| !html.is_empty())
    }

    /// Returns the HTML of an attachment with these attributes.
    #[must_use]
    pub fn to_html(&self, tag: &str) -> String {
        let attributes: String = self
            .0
            .iter()
            .flat_map(|(name, value)| [" ".to_owned(), name.clone(), format!("=\"{}\"", escape(value))])
            .collect();

        format!("<{tag}{attributes}></{tag}>")
    }
}

/// An attachment of a document, with what's attached.
#[derive(Clone)]
pub struct Attachment {
    pub(crate) attributes: AttachmentAttributes,
    pub(crate) attachable: Arc<dyn Attachable>,
}

impl Attachment {
    /// Returns the attributes in the document.
    #[must_use]
    pub fn attributes(&self) -> &AttachmentAttributes {
        &self.attributes
    }

    /// Returns the caption that was written in the document.
    #[must_use]
    pub fn caption(&self) -> Option<&str> {
        self.attributes.get("caption")
    }

    /// Returns what's attached.
    #[must_use]
    pub fn attachable(&self) -> &dyn Attachable {
        &*self.attachable
    }

    /// Returns what's attached when it's a `T`, such as a model or a
    /// [`RemoteImage`](crate::attachable::RemoteImage).
    #[must_use]
    pub fn downcast_ref<T: Attachable>(&self) -> Option<&T> {
        (&*self.attachable as &dyn Any).downcast_ref()
    }
}

impl fmt::Debug for Attachment {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Attachment")
            .field("attributes", &self.attributes)
            .finish_non_exhaustive()
    }
}

/// Attachments that are presented together.
#[derive(Debug, Clone)]
pub struct AttachmentGallery {
    pub(crate) attachments: Vec<Attachment>,
}

impl AttachmentGallery {
    /// Returns the gallery's attachments.
    #[must_use]
    pub fn attachments(&self) -> &[Attachment] {
        &self.attachments
    }
}
