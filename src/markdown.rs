//! Helpers for [`Attachable::markdown`](crate::Attachable::markdown).

use url::Url;

use crate::fragment::{Element, MAX_DEPTH, Node};

/// Escapes the text of a Markdown link.
///
/// ```
/// assert_eq!(rich_text::markdown::escape_link_text("a [b]"), r"a \[b\]");
/// ```
#[must_use]
pub fn escape_link_text(text: &str) -> String {
    text.replace('[', "\\[").replace(']', "\\]")
}

/// Escapes the URL of a Markdown link.
///
/// ```
/// assert_eq!(rich_text::markdown::escape_link_url("/a b_(1)"), r"/a%20b_\(1\)");
/// ```
#[must_use]
pub fn escape_link_url(url: &str) -> String {
    let mut escaped = String::with_capacity(url.len());

    // Browsers ignore line breaks and tabs in URLs...
    for character in url.trim().chars().filter(|c| !matches!(c, '\n' | '\r' | '\t')) {
        match character {
            ' ' => escaped.push_str("%20"),
            '(' | ')' | '\\' => escaped.extend(['\\', character]),
            _ => escaped.push(character),
        }
    }

    escaped
}

/// Converts everything inside an element to Markdown.
pub(crate) fn convert(root: &Element<'_>) -> String {
    children(root, 0).trim().to_owned()
}

/// Emphasis stays apart from other Markdown until its siblings are joined, so that
/// `<b>a</b><b>b</b>` becomes `**ab**`.
enum Part {
    Text(String),
    Bold(String),
    Italic(String),
}

impl Part {
    fn into_markdown(self) -> String {
        match self {
            Self::Text(text) => text,
            Self::Bold(text) => emphasize(&text, "**"),
            Self::Italic(text) => emphasize(&text, "*"),
        }
    }
}

/// Markers don't work next to spaces, so those move outside.
fn emphasize(text: &str, marker: &str) -> String {
    let inner = text.trim();

    if inner.is_empty() {
        return text.to_owned();
    }

    let leading = &text[..text.len() - text.trim_start().len()];
    let trailing = &text[text.trim_end().len()..];

    format!("{leading}{marker}{inner}{marker}{trailing}")
}

fn children(parent: &Element<'_>, depth: usize) -> String {
    if depth > MAX_DEPTH {
        return parent.text();
    }

    let nodes = parent.children();

    let parts = nodes.iter().enumerate().map(|(index, node)| match node {
        Node::Text(text) => {
            let is_inline = |node: &Node<'_>| match node {
                Node::Text(_) => true,
                Node::Element(element) => !BLOCKS.contains(&&*element.name()),
                Node::Other => false,
            };
            let previous = index.checked_sub(1).and_then(|index| nodes.get(index));
            let separates = previous
                .zip(nodes.get(index + 1))
                .is_some_and(|(previous, next)| is_inline(previous) || is_inline(next));

            Part::Text(if separates || !text.trim().is_empty() {
                text.clone()
            } else {
                String::new()
            })
        }
        Node::Element(child) => element(child, depth + 1),
        Node::Other => Part::Text(String::new()),
    });

    let mut merged: Vec<Part> = Vec::new();

    for part in parts {
        match (merged.last_mut(), part) {
            (Some(Part::Bold(last)), Part::Bold(text)) | (Some(Part::Italic(last)), Part::Italic(text)) => {
                last.push_str(&text);
            }
            (_, part) => merged.push(part),
        }
    }

    let mut markdown = String::new();

    for part in merged {
        let part = part.into_markdown();

        // A block that follows text starts on its own line...
        if !markdown.is_empty() && !markdown.ends_with('\n') && part.ends_with("\n\n") {
            markdown.push('\n');
        }
        markdown.push_str(&part);
    }

    markdown
}

fn element(element: &Element<'_>, depth: usize) -> Part {
    let name = element.name();

    Part::Text(match &*name {
        "br" => "\n".to_owned(),
        "hr" => "---\n\n".to_owned(),
        "script" | "style" => String::new(),
        "ul" | "ol" => list(element, name == "ol", depth),
        "tr" => row(element, depth),
        _ => {
            let inner = children(element, depth);

            match &*name {
                "b" | "strong" if !element.is_inside(&["b", "strong"]) => return Part::Bold(inner),
                "i" | "em" if !element.is_inside(&["i", "em"]) => return Part::Italic(inner),
                "s" if !element.is_inside(&["s"]) => format!("~~{inner}~~"),
                "code" if element.parent_name() != "pre" => format!("`{inner}`"),
                "pre" => {
                    let language = element.attr("data-language").unwrap_or_default();

                    format!("```{language}\n{}\n```\n\n", inner.trim())
                }
                "p" => format!("{inner}\n\n"),
                "h1" => format!("# {inner}\n\n"),
                "h2" => format!("## {inner}\n\n"),
                "h3" => format!("### {inner}\n\n"),
                "h4" => format!("#### {inner}\n\n"),
                "h5" => format!("##### {inner}\n\n"),
                "h6" => format!("###### {inner}\n\n"),
                "blockquote" => {
                    let lines: Vec<String> = inner.trim_end().lines().map(|line| format!("> {line}")).collect();

                    format!("{}\n\n", lines.join("\n"))
                }
                "a" => match element.attr("href").filter(|href| is_allowed(href)) {
                    Some(href) => format!("[{}]({})", escape_link_text(&inner), escape_link_url(&href)),
                    None => inner,
                },
                "summary" => format!("**{inner}**\n\n"),
                "table" => format!("{inner}\n"),
                _ => inner,
            }
        }
    })
}

fn list(list: &Element<'_>, ordered: bool, depth: usize) -> String {
    let mut lines = Vec::new();
    let mut number = 0;

    for item in elements(list) {
        let text = children(&item, depth + 1);

        for (index, line) in text.lines().filter(|line| !line.trim().is_empty()).enumerate() {
            // Editors put nested lists in an item of their own...
            if index > 0 || is_list_item(line) {
                lines.push(format!("  {line}"));
            } else if ordered {
                number += 1;
                lines.push(format!("{number}. {line}"));
            } else {
                lines.push(format!("- {line}"));
            }
        }
    }

    format!("{}\n\n", lines.join("\n"))
}

fn is_list_item(line: &str) -> bool {
    let after_number = line.trim_start_matches(|c: char| c.is_ascii_digit());

    line.starts_with("- ") || (after_number.len() < line.len() && after_number.starts_with(". "))
}

fn row(row: &Element<'_>, depth: usize) -> String {
    let cells: Vec<Element<'_>> = elements(row).collect();
    let texts: Vec<String> = cells
        .iter()
        .map(|cell| children(cell, depth + 1).trim().to_owned())
        .collect();
    let mut markdown = format!("| {} |\n", texts.join(" | "));

    if cells.iter().all(|cell| cell.name() == "th") {
        markdown.push_str(&format!("| {} |\n", vec!["---"; cells.len()].join(" | ")));
    }

    markdown
}

fn elements<'a>(parent: &Element<'a>) -> impl Iterator<Item = Element<'a>> {
    parent.children().into_iter().filter_map(|node| match node {
        Node::Element(element) => Some(element),
        _ => None,
    })
}

fn is_allowed(href: &str) -> bool {
    match Url::parse(href) {
        Ok(url) => matches!(url.scheme(), "http" | "https" | "ftp" | "mailto" | "tel"),
        Err(error) => !href.trim().is_empty() && error == url::ParseError::RelativeUrlWithoutBase,
    }
}

const BLOCKS: [&str; 39] = [
    "address",
    "article",
    "aside",
    "blockquote",
    "details",
    "dialog",
    "dd",
    "div",
    "dl",
    "dt",
    "fieldset",
    "figcaption",
    "figure",
    "footer",
    "form",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "hgroup",
    "hr",
    "li",
    "main",
    "nav",
    "ol",
    "p",
    "pre",
    "section",
    "table",
    "thead",
    "tbody",
    "tfoot",
    "tr",
    "td",
    "th",
    "ul",
];
