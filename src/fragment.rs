//! Parsed HTML. The parser stays private to this module.

use std::convert::Infallible;
use std::fmt;

use dom_query::{Document, NodeRef};

use crate::{markdown, plain_text};

/// A piece of parsed HTML, which editors turn into the format that's stored and back.
///
/// ```
/// use rich_text::{Fragment, Replace};
///
/// let fragment = Fragment::parse("<h1>Hi</h1><p>there</p>")
///     .replace("h1", |heading| Replace::Html(format!("<h2>{}</h2>", heading.inner_html())));
///
/// assert_eq!(fragment.to_html(), "<h2>Hi</h2><p>there</p>");
/// ```
#[derive(Clone)]
pub struct Fragment(Document);

impl Fragment {
    /// Parses some HTML the way a browser does, so any text is valid.
    #[must_use]
    pub fn parse(html: &str) -> Self {
        Self(Document::fragment(html))
    }

    /// Returns the fragment's HTML.
    #[must_use]
    pub fn to_html(&self) -> String {
        self.0.html_root().inner_html().to_string()
    }

    /// Returns the fragment's text.
    #[must_use]
    pub fn text(&self) -> String {
        self.0.html_root().text().to_string()
    }

    /// Returns the fragment as plain text.
    #[must_use]
    pub fn to_plain_text(&self) -> String {
        plain_text::convert(&Element(self.0.html_root()))
    }

    /// Returns the fragment as Markdown.
    #[must_use]
    pub fn to_markdown(&self) -> String {
        markdown::convert(&Element(self.0.html_root()))
    }

    /// Returns the elements that match a CSS selector, in document order.
    ///
    /// # Panics
    ///
    /// Panics when the selector isn't valid.
    #[must_use]
    pub fn find_all(&self, selector: &str) -> Vec<Element<'_>> {
        self.0.select(selector).nodes().iter().copied().map(Element).collect()
    }

    /// Replaces each element that matches a CSS selector with what `with` returns for it.
    ///
    /// An element inside one that was replaced isn't visited.
    ///
    /// # Panics
    ///
    /// Panics when the selector isn't valid.
    #[must_use]
    pub fn replace(self, selector: &str, mut with: impl FnMut(&Element<'_>) -> Replace) -> Self {
        match self.try_replace(selector, |element| Ok::<_, Infallible>(with(element))) {
            Ok(fragment) => fragment,
            Err(never) => match never {},
        }
    }

    /// Replaces elements like [`replace`](Self::replace), and stops at the first error.
    pub(crate) fn try_replace<E>(
        self,
        selector: &str,
        mut with: impl FnMut(&Element<'_>) -> Result<Replace, E>,
    ) -> Result<Self, E> {
        let mut replaced = Vec::new();

        for element in self.find_all(selector) {
            if element
                .0
                .ancestors(None)
                .iter()
                .any(|parent| replaced.contains(&parent.id))
            {
                continue;
            }

            match with(&element)? {
                Replace::Keep => continue,
                Replace::Html(html) => element.0.before_html(html),
                Replace::Text(text) => element.0.before_html(escape(&text)),
            }

            element.0.remove_from_parent();
            replaced.push(element.0.id);
        }

        Ok(self)
    }
}

impl fmt::Debug for Fragment {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_tuple("Fragment").field(&self.to_html()).finish()
    }
}

/// What [`Fragment::replace`] does with an element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Replace {
    /// Leaves the element in place, with any changes made to its attributes.
    Keep,
    /// Puts HTML in the element's place.
    Html(String),
    /// Puts text in the element's place.
    Text(String),
}

/// How deep a document is converted. Text that's deeper loses its formatting, rather than overflowing
/// the stack.
pub(crate) const MAX_DEPTH: usize = 128;

/// What's inside of an element.
pub(crate) enum Node<'a> {
    Text(String),
    Element(Element<'a>),
    Other,
}

/// An element of a [`Fragment`].
#[derive(Clone, Copy)]
pub struct Element<'a>(NodeRef<'a>);

impl<'a> Element<'a> {
    /// Returns what's inside of the element.
    pub(crate) fn children(&self) -> Vec<Node<'a>> {
        self.0
            .children()
            .into_iter()
            .map(|node| {
                if node.is_text() {
                    Node::Text(node.text().to_string())
                } else if node.is_element() {
                    Node::Element(Element(node))
                } else {
                    Node::Other
                }
            })
            .collect()
    }
}

impl Element<'_> {
    /// Returns the tag's name in lowercase.
    #[must_use]
    pub fn name(&self) -> String {
        self.0.node_name().map(|name| name.to_string()).unwrap_or_default()
    }

    /// Returns the value of an attribute.
    #[must_use]
    pub fn attr(&self, name: &str) -> Option<String> {
        self.0.attr(name).map(|value| value.to_string())
    }

    /// Returns every attribute's name and value.
    #[must_use]
    pub fn attrs(&self) -> Vec<(String, String)> {
        self.0
            .attrs()
            .into_iter()
            .map(|attribute| (attribute.name.local.to_string(), attribute.value.to_string()))
            .collect()
    }

    /// Sets an attribute in the fragment.
    pub fn set_attr(&self, name: &str, value: &str) {
        self.0.set_attr(name, value);
    }

    /// Removes an attribute from the fragment.
    pub fn remove_attr(&self, name: &str) {
        self.0.remove_attr(name);
    }

    /// Returns the elements inside the element, or `None` when there's anything else but
    /// whitespace.
    pub(crate) fn only_elements(&self) -> Option<Vec<Self>> {
        let mut elements = Vec::new();

        for node in self.0.children() {
            if node.is_element() {
                elements.push(Self(node));
            } else if !(node.is_text() && node.text().trim().is_empty()) {
                return None;
            }
        }

        Some(elements)
    }

    /// Returns the tag's name of the element that this one is in.
    pub(crate) fn parent_name(&self) -> String {
        self.0.parent().map(|parent| Element(parent).name()).unwrap_or_default()
    }

    /// Returns whether one of the closest elements around this one has one of the names.
    pub(crate) fn is_inside(&self, names: &[&str]) -> bool {
        self.0
            .ancestors(Some(4))
            .into_iter()
            .any(|ancestor| names.contains(&&*Element(ancestor).name()))
    }

    /// Removes every attribute from the element.
    pub(crate) fn remove_attrs(&self) {
        self.0.remove_all_attrs();
    }

    /// Returns the text inside the element.
    #[must_use]
    pub fn text(&self) -> String {
        self.0.text().to_string()
    }

    /// Returns the HTML inside the element.
    #[must_use]
    pub fn inner_html(&self) -> String {
        self.0.inner_html().to_string()
    }

    /// Returns the HTML of the element.
    #[must_use]
    pub fn to_html(&self) -> String {
        self.0.html().to_string()
    }
}

impl fmt::Debug for Element<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_tuple("Element").field(&self.to_html()).finish()
    }
}

/// Escapes text for HTML content and double-quoted attributes.
pub(crate) fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
