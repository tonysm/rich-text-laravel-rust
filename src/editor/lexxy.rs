use super::Editor;
use crate::attachment::AttachmentAttributes;
use crate::config::attachment_tag;
use crate::fragment::{Fragment, Replace};

/// The [Lexxy](https://github.com/basecamp/lexxy) editor.
///
/// Lexxy works with attachment tags, so what it submits needs no conversion.
#[derive(Debug, Clone, Copy, Default)]
pub struct Lexxy;

impl Editor for Lexxy {
    fn name(&self) -> &str {
        "lexxy"
    }

    fn input_view(&self) -> &str {
        "rich-text::inputs.lexxy"
    }

    /// Encodes the `content` of attachments as a JSON string, which is how Lexxy reads it.
    ///
    /// Lexxy takes an attachment with `content` for a custom one, so files don't get it.
    fn to_editable(&self, fragment: Fragment) -> Fragment {
        fragment.replace(&attachment_tag(), |attachment| {
            let attributes = AttachmentAttributes::of(attachment);

            if attributes.get("url").is_none()
                && let Some(html) = attributes.content()
            {
                attachment.set_attr("content", &serde_json::Value::from(html).to_string());
            }

            Replace::Keep
        })
    }
}
