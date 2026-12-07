use laravel::model::FillValue;
use laravel::prelude::Newtype;

use crate::attachment::AttachmentAttributes;
use crate::config::attachment_tag;
use crate::fragment::{Element, Fragment, Replace};
use crate::registry::Registry;

/// A rich text document, in the canonical format that's stored.
///
/// It's a type for model columns. Its HTML came from users and isn't sanitized, so it implements
/// neither `Serialize` nor `Display`, which would make it easy to send to a page by accident. Mark
/// the model's field `#[serde(skip)]`:
///
/// ```no_run
/// use laravel::model::model;
/// use rich_text::Content;
///
/// #[model]
/// pub struct Post {
///     pub id: i64,
///     #[serde(skip)]
///     pub body: Content,
/// }
/// ```
///
/// The column accepts the HTML that an editor submits, as in `create!(Post { body: &input.body })`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Newtype)]
pub struct Content(String);

impl Content {
    /// Turns the HTML that an editor submits into the canonical format.
    ///
    /// It accepts the HTML of every registered [`Editor`](crate::Editor), not just the configured
    /// one.
    ///
    /// # Panics
    ///
    /// Panics outside of an application.
    #[must_use]
    pub fn new(html: &str) -> Self {
        let tag = attachment_tag();
        let config = laravel::config();
        let fragment = config
            .section::<Registry>()
            .editors
            .iter()
            .fold(Fragment::parse(html), |fragment, editor| editor.to_canonical(fragment));

        let fragment = normalize_attachments(fragment, &tag);
        let fragment = normalize_galleries(fragment, &tag);

        Self(fragment.to_html())
    }

    /// Wraps HTML that's in the canonical format already, such as a stored document.
    #[must_use]
    pub fn from_canonical(html: impl Into<String>) -> Self {
        Self(html.into())
    }

    /// Returns the canonical HTML. **It isn't sanitized.**
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Returns whether the document is blank.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.trim().is_empty()
    }

    /// Parses the document.
    #[must_use]
    pub fn fragment(&self) -> Fragment {
        Fragment::parse(&self.0)
    }

    /// Returns where the document's links point to, without repeats.
    ///
    /// ```
    /// use rich_text::Content;
    ///
    /// let content = Content::from_canonical(r#"<a href="/a">A</a> <a href="/b">B</a> <a href="/a">A</a>"#);
    ///
    /// assert_eq!(content.links(), ["/a", "/b"]);
    /// ```
    #[must_use]
    pub fn links(&self) -> Vec<String> {
        let mut links = Vec::new();

        for link in self.fragment().find_all("a[href]") {
            if let Some(href) = link.attr("href")
                && !links.contains(&href)
            {
                links.push(href);
            }
        }

        links
    }
}

/// Stores the `content` of attachments as HTML, which Lexxy submits as a JSON string.
fn normalize_attachments(fragment: Fragment, tag: &str) -> Fragment {
    fragment.replace(tag, |attachment| {
        if attachment.attr("content").is_some() {
            match AttachmentAttributes::of(attachment).content() {
                Some(html) => attachment.set_attr("content", &html),
                None => attachment.remove_attr("content"),
            }
        }

        Replace::Keep
    })
}

/// Removes the attributes of galleries, which editors add classes to.
fn normalize_galleries(fragment: Fragment, tag: &str) -> Fragment {
    fragment.replace("div", |element| {
        if is_gallery(element, tag) {
            element.remove_attrs();
        }

        Replace::Keep
    })
}

/// Whether a `div` holds more than one attachment presented as a gallery, and nothing else.
fn is_gallery(element: &Element<'_>, tag: &str) -> bool {
    element.only_elements().is_some_and(|elements| {
        elements.len() > 1
            && elements
                .iter()
                .all(|element| element.name() == tag && element.attr("presentation").as_deref() == Some("gallery"))
    })
}

macro_rules! html_values {
    ($($html:ty),*) => { $(
        impl FillValue<Content> for $html {
            fn fill(self) -> impl Future<Output = laravel::Result<Content>> + Send + 'static {
                let content = Content::new(&self);

                async move { Ok(content) }
            }
        }
    )* };
}

html_values!(&str, String, &String);
