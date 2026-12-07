mod common;

mod uuid {
    use laravel::model::{HasOne, model};
    use laravel::str::Uuid;
    use laravel::time::Timestamp;
    use rich_text::{Content, has_rich_text};

    #[model(table = "uuid_rich_texts")]
    pub struct RichText {
        pub id: i64,
        pub record_type: String,
        pub record_id: Uuid,
        pub field: String,
        #[serde(skip)]
        pub body: Content,
        pub created_at: Timestamp,
        pub updated_at: Timestamp,
    }

    #[has_rich_text]
    #[model]
    pub struct Team {
        pub id: Uuid,
        pub name: String,
        #[rich_text]
        pub about: HasOne<Option<RichText>>,
    }
}

use common::configure_with;
use laravel::Application;
use laravel::db;
use laravel::model::{HasOne, create, model};
use laravel::time::Timestamp;
use rich_text::{Cipher, Content, EncryptedRichText, RichText, RichTextServiceProvider, has_rich_text};

#[has_rich_text]
#[model(morph = "App\\Models\\Post")]
pub struct Post {
    pub id: i64,
    pub title: String,
    #[rich_text]
    pub body: HasOne<Option<RichText>>,
    #[rich_text]
    pub notes: HasOne<Option<EncryptedRichText>>,
    pub updated_at: Timestamp,
}

#[has_rich_text]
#[model]
pub struct Comment {
    pub id: i64,
    pub title: String,
    #[rich_text]
    pub body: HasOne<Option<RichText>>,
}

struct Reverse;

impl Cipher for Reverse {
    fn encrypt(&self, html: &str) -> laravel::Result<String> {
        Ok(html.chars().rev().collect())
    }

    fn decrypt(&self, payload: &str) -> laravel::Result<String> {
        self.encrypt(payload)
    }
}

fn create() -> Application {
    common::create()
}

fn with_cipher() -> Application {
    configure_with(RichTextServiceProvider::new().encrypt_using(Reverse)).create()
}

fn body(text: &HasOne<Option<RichText>>) -> &str {
    text.as_ref().unwrap().body.as_str()
}

async fn stored() -> laravel::Result<String> {
    Ok(db::query!("SELECT body FROM rich_texts")
        .scalar::<String>()
        .await?
        .unwrap())
}

#[laravel::test(app = create)]
async fn models_are_created_with_rich_text() -> laravel::Result<()> {
    let figure = r#"<figure data-trix-attachment='{"contentType":"image/png","url":"/a.png"}'></figure>"#;
    let post = create!(Post {
        title: "x",
        body: RichText { body: figure }
    })
    .await?;
    let post = Post::query()
        .with((Post::body, Post::notes))
        .find_or_fail(post.id)
        .await?;

    assert!(body(&post.body).starts_with("<rich-text-attachment"), "{post:?}");
    assert!(post.notes.is_none());

    let text = post.body.as_ref().unwrap();
    assert_eq!(
        (&*text.record_type, &*text.field, text.record_id),
        ("App\\Models\\Post", "body", post.id)
    );

    Ok(())
}

#[laravel::test(app = create)]
async fn rich_text_is_saved_and_loaded() -> laravel::Result<()> {
    let mut post = create!(Post { title: "x" }).await?;

    for html in ["<p>a</p>", "<p>b</p>"] {
        post.update_body(html).await?;
        assert_eq!(body(&post.body), html);
    }
    assert_eq!(RichText::query().count().await?, 1);

    let post = Post::query().with(Post::body).find_or_fail(post.id).await?;
    assert_eq!(body(&post.body), "<p>b</p>");

    Ok(())
}

#[laravel::test(app = create)]
async fn saving_rich_text_touches_the_model() -> laravel::Result<()> {
    let mut post = create!(Post { title: "x" }).await?;
    db::query!("UPDATE posts SET updated_at = '2020-01-01 00:00:00'")
        .update()
        .await?;
    post.refresh().await?;
    let before = post.updated_at;

    post.update_body("<p>a</p>").await?;

    assert!(post.updated_at > before);
    assert!(Post::query().find_or_fail(post.id).await?.updated_at > before);

    Ok(())
}

#[laravel::test(app = create)]
async fn rich_text_belongs_to_one_field_of_one_model() -> laravel::Result<()> {
    let mut posts = [create!(Post { title: "x" }).await?, create!(Post { title: "y" }).await?];
    let mut comment = create!(Comment { title: "x" }).await?;

    posts[0].update_body("a").await?;
    posts[0].update_notes("b").await?;
    posts[1].update_body("c").await?;
    comment.update_body("d").await?;

    let posts = Post::query()
        .with((Post::body, Post::notes))
        .order_by(Post::id.asc())
        .get()
        .await?;
    let notes = posts[0].notes.as_ref().unwrap().body.decrypt()?;

    assert_eq!(
        [body(&posts[0].body), notes.as_str(), body(&posts[1].body)],
        ["a", "b", "c"]
    );
    assert!(posts[1].notes.is_none());
    comment.load(Comment::body).await?;
    assert_eq!(body(&comment.body), "d");

    Ok(())
}

#[laravel::test(app = create)]
async fn documents_arent_serialized() -> laravel::Result<()> {
    let post = create!(Post {
        title: "x",
        body: RichText { body: "<p>secret</p>" }
    })
    .await?;

    assert!(!serde_json::to_string(&post).unwrap().contains("secret"));

    Ok(())
}

#[laravel::test(app = create)]
async fn rich_text_is_encrypted() -> laravel::Result<()> {
    let mut post = create!(Post { title: "x" }).await?;
    post.update_notes("<p>secret</p>").await?;

    let stored = stored().await?;
    let notes = post.notes.as_ref().unwrap();

    assert!(!stored.contains("secret"));
    assert!(!format!("{notes:?}").contains(&stored));
    assert_eq!(laravel::crypt::decrypt_string(&stored)?, "<p>secret</p>");
    assert_eq!(notes.body.decrypt()?, Content::from_canonical("<p>secret</p>"));

    Ok(())
}

#[laravel::test(app = with_cipher)]
async fn applications_can_encrypt_their_way() -> laravel::Result<()> {
    let mut post = create!(Post { title: "x" }).await?;
    post.update_notes("abc").await?;

    assert_eq!(stored().await?, "cba");
    assert_eq!(post.notes.as_ref().unwrap().body.decrypt()?.as_str(), "abc");

    Ok(())
}

#[laravel::test(app = create)]
async fn tampered_rich_text_doesnt_decrypt() -> laravel::Result<()> {
    let mut post = create!(Post { title: "x" }).await?;
    post.update_notes("abc").await?;
    db::query!("UPDATE rich_texts SET body = 'abc'").update().await?;
    post.load(Post::notes).await?;

    assert!(post.notes.as_ref().unwrap().body.decrypt().is_err());

    Ok(())
}

#[laravel::test(app = create)]
async fn applications_can_bring_their_own_model() -> laravel::Result<()> {
    let mut team = create!(uuid::Team { name: "x" }).await?;
    team.update_about("a").await?;
    team.update_about("b").await?;

    assert_eq!(team.about.as_ref().unwrap().body.as_str(), "b");
    assert_eq!(uuid::RichText::query().count().await?, 1);

    Ok(())
}

#[test]
fn handlers_can_save_rich_text() {
    fn assert_send<T: Send>(_: T) {}

    #[allow(dead_code)]
    fn check(post: &mut Post) {
        assert_send(post.update_body(""));
    }
}
