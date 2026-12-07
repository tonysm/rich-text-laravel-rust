use rich_text::{Fragment, Replace};

#[test]
fn parses_and_serializes_html() {
    for html in [
        "",
        "plain text",
        "<h1>Hey there</h1>",
        "<div>a<br></div>",
        "<div>Emojis 🎉🎉🎉</div>",
        "<p>a &lt;b&gt; &amp; c</p>",
        "<p>one</p>\n<p>two</p>",
        r#"<p>Hi <rich-text-attachment sgid="abc"></rich-text-attachment>!</p>"#,
        r#"<pre data-language="rust">fn main() {}</pre>"#,
    ] {
        assert_eq!(Fragment::parse(html).to_html(), html);
    }
}

#[test]
fn finds_all() {
    let fragment = Fragment::parse(r#"<div>x</div><a href="/1">one</a><p><a href="/2">two</a></p>"#);
    let links = fragment.find_all("a");

    assert_eq!(links.len(), 2);
    assert_eq!(links[0].name(), "a");
    assert_eq!(links[0].text(), "one");
    assert_eq!(links[1].attr("href").as_deref(), Some("/2"));
    assert_eq!(links[1].attr("missing"), None);
    assert_eq!(links[1].to_html(), r#"<a href="/2">two</a>"#);
}

#[test]
fn replaces_with_html() {
    let fragment = Fragment::parse("<div>same</div><h1>old</h1><h1>old</h1>");
    let replaced = fragment
        .clone()
        .replace("h1", |_| Replace::Html("<b>new</b> title".into()));

    assert_eq!(replaced.to_html(), "<div>same</div><b>new</b> title<b>new</b> title");
    assert_eq!(fragment.to_html(), "<div>same</div><h1>old</h1><h1>old</h1>");
}

#[test]
fn replaces_with_nothing() {
    let fragment = Fragment::parse("<p>a<b>x</b>c</p>").replace("b", |_| Replace::Html(String::new()));

    assert_eq!(fragment.to_html(), "<p>ac</p>");
}

#[test]
fn replacing_with_text_escapes_it() {
    let fragment = Fragment::parse("<p><b>x</b></p>").replace("b", |_| Replace::Text("<script> & \"".into()));

    assert_eq!(fragment.to_html(), "<p>&lt;script&gt; &amp; \"</p>");
}

#[test]
fn keeps_elements_with_their_changes() {
    let fragment = Fragment::parse(r#"<a class="x" href="/">a</a>"#).replace("a", |link| {
        link.set_attr("href", "/new?a=1&b=2");
        link.remove_attr("class");
        Replace::Keep
    });

    assert_eq!(fragment.to_html(), r#"<a href="/new?a=1&amp;b=2">a</a>"#);
}

#[test]
fn skips_elements_inside_replaced_ones_and_replacements() {
    let mut visits = 0;
    let fragment = Fragment::parse("<div><div>inner</div></div>").replace("div", |_| {
        visits += 1;
        Replace::Html("<div>new</div>".into())
    });

    assert_eq!(visits, 1);
    assert_eq!(fragment.to_html(), "<div>new</div>");
}

#[test]
fn a_fragment_can_move_between_threads() {
    fn assert_send<T: Send>() {}

    assert_send::<Fragment>();
}
