//! The examples in `docs/testing.md`.

mod common;

use common::configure_with;
use laravel::model::{HasOne, create, model};
use laravel::testing::prelude::*;
use laravel::view::Html;
use rich_text::{Attachable, AttachableModel as _, RenderOptions, RichText, RichTextServiceProvider, has_rich_text};

#[has_rich_text]
#[model]
pub struct Post {
    pub id: i64,
    pub title: String,
    #[rich_text]
    pub body: HasOne<Option<RichText>>,
}

#[model]
pub struct User {
    pub id: i64,
    pub name: String,
}

impl Attachable for User {
    fn render(&self, _: &RenderOptions) -> laravel::Result<Html> {
        Ok(Html::raw(format!("<b>{}</b>", self.name)))
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct NewPost {
    #[validate(required)]
    pub title: String,
    #[validate(required)]
    pub body: String,
}

async fn store(Valid(input): Valid<NewPost>) -> laravel::Result<Redirect> {
    let post = create!(Post {
        title: input.title,
        body: RichText { body: input.body }
    })
    .await?;

    Ok(Redirect::to(format!("/posts/{}", post.id)))
}

async fn show(mut post: Post) -> laravel::Result<Html> {
    post.load(Post::body).await?;

    post.body.as_ref().unwrap().body.render().await
}

fn create() -> Application {
    configure_with(RichTextServiceProvider::new().attachable::<User>())
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.post("/posts", store);
                route.get("/posts/{post}", show);
            });
        })
        .create()
}

#[laravel::test(app = create)]
async fn posts_have_rich_text(app: Application) -> laravel::Result<()> {
    app.post("/posts")
        .form([("title", "Hello"), ("body", "<p>Hello <strong>world</strong></p>")])
        .await
        .assert_redirect();

    let post = Post::query().with(Post::body).first_or_fail().await?;
    let body = &post.body.as_ref().unwrap().body;

    assert_eq!(body.to_plain_text().await?, "Hello world");

    app.get(format!("/posts/{}", post.id))
        .await
        .assert_see_html("<strong>world</strong>");

    Ok(())
}

#[laravel::test(app = create)]
async fn posts_are_sanitized(app: Application) -> laravel::Result<()> {
    let body = "<p>Hi</p><script>alert(1)</script>";
    let post = create!(Post {
        title: "Hello",
        body: RichText { body }
    })
    .await?;

    app.get(format!("/posts/{}", post.id))
        .await
        .assert_see_html("<p>Hi</p>")
        .assert_dont_see_html("alert(1)");

    Ok(())
}

#[laravel::test(app = create)]
async fn posts_mention_users(app: Application) -> laravel::Result<()> {
    let user = create!(User { name: "Ana" }).await?;
    let body = format!(
        r#"<p>Hi <rich-text-attachment sgid="{}"></rich-text-attachment></p>"#,
        user.to_rich_text_sgid()
    );
    let post = create!(Post {
        title: "Hello",
        body: RichText { body }
    })
    .await?;

    let mentioned = post.body.as_ref().unwrap().body.attachables_of::<User>().await?;
    assert_eq!(mentioned[0].id, user.id);

    app.get(format!("/posts/{}", post.id))
        .await
        .assert_see_html("<b>Ana</b>");

    Ok(())
}
