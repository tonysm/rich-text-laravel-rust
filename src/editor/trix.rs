use serde_json::{Map, Value};

use super::Editor;
use crate::attachment::{ATTRIBUTES, AttachmentAttributes};
use crate::config::attachment_tag;
use crate::fragment::{Element, Fragment, Replace, escape};

const ATTACHMENT: &str = "data-trix-attachment";
const COMPOSED: &str = "data-trix-attributes";

/// The attributes that Trix keeps in `data-trix-attributes`.
const COMPOSED_ATTRIBUTES: [&str; 2] = ["caption", "presentation"];

/// The [Trix](https://trix-editor.org) editor.
///
/// Trix keeps an attachment's attributes as JSON on a `figure`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Trix;

impl Editor for Trix {
    fn name(&self) -> &str {
        "trix"
    }

    fn input_view(&self) -> &str {
        "rich-text::inputs.trix"
    }

    fn to_canonical(&self, fragment: Fragment) -> Fragment {
        let tag = attachment_tag();

        fragment.replace(&format!("[{ATTACHMENT}]"), |figure| {
            let attributes = attributes_of(figure);

            if attributes.is_empty() {
                Replace::Keep
            } else {
                Replace::Html(attributes.to_html(&tag))
            }
        })
    }

    fn to_editable(&self, fragment: Fragment) -> Fragment {
        fragment.replace(&attachment_tag(), |attachment| {
            Replace::Html(figure(&AttachmentAttributes::of(attachment)))
        })
    }
}

/// The canonical attributes of a Trix attachment.
fn attributes_of(figure: &Element<'_>) -> AttachmentAttributes {
    let mut json = json(figure, ATTACHMENT);
    json.extend(self::json(figure, COMPOSED));

    ATTRIBUTES
        .into_iter()
        .fold(AttachmentAttributes::new(), |attributes, name| {
            match json.get(json_name(name)) {
                Some(Value::String(value)) => attributes.with(name, value),
                Some(value @ (Value::Number(_) | Value::Bool(_))) => attributes.with(name, value.to_string()),
                _ => attributes,
            }
        })
}

/// The Trix attachment with some canonical attributes.
fn figure(attributes: &AttachmentAttributes) -> String {
    let mut attachment = Map::new();
    let mut composed = Map::new();

    for name in ATTRIBUTES {
        let Some(value) = attributes.get(name) else { continue };

        let value = match name {
            "content" => match attributes.content() {
                Some(html) => html.into(),
                None => continue,
            },
            // The PHP package stores `true` as `1`.
            "previewable" => matches!(value, "true" | "1").into(),
            "filesize" | "width" | "height" => value.parse::<u64>().map_or_else(|_| value.into(), Value::from),
            _ => value.into(),
        };

        let json = if COMPOSED_ATTRIBUTES.contains(&name) {
            &mut composed
        } else {
            &mut attachment
        };
        json.insert(json_name(name).to_owned(), value);
    }

    let mut html = format!(
        "<figure {ATTACHMENT}=\"{}\"",
        escape(&Value::from(attachment).to_string())
    );
    if !composed.is_empty() {
        html += &format!(" {COMPOSED}=\"{}\"", escape(&Value::from(composed).to_string()));
    }

    html + "></figure>"
}

/// The name of a canonical attribute in Trix's JSON.
fn json_name(name: &'static str) -> &'static str {
    match name {
        "content-type" => "contentType",
        name => name,
    }
}

fn json(figure: &Element<'_>, name: &str) -> Map<String, Value> {
    let Some(json) = figure.attr(name) else {
        return Map::new();
    };

    serde_json::from_str(&json).unwrap_or_else(|error| {
        tracing::warn!(%error, "Couldn't read the {name} of a Trix attachment");

        Map::new()
    })
}
