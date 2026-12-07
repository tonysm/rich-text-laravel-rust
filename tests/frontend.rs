mod common;

use common::{configure, configure_with};
use laravel::Application;
use laravel::foundation::ApplicationBuilder;
use laravel::testing::MakesHttpRequests;
use laravel::view::{data, view};
use rich_text::{Content, Editor, RichTextServiceProvider};

struct Custom;

impl Editor for Custom {
    fn name(&self) -> &str {
        "custom"
    }

    fn input_view(&self) -> &str {
        "test::custom"
    }
}

fn with_views(builder: ApplicationBuilder) -> ApplicationBuilder {
    builder.with_views(|views, _| {
        views.namespace("test", "tests/views");
    })
}

fn lexxy() -> Application {
    with_views(configure()).create()
}

fn trix() -> Application {
    with_views(configure()).with_env("RICH_TEXT_EDITOR", "trix").create()
}

fn custom() -> Application {
    with_views(configure_with(RichTextServiceProvider::new().editor(Custom)))
        .with_env("RICH_TEXT_EDITOR", "custom")
        .create()
}

fn form(value: &str, theme: Option<&str>) -> String {
    view("test::form", data! { value, theme })
        .render()
        .unwrap()
        .into_string()
}

#[laravel::test(app = lexxy)]
async fn renders_lexxy() -> laravel::Result<()> {
    let value = Content::new("<p title=\"a\">b</p>").to_editor_html().await?;
    let html = form(&value, None);

    println!("{html}");
    for part in [
        "<lexxy-editor ",
        r#"id="post_body""#,
        r#"name="body""#,
        r#"class="lexxy-content big""#,
        r#"placeholder="Hi""#,
        "value=\"&lt;p title=&quot;a&quot;&gt;b&lt;",
        r#"<lexxy-prompt trigger="@"></lexxy-prompt></lexxy-editor>"#,
        "/vendor/rich-text/lexxy.css",
    ] {
        assert!(html.contains(part), "{part}\n{html}");
    }
    assert!(!html.contains("daisyui"));

    Ok(())
}

#[laravel::test(app = trix)]
async fn renders_trix() {
    let html = form("<b>x</b>", Some("daisyui"));

    for part in [
        r#"id="post_body_input""#,
        r#"input="post_body_input""#,
        r#"toolbar="post_body_toolbar""#,
        r#"name="body""#,
        "<trix-editor ",
        "/vendor/rich-text/trix.css",
        "/vendor/rich-text/trix-daisyui.css",
    ] {
        assert!(html.contains(part), "{part}\n{html}");
    }
}

#[laravel::test(app = custom)]
async fn renders_other_editors() {
    let html = form("<b>x</b>", None);

    assert!(html.contains(r#"<custom-editor id="post_body">"#), "{html}");
    assert!(!html.contains("stylesheet"));
}

#[laravel::test(app = lexxy)]
async fn values_cant_leave_their_attribute() {
    let html = form(r#""><script>alert(1)</script>"#, None);

    assert!(!html.contains("<script"), "{html}");
}

#[laravel::test(app = lexxy)]
async fn serves_the_styles(app: Application) {
    for file in ["lexxy", "lexxy-daisyui", "trix", "trix-daisyui"] {
        app.get(format!("/vendor/rich-text/{file}.css")).await.assert_ok();
    }
}
