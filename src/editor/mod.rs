//! The editors that documents are written with.

mod lexxy;
mod trix;

pub use self::lexxy::Lexxy;
pub use self::trix::Trix;
use crate::fragment::Fragment;

/// An editor that documents are written with.
///
/// [`Lexxy`] and [`Trix`] are registered already. Register another one with
/// [`RichTextServiceProvider::editor`](crate::RichTextServiceProvider::editor), and pick it with
/// `RICH_TEXT_EDITOR`:
///
/// ```no_run
/// use rich_text::{AttachmentAttributes, Editor, Fragment, Replace, RichTextServiceProvider, attachment_tag};
///
/// struct Tiptap;
///
/// impl Editor for Tiptap {
///     fn name(&self) -> &str {
///         "tiptap"
///     }
///
///     fn input_view(&self) -> &str {
///         "inputs.tiptap"
///     }
///
///     fn to_canonical(&self, fragment: Fragment) -> Fragment {
///         let tag = attachment_tag();
///
///         fragment.replace("tiptap-mention", |mention| {
///             Replace::Html(AttachmentAttributes::of(mention).to_html(&tag))
///         })
///     }
///
///     fn to_editable(&self, fragment: Fragment) -> Fragment {
///         fragment.replace(&attachment_tag(), |attachment| {
///             Replace::Html(AttachmentAttributes::of(attachment).to_html("tiptap-mention"))
///         })
///     }
/// }
///
/// let provider = RichTextServiceProvider::new().editor(Tiptap);
/// ```
pub trait Editor: Send + Sync + 'static {
    /// Returns the name that `RICH_TEXT_EDITOR` picks the editor by.
    fn name(&self) -> &str;

    /// Returns the name of the view that renders the editor's input.
    fn input_view(&self) -> &str;

    /// Turns what the editor submits into the canonical format that's stored.
    ///
    /// This runs whichever editor is configured, so a document can come from any of them. It must
    /// leave alone the HTML it doesn't recognize.
    fn to_canonical(&self, fragment: Fragment) -> Fragment {
        fragment
    }

    /// Turns the canonical format into what the editor loads.
    fn to_editable(&self, fragment: Fragment) -> Fragment {
        fragment
    }
}
