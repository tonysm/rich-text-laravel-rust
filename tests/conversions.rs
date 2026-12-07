mod common;

use common::configure;
use laravel::Application;
use laravel::model::{create, model};
use laravel::view::Html;
use rich_text::{Attachable, AttachableModel, Content, RenderOptions, RichTextServiceProvider};

#[model]
pub struct User {
    pub id: i64,
    pub name: String,
}

impl Attachable for User {
    fn render(&self, _: &RenderOptions) -> laravel::Result<Html> {
        Ok(Html::raw("user"))
    }

    fn plain_text(&self, _: Option<&str>) -> String {
        format!("<@{}>", self.name)
    }

    fn markdown(&self, caption: Option<&str>) -> String {
        caption.unwrap_or(&self.name).to_owned()
    }
}

fn create() -> Application {
    configure()
        .with_providers(|providers| {
            providers.add(RichTextServiceProvider::new().attachable::<User>());
        })
        .create()
}

async fn plain_text(html: &str) -> String {
    Content::new(html).to_plain_text().await.unwrap()
}

async fn markdown(html: &str) -> String {
    Content::new(html).to_markdown().await.unwrap()
}

#[laravel::test(app = create)]
async fn converts_to_plain_text_like_php() {
    for (html, expected) in PLAIN_TEXT {
        assert_eq!(plain_text(html).await, *expected, "{html}");
    }
}

#[laravel::test(app = create)]
async fn converts_to_markdown_like_php() {
    for (html, expected) in MARKDOWN {
        assert_eq!(markdown(html).await, *expected, "{html}");
    }
}

#[laravel::test(app = create)]
async fn plain_text_is_better_than_phps() {
    for (html, expected) in [
        ("<p>a &amp; &lt;b&gt;</p>", "a & <b>"),
        ("<ol>\n<li>a</li>\n<li>b</li>\n</ol>", "1. a\n2. b"),
        ("<blockquote><p>a</p><p>b</p></blockquote>", "“a\n\nb”"),
        ("<blockquote></blockquote><p>a</p>", "a"),
        (
            "<p>a</p><ul><li>b</li></ul><ul><li>c<ul><li>d</li></ul></li></ul>",
            "a\n\n• b\n\n• c\n  • d",
        ),
    ] {
        assert_eq!(plain_text(html).await, expected, "{html}");
    }
}

#[laravel::test(app = create)]
async fn markdown_is_better_than_phps() {
    for (html, expected) in [
        ("<p>a<strong></strong>b</p>", "ab"),
        (
            "<ol><li>a</li><li><ol><li>b</li></ol></li><li>c</li></ol>",
            "1. a\n  1. b\n2. c",
        ),
        ("<ul><li>-5 degrees</li></ul>", "- -5 degrees"),
        (r#"<a href="/a b">x</a>"#, "[x](/a%20b)"),
    ] {
        assert_eq!(markdown(html).await, expected, "{html}");
    }
}

#[laravel::test(app = create)]
async fn markdown_doesnt_link_to_scripts() {
    for url in [
        " javascript:alert(1)",
        "java\tscript:alert(1)",
        "JAVASCRIPT:alert(1)",
        "data:text/html,x",
    ] {
        assert_eq!(markdown(&format!(r#"<a href="{url}">x</a>"#)).await, "x");

        for kind in ["image/png", "application/pdf"] {
            let html = format!(r#"<rich-text-attachment content-type="{kind}" url="{url}"></rich-text-attachment>"#);
            assert_eq!(markdown(&html).await, "☒");
        }
    }
}

#[laravel::test(app = create)]
async fn converts_attached_models() -> laravel::Result<()> {
    let user = create!(User { name: "Ana" }).await?;
    let sgid = user.to_rich_text_sgid();
    let html = format!(r#"<p>Hi <rich-text-attachment sgid="{sgid}"></rich-text-attachment>!</p>"#);
    let captioned = format!(r#"<rich-text-attachment sgid="{sgid}" caption="Captioned"></rich-text-attachment>"#);

    assert_eq!(plain_text(&html).await, "Hi <@Ana>!");
    assert_eq!(markdown(&html).await, "Hi Ana!");
    assert_eq!(markdown(&captioned).await, "Captioned");

    user.delete().await?;
    assert_eq!(plain_text(&html).await, "Hi [Missing Attachment]!");
    assert_eq!(markdown(&html).await, "Hi ☒!");

    Ok(())
}

#[laravel::test(app = create)]
async fn nested_documents_dont_overflow_the_stack() {
    for tag in ["div", "ul", "b", "blockquote"] {
        let html = format!("<p>Hi</p>{}there", format!("<{tag}>").repeat(3_000));
        let content = Content::new(&html);

        assert!(content.to_plain_text().await.unwrap().contains("there"));
        assert!(content.to_markdown().await.unwrap().contains("there"));
        let _ = content.render().await.unwrap();
        content.to_editor_html().await.unwrap();
    }

    let nested = format!("{}How are you?{}", "<div>".repeat(100), "</div>".repeat(100));
    assert_eq!(
        plain_text(&format!("<div>Hello world!</div>{nested}")).await,
        "Hello world!\n\nHow are you?"
    );
}

#[test]
fn handlers_can_await_conversions() {
    fn assert_send<T: Send>(_: T) {}

    let content = Content::default();
    assert_send(content.to_plain_text());
    assert_send(content.to_markdown());
}

#[rustfmt::skip]
const PLAIN_TEXT: &[(&str, &str)] = &[
    (r##"<p>Hello World!</p><p>How are you?</p>"##, "Hello World!\n\nHow are you?"),
    (r##"<blockquote>Hello world!</blockquote><blockquote>How are you?</blockquote>"##, "“Hello world!”\n\n“How are you?”"),
    (r##"<p>Hello world!</p><ol><li>list1</li></ol><ol><li>list2</li></ol><p>How are you?</p>"##, "Hello world!\n\n1. list1\n\n1. list2\n\nHow are you?"),
    (r##"<p>Hello world!</p><ul><li>list1</li></ul><ul><li>list2</li></ul><p>How are you?</p>"##, "Hello world!\n\n• list1\n\n• list2\n\nHow are you?"),
    (r##"<ul><li>one</li><li>two</li><li>three</li></ul>"##, "• one\n• two\n• three"),
    (r##"<li>one</li><li>two</li><li>three</li>"##, "• one\n• two\n• three"),
    (r##"<ul><li>Item 1<ul><li>Item 2</li></ul></li></ul>"##, "• Item 1\n  • Item 2"),
    (r##"<ol><li>Item 1<ol><li>Item 2</li></ol></li></ol>"##, "1. Item 1\n  1. Item 2"),
    (r##"<ul><li>Item 0</li><li>Item 1<ul><li>Item A<ol><li>Item i</li><li>Item ii</li></ol></li><li>Item B<ul><li>Item i</li></ul></li></ul></li><li>Item 2</li></ul>"##, "• Item 0\n• Item 1\n  • Item A\n    1. Item i\n    2. Item ii\n  • Item B\n    • Item i\n• Item 2"),
    (r##"<p>Hello world!<br>one<br>two<br>three</p>"##, "Hello world!\none\ntwo\nthree"),
    (r##"<div>Hello world!</div><div>How are you?</div>"##, "Hello world!\n\nHow are you?"),
    (r##"Hello world! <figcaption>A condor in the mountain</figcaption>"##, r##"Hello world! [A condor in the mountain]"##),
    (r##"Hello world! <rich-text-attachment url="http://example.com/cat.jpg" content-type="image" caption="Cat"></rich-text-attachment>"##, r##"Hello world! [Cat]"##),
    (r##"<div><strong>Hello </strong>world!</div>"##, r##"Hello world!"##),
    (r##"<strong>H<i><em>e</em></i>llo<br></strong>How are you?"##, "Hello\nHow are you?"),
    ("<div>Hello</div>\n<br>\n<figure data-trix-attachment='{\"contentType\": \"text/html\", \"content\": \"<hr>\"}'></figure>\n<br>\n<div>World</div>", "Hello\n\n\n\nWorld"),
    ("<div>Hello</div>\n<br>\n<figure data-trix-attachment='{\"contentType\": \"text/html\", \"content\": \"<p>hello</p>\"}'></figure>\n<br>\n<div>World</div>", "Hello\n\n\nhello\nWorld"),
    (r##"<h1>Hello world!</h1><div>How are you?</div>"##, "Hello world!\n\nHow are you?"),
    (r##"<h2>Hello world!</h2><div>How are you?</div>"##, "Hello world!\n\nHow are you?"),
    (r##"<h3>Hello world!</h3><div>How are you?</div>"##, "Hello world!\n\nHow are you?"),
    (r##"<h4>Hello world!</h4><div>How are you?</div>"##, "Hello world!\n\nHow are you?"),
    (r##"<h5>Hello world!</h5><div>How are you?</div>"##, "Hello world!\n\nHow are you?"),
    (r##"<h6>Hello world!</h6><div>How are you?</div>"##, "Hello world!\n\nHow are you?"),
];

#[rustfmt::skip]
const MARKDOWN: &[(&str, &str)] = &[
    (r##"hello world"##, r##"hello world"##),
    (r##"<strong>hello</strong>"##, r##"**hello**"##),
    (r##"<b>hello</b>"##, r##"**hello**"##),
    (r##"<em>hello</em>"##, r##"*hello*"##),
    (r##"<i>hello</i>"##, r##"*hello*"##),
    (r##"<s>hello</s>"##, r##"~~hello~~"##),
    (r##"<code>hello</code>"##, r##"`hello`"##),
    (r##"<strong><em>hello</em></strong>"##, r##"***hello***"##),
    (r##"<b><strong>hello</strong></b>"##, r##"**hello**"##),
    (r##"<p>a<strong> hello </strong>b</p>"##, r##"a **hello** b"##),
    (r##"<p>a<em> hello </em>b</p>"##, r##"a *hello* b"##),
    (r##"<b><code><strong>asdf</strong></code></b>"##, r##"**`asdf`**"##),
    (r##"<p>aaa <b><code><strong>bb</strong></code></b><b><strong> or </strong></b><b><code><strong>cc</strong></code></b> ddd</p>"##, r##"aaa **`bb` or `cc`** ddd"##),
    (r##"<p><i><code><em>foo</em></code></i><i><em> and </em></i><i><code><em>bar</em></code></i></p>"##, r##"*`foo` and `bar`*"##),
    (r##"<p><i><b><code><strong>foo</strong></code></b></i><i><b><strong> and </strong></b></i><i><b><code><strong>bar</strong></code></b></i></p>"##, r##"***`foo`** **and** **`bar`***"##),
    (r##"<p>hello</p><p>world</p>"##, "hello\n\nworld"),
    (r##"<h1>hello</h1>"##, r##"# hello"##),
    (r##"<h2>hello</h2>"##, r##"## hello"##),
    (r##"<h3>hello</h3>"##, r##"### hello"##),
    (r##"<h4>hello</h4>"##, r##"#### hello"##),
    (r##"<h5>hello</h5>"##, r##"##### hello"##),
    (r##"<h6>hello</h6>"##, r##"###### hello"##),
    (r##"<blockquote>hello</blockquote>"##, r##"> hello"##),
    ("<blockquote>line1\nline2</blockquote>", "> line1\n> line2"),
    (r##"<blockquote>this is a quote<blockquote>of a quote</blockquote></blockquote>"##, "> this is a quote\n> > of a quote"),
    (r##"hello<br>world"##, "hello\nworld"),
    (r##"<hr>"##, r##"---"##),
    (r##"<pre>hello</pre>"##, "```\nhello\n```"),
    (r##"<pre><code>hello</code></pre>"##, "```\nhello\n```"),
    (r##"<pre data-language="php" data-highlight-language="php">&lt;?= 'hello world' ?&gt;</pre>"##, "```php\n<?= 'hello world' ?>\n```"),
    (r##"<pre>hello</pre><p>world</p>"##, "```\nhello\n```\n\nworld"),
    (r##"<p>before</p><ul><li>one</li><li>two</li><li>three</li></ul><p>after</p>"##, "before\n\n- one\n- two\n- three\n\nafter"),
    (r##"<p>before</p><ol><li>one</li><li>two</li><li>three</li></ol><p>after</p>"##, "before\n\n1. one\n2. two\n3. three\n\nafter"),
    (r##"<p>before</p><ul><li></li><li>real</li></ul><p>after</p>"##, "before\n\n- real\n\nafter"),
    (r##"<ul><li>one<ul><li>nested</li></ul></li><li>two</li></ul>"##, "- one\n  - nested\n- two"),
    ("                <ul>\n                  <li>top 1</li>\n                  <li>top 2</li>\n                  <li>\n                    <ul>\n                      <li>nested 1</li>\n                      <li>nested 2</li>\n                    </ul>\n                  </li>\n                </ul>", "- top 1\n- top 2\n  - nested 1\n  - nested 2"),
    ("                <ul>\n                  <li>Item 1</li>\n                  <li>\n                    <ul>\n                      <li>Subitem</li>\n                    </ul>\n                  </li>\n                  <li>Item 2</li>\n                </ul>\n                <p>Paragraph</p>", "- Item 1\n  - Subitem\n- Item 2\n\nParagraph"),
    (r##"<a href="https://example.com">click here</a>"##, r##"[click here](https://example.com)"##),
    (r##"<a href="https://example.com"><strong>bold link</strong></a>"##, r##"[**bold link**](https://example.com)"##),
    (r##"<a><strong>click here</strong></a>"##, r##"**click here**"##),
    (r##"<a href="mailto:test@example.com">email</a>"##, r##"[email](mailto:test@example.com)"##),
    (r##"<a href="tel:+1234567890">call</a>"##, r##"[call](tel:+1234567890)"##),
    (r##"<a href="/about">page</a>"##, r##"[page](/about)"##),
    (r##"<a href="/docs/v1:notes">notes</a>"##, r##"[notes](/docs/v1:notes)"##),
    (r##"<a href="javascript:alert(1)">click here</a>"##, r##"click here"##),
    ("                <table>\n                  <thead><tr><th>Name</th><th>Age</th></tr></thead>\n                  <tbody><tr><td>Alice</td><td>30</td></tr></tbody>\n                </table>", "| Name | Age |\n| --- | --- |\n| Alice | 30 |"),
    (r##"<table><tr><td><strong>bold</strong></td><td><em>italic</em></td></tr></table>"##, r##"| **bold** | *italic* |"##),
    (r##"<table><tr><td>a</td><td>b</td></tr><tr><td>c</td><td>d</td></tr></table>"##, "| a | b |\n| c | d |"),
    (r##"<table><tbody><tr><th><p>a</p></th><th><p>b</p></th><th><p>c</p></th></tr><tr><th><p>1</p></th><td><p>asdf</p></td><td><p>asdf</p></td></tr><tr><th><p>2</p></th><td><p>asdf</p></td><td><p>asdf</p></td></tr></tbody></table>"##, "| a | b | c |\n| --- | --- | --- |\n| 1 | asdf | asdf |\n| 2 | asdf | asdf |"),
    (r##"<details><summary>Click to expand</summary>Hidden content</details>"##, "**Click to expand**\n\nHidden content"),
    (r##""##, r##""##),
    (r##"<p>  hello  </p>"##, r##"hello"##),
    (r##"<p>asdf &lt; asdf &amp; asdf &gt; asdf</p>"##, r##"asdf < asdf & asdf > asdf"##),
    (r##"<asdf>hello</asdf>"##, r##"hello"##),
    (r##"<div>  hello  </div>"##, r##"hello"##),
    (r##"<span>  hello  </span>"##, r##"hello"##),
    ("                <script type=\"javascript\">\n                  console.log(\"message\");\n                </script>\n                <div>hello</div>", r##"hello"##),
    ("                <style type=\"text/css\">\n                  body { color: red; }\n                </style>\n                <div>hello</div>", r##"hello"##),
    (r##"<rich-text-attachment content-type="image/png" url="https://example.com/photo.png" caption="A photo"></rich-text-attachment>"##, r##"![A photo](https://example.com/photo.png)"##),
    (r##"<rich-text-attachment content-type="image/jpeg" url="https://example.com/photo.jpg" filename="photo.jpg"></rich-text-attachment>"##, r##"![Image](https://example.com/photo.jpg)"##),
    (r##"<rich-text-attachment content-type="text/html" content="<strong>hello</strong>"></rich-text-attachment>"##, r##"**hello**"##),
    (r##"<rich-text-attachment content-type="text/html" content="&lt;strong&gt;hello&lt;/strong&gt;"></rich-text-attachment>"##, r##"**hello**"##),
    (r##"Hello world! <rich-text-attachment url="http://example.com/cat.jpg" content-type="image/jpeg" caption="Cat"></rich-text-attachment>"##, r##"Hello world! ![Cat](http://example.com/cat.jpg)"##),
    (r##"<rich-text-attachment content-type="image/jpeg" url="https://example.com/a.jpg" caption="A"></rich-text-attachment> <rich-text-attachment content-type="image/jpeg" url="https://example.com/b.jpg" caption="B"></rich-text-attachment>"##, r##"![A](https://example.com/a.jpg) ![B](https://example.com/b.jpg)"##),
    (r##"<code>a</code> <code>b</code>"##, r##"`a` `b`"##),
    (r##"<s>a</s> <s>b</s>"##, r##"~~a~~ ~~b~~"##),
    (r##"<a href="https://example.com/page_(1)">click [here]</a>"##, "[click \\[here\\]](https://example.com/page_\\(1\\))"),
    (r##"<rich-text-attachment content-type="image/jpeg" url="https://example.com/image_(1).jpg" caption="Photo"></rich-text-attachment>"##, "![Photo](https://example.com/image_\\(1\\).jpg)"),
    (r##"<rich-text-attachment content-type="application/pdf" url="https://example.com/report.pdf" filename="report.pdf"></rich-text-attachment>"##, r##"[report.pdf](https://example.com/report.pdf)"##),
    (r##"<rich-text-attachment content-type="application/pdf" url="https://example.com/report_(1).pdf" filename="report.pdf"></rich-text-attachment>"##, "[report.pdf](https://example.com/report_\\(1\\).pdf)"),
    (r##"<s><s>hello</s></s>"##, r##"~~hello~~"##),
];
