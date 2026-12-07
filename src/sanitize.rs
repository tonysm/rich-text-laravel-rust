//! Cleaning the HTML that users wrote.

use std::collections::HashSet;
use std::sync::Arc;

use ammonia::Builder;
use url::Url;

use crate::attachment::{ATTRIBUTES, AttachmentAttributes};
use crate::fragment::{Fragment, Replace};
use crate::registry::Registry;

/// Changes what's allowed in documents.
pub(crate) type Customize = Arc<dyn for<'a> Fn(&mut Builder<'a>) + Send + Sync>;

/// Removes what isn't allowed from a canonical document.
pub(crate) fn sanitize(html: &str, tag: &str, registry: &Registry) -> Fragment {
    // Attachments aren't allowed inside attachments...
    let nested = builder(registry);
    let schemes = nested.clone_url_schemes();

    let mut document = builder(registry);
    document.add_tags([tag]).add_tag_attributes(tag, ATTRIBUTES);

    let clean = document.clean(html).to_string();

    // The attributes of attachments hold HTML and URLs, which are only text to ammonia...
    Fragment::parse(&clean).replace(tag, |attachment| {
        for name in ["url", "href"] {
            if attachment.attr(name).is_some_and(|url| !is_allowed(&url, &schemes)) {
                attachment.remove_attr(name);
            }
        }

        if attachment.attr("content").is_some() {
            match AttachmentAttributes::of(attachment).content() {
                Some(html) => attachment.set_attr("content", &nested.clean(&html).to_string()),
                None => attachment.remove_attr("content"),
            }
        }

        Replace::Keep
    })
}

fn builder(registry: &Registry) -> Builder<'_> {
    let mut builder = Builder::default();

    builder
        .add_generic_attributes(["class"])
        .add_tag_attributes("pre", ["data-language"])
        .add_tag_attributes("code", ["data-language"])
        // Lexxy highlights text with these...
        .add_tag_attributes("mark", ["style"])
        .add_tag_attributes("span", ["style"])
        .filter_style_properties(["color", "background-color"].into());

    if let Some(customize) = &registry.sanitizer {
        customize(&mut builder);
    }

    builder
}

fn is_allowed(url: &str, schemes: &HashSet<&str>) -> bool {
    match Url::parse(url) {
        Ok(url) => schemes.contains(url.scheme()),
        Err(error) => error == url::ParseError::RelativeUrlWithoutBase,
    }
}
