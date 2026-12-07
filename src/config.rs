//! The `rich_text` configuration section.

use laravel::config::Section;

use crate::error::Error;

/// The `rich_text` configuration section.
///
/// Change it in an application's `with_config` callback with
/// `config.section_mut::<RichTextConfig>()`, or through the environment variables.
#[derive(Debug, Clone, Section)]
pub struct RichTextConfig {
    /// The name of the [`Editor`](crate::Editor) that documents are edited with, `lexxy` by
    /// default.
    #[env("RICH_TEXT_EDITOR", default = "lexxy")]
    pub editor: String,

    /// The tag of attachments in stored documents, `rich-text-attachment` by default.
    ///
    /// Lexxy has its own copy of this setting in JavaScript, so change both together.
    #[env("RICH_TEXT_ATTACHMENT_TAG", default = "rich-text-attachment")]
    pub attachment_tag: String,

    /// The content types that render as a file when they're attached by URL.
    #[section(default = FILE_CONTENT_TYPES.map(String::from).to_vec())]
    pub file_content_types: Vec<String>,
}

impl RichTextConfig {
    pub(crate) fn validate(&self) -> Result<(), Error> {
        let tag = &self.attachment_tag;
        let valid = tag.starts_with(|c: char| c.is_ascii_lowercase())
            && tag.contains('-')
            && tag
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');

        if valid {
            Ok(())
        } else {
            Err(Error::InvalidAttachmentTag(tag.clone()))
        }
    }
}

/// Returns the tag of attachments in stored documents, for [editors](crate::Editor) that convert
/// them.
///
/// # Panics
///
/// Panics outside of an application.
#[must_use]
pub fn attachment_tag() -> String {
    laravel::config().section::<RichTextConfig>().attachment_tag.clone()
}

const FILE_CONTENT_TYPES: [&str; 7] = [
    "application/pdf",
    "text/csv",
    "application/msword",
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    "text/plain",
    "application/vnd.ms-excel",
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
];
