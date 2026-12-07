use laravel::prelude::Newtype;

use crate::fragment::Fragment;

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
#[derive(Debug, Clone, Default, PartialEq, Eq, Newtype)]
pub struct Content(String);

impl Content {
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
