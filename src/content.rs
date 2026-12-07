use laravel::model::FillValue;
use laravel::prelude::Newtype;

use crate::attachable::Attachable;
use crate::attachment::{Attachment, AttachmentAttributes, AttachmentGallery};
use crate::config::attachment_tag;
use crate::fragment::{Element, Fragment, Replace};
use crate::registry::Registry;
use crate::resolve::{global_id, resolve};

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
        let registry = config.section::<Registry>();
        let fragment = registry
            .editors
            .iter()
            .fold(Fragment::parse(html), |fragment, editor| editor.to_canonical(fragment));

        let fragment = normalize_attachments(fragment, &tag, registry);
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

    /// Returns the document's attachments. Attached models are loaded with one query per model.
    ///
    /// # Errors
    ///
    /// Returns an error when loading the models fails.
    ///
    /// # Panics
    ///
    /// Panics outside of an application.
    pub async fn attachments(&self) -> laravel::Result<Vec<Attachment>> {
        let attributes = self
            .fragment()
            .find_all(&attachment_tag())
            .iter()
            .map(AttachmentAttributes::of)
            .collect();

        resolve(attributes).await
    }

    /// Returns what's attached to the document that's a `T`, such as the users it mentions.
    ///
    /// Something attached twice is returned twice.
    ///
    /// # Errors
    ///
    /// Returns an error when loading the models fails.
    ///
    /// # Panics
    ///
    /// Panics outside of an application.
    pub async fn attachables_of<T: Attachable + Clone>(&self) -> laravel::Result<Vec<T>> {
        let attachments = self.attachments().await?;

        Ok(attachments
            .iter()
            .filter_map(Attachment::downcast_ref)
            .cloned()
            .collect())
    }

    /// Returns the document's galleries.
    ///
    /// # Errors
    ///
    /// Returns an error when loading the models fails.
    ///
    /// # Panics
    ///
    /// Panics outside of an application.
    pub async fn galleries(&self) -> laravel::Result<Vec<AttachmentGallery>> {
        let galleries: Vec<Vec<AttachmentAttributes>> = {
            let tag = attachment_tag();

            self.fragment()
                .find_all("div")
                .iter()
                .filter(|element| is_gallery(element, &tag))
                .filter_map(Element::only_elements)
                .map(|attachments| attachments.iter().map(AttachmentAttributes::of).collect())
                .collect()
        };

        let sizes: Vec<usize> = galleries.iter().map(Vec::len).collect();
        let mut attachments = resolve(galleries.into_iter().flatten().collect()).await?.into_iter();

        Ok(sizes
            .into_iter()
            .map(|size| AttachmentGallery {
                attachments: attachments.by_ref().take(size).collect(),
            })
            .collect())
    }
}

/// Stores the `content` of attachments as HTML, which Lexxy submits as a JSON string, and drops it
/// from attachments of models, which render themselves.
fn normalize_attachments(fragment: Fragment, tag: &str, registry: &Registry) -> Fragment {
    fragment.replace(tag, |attachment| {
        if attachment.attr("content").is_some() {
            let attributes = AttachmentAttributes::of(attachment);
            let is_model = global_id(&attributes).is_some_and(|gid| registry.model(&gid).is_some());

            match attributes.content() {
                Some(html) if !is_model => attachment.set_attr("content", &html),
                _ => attachment.remove_attr("content"),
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
pub(crate) fn is_gallery(element: &Element<'_>, tag: &str) -> bool {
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
