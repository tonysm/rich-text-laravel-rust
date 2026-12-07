//! Converting documents to plain text.

use crate::fragment::{Element, MAX_DEPTH, Node};

/// Converts everything inside an element to plain text.
pub(crate) fn convert(root: &Element<'_>) -> String {
    trim(&children(root, Position::default())).to_owned()
}

#[derive(Clone, Copy, Default)]
struct Position {
    depth: usize,
    /// How many lists it's inside of.
    lists: usize,
}

fn children(parent: &Element<'_>, position: Position) -> String {
    if position.depth > MAX_DEPTH {
        return parent.text();
    }

    let ordered = parent.name() == "ol";
    let mut items = 0;
    let mut text = String::new();

    for node in parent.children() {
        match node {
            Node::Text(value) => text.push_str(trim(&value)),
            Node::Element(child) if child.name() == "li" => {
                items += 1;
                let bullet = if ordered { format!("{items}.") } else { "•".to_owned() };

                text.push_str(&"  ".repeat(position.lists.saturating_sub(1)));
                text.push_str(&bullet);
                text.push(' ');
                text.push_str(trim(&inside(&child, position)));
                text.push('\n');
            }
            Node::Element(child) => text.push_str(&element(&child, position)),
            Node::Other => {}
        }
    }

    text
}

fn inside(element: &Element<'_>, position: Position) -> String {
    let is_list = matches!(&*element.name(), "ul" | "ol");

    children(
        element,
        Position {
            depth: position.depth + 1,
            lists: position.lists + usize::from(is_list),
        },
    )
}

fn element(element: &Element<'_>, position: Position) -> String {
    let name = element.name();

    match &*name {
        "br" => return "\n".to_owned(),
        "script" | "style" => return String::new(),
        _ => {}
    }

    let text = inside(element, position);

    match &*name {
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "p" | "div" | "pre" => block(&text),
        "ul" | "ol" if position.lists > 0 => format!("\n{}", block(&text)),
        "ul" | "ol" => block(&text),
        "blockquote" => match text.trim() {
            "" => block(&text),
            quote => block(&format!("“{quote}”")),
        },
        "figcaption" => format!("[{}]", trim(&text)),
        _ => text,
    }
}

fn block(text: &str) -> String {
    format!("{}\n\n", trim(text))
}

fn trim(text: &str) -> &str {
    text.trim_matches(['\n', '\r'])
}
