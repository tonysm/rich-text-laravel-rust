//! Rendering documents, for readers and for editors.

use laravel::view::{Html, data, view};

use crate::attachable::RenderOptions;
use crate::attachment::{Attachment, AttachmentAttributes};
use crate::config::{RichTextConfig, attachment_tag};
use crate::content::{Content, is_gallery};
use crate::fragment::{Element, Fragment, Replace};
use crate::registry::Registry;
use crate::resolve::resolve;
use crate::sanitize::sanitize;

impl Content {
    /// Renders the document for its readers.
    ///
    /// What users wrote is sanitized. What [attachables](crate::Attachable) render isn't, because
    /// it's the application's own HTML.
    ///
    /// ```no_run
    /// # use laravel::model::model;
    /// # use rich_text::Content;
    /// # #[model] pub struct Post { pub id: i64, #[serde(skip)] pub body: Content }
    /// use laravel::view::{View, data, view};
    ///
    /// pub async fn show(post: Post) -> laravel::Result<View> {
    ///     let body = post.body.render().await?;
    ///
    ///     Ok(view("posts.show", data! { post }).with_html("body", body))
    /// }
    /// ```
    ///
    /// # Errors
    ///
    /// Returns an error when loading or rendering an attachment fails.
    ///
    /// # Panics
    ///
    /// Panics outside of an application.
    pub async fn render(&self) -> laravel::Result<Html> {
        render(self.sanitized()).await
    }

    /// Renders the document for its readers **without sanitizing it**, so its author can run
    /// scripts in their browsers. Use it only for documents from people you trust that much.
    ///
    /// # Errors
    ///
    /// Returns an error when loading or rendering an attachment fails.
    ///
    /// # Panics
    ///
    /// Panics outside of an application.
    pub async fn render_unsanitized(&self) -> laravel::Result<Html> {
        render(self.fragment()).await
    }

    /// Returns the HTML that the configured [editor](crate::Editor) loads the document from. What
    /// users wrote is sanitized.
    ///
    /// # Errors
    ///
    /// Returns an error when loading or rendering an attachment fails.
    ///
    /// # Panics
    ///
    /// Panics outside of an application.
    pub async fn to_editor_html(&self) -> laravel::Result<String> {
        let (fragment, attachments) = load(self.sanitized()).await?;

        let fragment = fragment.try_replace(&attachment_tag(), |element| -> laravel::Result<_> {
            let attachment = take_attachment(element, &attachments);

            // Files have a URL, and editors render those themselves...
            if let Some(attachment) = attachment
                && attachment.attributes().get("url").is_none()
            {
                let html = attachment.attachable().editor_content()?;
                element.set_attr("content", html.as_str().trim());

                if element.attr("content-type").is_none() {
                    element.set_attr("content-type", &attachment.attachable().content_type());
                }
            }

            Ok(Replace::Keep)
        })?;

        let config = laravel::config();
        let editor = config
            .section::<Registry>()
            .editor(&config.section::<RichTextConfig>().editor)?;

        Ok(editor.to_editable(fragment).to_html())
    }

    /// Converts the document to plain text, such as for a search index or a notification.
    ///
    /// It isn't HTML: text like `<b>` is as its author typed it. Escape it to show it in a page, as
    /// views do.
    ///
    /// # Errors
    ///
    /// Returns an error when loading an attachment fails.
    ///
    /// # Panics
    ///
    /// Panics outside of an application.
    pub async fn to_plain_text(&self) -> laravel::Result<String> {
        let fragment = self
            .replace_attachments(|attachment| attachment.attachable().plain_text(attachment.caption()))
            .await?;

        Ok(fragment.to_plain_text())
    }

    /// Converts the document to Markdown.
    ///
    /// Text like `<b>` is as its author typed it, and Markdown allows HTML. Sanitize what you render
    /// the Markdown to.
    ///
    /// # Errors
    ///
    /// Returns an error when loading an attachment fails.
    ///
    /// # Panics
    ///
    /// Panics outside of an application.
    pub async fn to_markdown(&self) -> laravel::Result<String> {
        let fragment = self
            .replace_attachments(|attachment| attachment.attachable().markdown(attachment.caption()))
            .await?;

        Ok(fragment.to_markdown())
    }

    async fn replace_attachments(&self, text: impl Fn(&Attachment) -> String) -> laravel::Result<Fragment> {
        let (fragment, attachments) = load(self.sanitized()).await?;

        Ok(fragment.replace(&attachment_tag(), |element| {
            take_attachment(element, &attachments).map_or(Replace::Keep, |attachment| Replace::Text(text(attachment)))
        }))
    }

    fn sanitized(&self) -> Fragment {
        sanitize(
            self.as_str(),
            &attachment_tag(),
            laravel::config().section::<Registry>(),
        )
    }
}

async fn render(fragment: Fragment) -> laravel::Result<Html> {
    let (fragment, attachments) = load(fragment).await?;
    let tag = attachment_tag();

    let html = fragment
        .try_replace("div", |element| {
            if is_gallery(element, &tag) {
                gallery(element, &attachments)
            } else {
                Ok(Replace::Keep)
            }
        })?
        .try_replace(&tag, |element| {
            take_attachment(element, &attachments).map_or(Ok(Replace::Keep), |attachment| {
                html_of(attachment, RenderOptions::default()).map(Replace::Html)
            })
        })?
        .to_html();

    let config = laravel::config();

    view(
        "rich-text::content",
        data! { editor => config.section::<RichTextConfig>().editor },
    )
    .with_html("content", Html::raw(html.trim()))
    .render()
}

fn gallery(element: &Element<'_>, attachments: &[Attachment]) -> laravel::Result<Replace> {
    let htmls = element
        .only_elements()
        .unwrap_or_default()
        .iter()
        .filter_map(|element| take_attachment(element, attachments))
        .map(|attachment| html_of(attachment, RenderOptions { in_gallery: true }))
        .collect::<laravel::Result<Vec<_>>>()?;

    let html = view("rich-text::gallery", data! { count => htmls.len() })
        .with_html("attachments", Html::raw(htmls.concat()))
        .render()?;

    Ok(Replace::Html(html.as_str().trim().to_owned()))
}

/// Attachments may be in the middle of a sentence, so the whitespace around views is dropped.
fn html_of(attachment: &Attachment, options: RenderOptions) -> laravel::Result<String> {
    let html = attachment.attachable().render(&options)?;

    Ok(html.as_str().trim().to_owned())
}

/// The attribute that says which of a document's attachments an element is, while it renders.
const INDEX: &str = "data-rich-text-index";

/// Finds what's attached to a document, and numbers its attachments.
async fn load(fragment: Fragment) -> laravel::Result<(Fragment, Vec<Attachment>)> {
    let tag = attachment_tag();
    let attributes = {
        let elements = fragment.find_all(&tag);
        let attributes = elements.iter().map(AttachmentAttributes::of).collect();

        for (index, element) in elements.iter().enumerate() {
            element.set_attr(INDEX, &index.to_string());
        }

        attributes
    };

    Ok((fragment, resolve(attributes).await?))
}

/// Returns the attachment that an element is, and removes its number.
fn take_attachment<'a>(element: &Element<'_>, attachments: &'a [Attachment]) -> Option<&'a Attachment> {
    let index = element.attr(INDEX)?.parse::<usize>().ok();
    element.remove_attr(INDEX);

    attachments.get(index?)
}
