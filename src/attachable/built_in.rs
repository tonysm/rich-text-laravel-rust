use laravel::view::{Html, data, view};

use super::{Attachable, RenderOptions};
use crate::attachment::AttachmentAttributes;
use crate::fragment::Fragment;
use crate::markdown::{escape_link_text, escape_link_url};

/// HTML that's attached to a document, kept in the attachment itself.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ContentAttachment {
    /// The content type, which contains `html`.
    pub content_type: String,
    /// The HTML. **It isn't sanitized when it comes from [`Content::attachments`](crate::Content::attachments).**
    pub html: String,
}

impl ContentAttachment {
    pub(crate) fn from_attributes(attributes: &AttachmentAttributes) -> Option<Self> {
        let content_type = attributes.get("content-type")?;

        Some(Self {
            content_type: Some(content_type).filter(|kind| kind.contains("html"))?.to_owned(),
            html: attributes.content()?,
        })
    }
}

impl Attachable for ContentAttachment {
    fn render(&self, _: &RenderOptions) -> laravel::Result<Html> {
        view("rich-text::attachables.content", data! {})
            .with_html("content", Html::raw(&self.html))
            .render()
    }

    /// The editor wraps it already.
    fn editor_content(&self) -> laravel::Result<Html> {
        Ok(Html::raw(&self.html))
    }

    fn plain_text(&self, _: Option<&str>) -> String {
        Fragment::parse(&self.html).text()
    }

    fn markdown(&self, _: Option<&str>) -> String {
        Fragment::parse(&self.html).to_markdown()
    }

    fn content_type(&self) -> std::borrow::Cow<'_, str> {
        self.content_type.as_str().into()
    }
}

/// An image that's attached to a document by its URL.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct RemoteImage {
    /// The image's URL.
    pub url: String,
    /// The content type, which starts with `image`.
    pub content_type: String,
    /// The image's width.
    pub width: Option<String>,
    /// The image's height.
    pub height: Option<String>,
    /// The file's name.
    pub filename: Option<String>,
    /// The file's size in bytes.
    pub filesize: Option<u64>,
    /// The text that describes the image to who can't see it.
    pub alt: Option<String>,
    /// The caption.
    pub caption: Option<String>,
}

impl RemoteImage {
    pub(crate) fn from_attributes(attributes: &AttachmentAttributes) -> Option<Self> {
        let get = |name| attributes.get(name).map(ToOwned::to_owned);

        Some(Self {
            url: get("url")?,
            content_type: get("content-type").filter(|kind| kind.starts_with("image"))?,
            width: get("width"),
            height: get("height"),
            filename: get("filename"),
            filesize: attributes.get("filesize").and_then(|size| size.parse().ok()),
            alt: get("alt"),
            caption: get("caption"),
        })
    }
}

impl Attachable for RemoteImage {
    fn render(&self, options: &RenderOptions) -> laravel::Result<Html> {
        view(
            "rich-text::attachables.remote_image",
            data! {
                url => self.url,
                width => self.width,
                height => self.height,
                alt => self.alt,
                caption => self.caption,
                extension => extension(&self.url),
                in_gallery => options.in_gallery,
            },
        )
        .render()
    }

    fn plain_text(&self, caption: Option<&str>) -> String {
        format!("[{}]", caption.or(self.alt.as_deref()).unwrap_or("Image"))
    }

    fn markdown(&self, caption: Option<&str>) -> String {
        let text = escape_link_text(caption.or(self.alt.as_deref()).unwrap_or("Image"));

        format!("![{text}]({})", escape_link_url(&self.url))
    }

    fn content_type(&self) -> std::borrow::Cow<'_, str> {
        self.content_type.as_str().into()
    }
}

/// A file that's attached to a document by its URL.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct RemoteFile {
    /// The file's URL.
    pub url: String,
    /// The content type, which is one of
    /// [`file_content_types`](crate::RichTextConfig::file_content_types).
    pub content_type: String,
    /// The file's name.
    pub filename: Option<String>,
    /// The file's size in bytes.
    pub filesize: Option<u64>,
    /// The caption.
    pub caption: Option<String>,
}

impl RemoteFile {
    pub(crate) fn from_attributes(attributes: &AttachmentAttributes, content_types: &[String]) -> Option<Self> {
        let get = |name| attributes.get(name).map(ToOwned::to_owned);

        Some(Self {
            url: get("url")?,
            content_type: get("content-type").filter(|kind| content_types.contains(kind))?,
            filename: get("filename"),
            filesize: attributes.get("filesize").and_then(|size| size.parse().ok()),
            caption: get("caption"),
        })
    }
}

impl Attachable for RemoteFile {
    fn render(&self, _: &RenderOptions) -> laravel::Result<Html> {
        view(
            "rich-text::attachables.remote_file",
            data! {
                url => self.url,
                filename => self.filename,
                filesize => self.filesize.map(human_size),
                caption => self.caption,
                extension => extension(&self.url),
            },
        )
        .render()
    }

    fn plain_text(&self, caption: Option<&str>) -> String {
        format!("[{}]", caption.or(self.filename.as_deref()).unwrap_or("File"))
    }

    fn markdown(&self, caption: Option<&str>) -> String {
        let text = escape_link_text(caption.or(self.filename.as_deref()).unwrap_or("File"));

        format!("[{text}]({})", escape_link_url(&self.url))
    }

    fn content_type(&self) -> std::borrow::Cow<'_, str> {
        self.content_type.as_str().into()
    }
}

/// An attachment that couldn't be found, such as a model that was deleted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MissingAttachable;

impl Attachable for MissingAttachable {
    fn render(&self, _: &RenderOptions) -> laravel::Result<Html> {
        view("rich-text::attachables.missing", data! {}).render()
    }

    fn plain_text(&self, caption: Option<&str>) -> String {
        format!("[{}]", caption.unwrap_or("Missing Attachment"))
    }

    fn markdown(&self, _: Option<&str>) -> String {
        "☒".to_owned()
    }
}

/// The extension of a URL's file, for a class name.
fn extension(url: &str) -> String {
    let path = url.split(['?', '#']).next().unwrap_or_default();
    let file = path.rsplit('/').next().unwrap_or_default();

    file.rsplit_once('.')
        .map(|(_, extension)| extension)
        .filter(|extension| !extension.is_empty() && extension.chars().all(|c| c.is_ascii_alphanumeric()))
        .unwrap_or("unknown")
        .to_owned()
}

#[allow(clippy::cast_precision_loss)]
fn human_size(bytes: u64) -> String {
    let in_units = |shift: u32| bytes as f64 / (1_u64 << shift) as f64;

    match bytes {
        0..1_000 => format!("{bytes} Bytes"),
        1_000..1_024 => format!("1,{:03} Bytes", bytes - 1_000),
        1_024..0x10_0000 => format!("{:.2} KB", in_units(10)),
        0x10_0000..0x4000_0000 => format!("{:.2} MB", in_units(20)),
        _ => format!("{:.2} GB", in_units(30)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_readable() {
        assert_eq!(human_size(12), "12 Bytes");
        assert_eq!(human_size(1023), "1,023 Bytes");
        assert_eq!(human_size(1024), "1.00 KB");
        assert_eq!(human_size(1 << 20), "1.00 MB");
        assert_eq!(human_size(1 << 30), "1.00 GB");
    }

    #[test]
    fn extensions_come_from_the_path() {
        assert_eq!(extension("https://example.com/a/cat.final.png?v=1.0#x"), "png");
        assert_eq!(extension("https://example.com/cat"), "unknown");
        assert_eq!(extension("/cat.p\"ng"), "unknown");
    }
}
