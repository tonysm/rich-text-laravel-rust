mod common;

use std::sync::atomic::{AtomicUsize, Ordering};

use common::{configure, without_providers};
use globalid::{GlobalId, GlobalIdServiceProvider, GlobalIdentification, Locator, Locators};
use laravel::Application;
use laravel::model::{create, model};
use laravel::str::Uuid;
use laravel::view::Html;
use rich_text::attachable::{ContentAttachment, MissingAttachable, RemoteFile, RemoteImage};
use rich_text::{
    Attachable, AttachableModel, AttachmentAttributes, Content, FromAttachment, RenderOptions, RichTextServiceProvider,
};

#[model]
pub struct User {
    pub id: i64,
    pub name: String,
}

thread_local! {
    static LOADED: AtomicUsize = const { AtomicUsize::new(0) };
}

impl Attachable for User {
    fn render(&self, _: &RenderOptions) -> laravel::Result<Html> {
        Ok(Html::raw(format!("<b>{}</b>", self.name)))
    }

    fn filename(&self) -> Option<String> {
        Some(self.name.clone())
    }

    async fn load(users: &mut [Self]) -> laravel::Result<()> {
        LOADED.with(|loaded| loaded.fetch_add(1, Ordering::Relaxed));
        for user in users {
            user.name += "!";
        }

        Ok(())
    }
}

#[model]
pub struct Team {
    pub id: Uuid,
    pub name: String,
}

impl Attachable for Team {
    fn render(&self, _: &RenderOptions) -> laravel::Result<Html> {
        Ok(Html::raw(&self.name))
    }
}

#[derive(Clone)]
struct Embed(String);

impl Attachable for Embed {
    fn render(&self, _: &RenderOptions) -> laravel::Result<Html> {
        Ok(Html::raw("embed"))
    }
}

impl FromAttachment for Embed {
    fn from_attachment(attributes: &AttachmentAttributes) -> Option<Self> {
        attributes
            .get("content-type")
            .filter(|kind| *kind == "text/embed+html")
            .and_then(|_| attributes.get("href"))
            .map(|href| Self(href.to_owned()))
    }
}

fn create() -> Application {
    configure()
        .with_providers(|providers| {
            providers.add(
                RichTextServiceProvider::new()
                    .attachable::<User>()
                    .attachable::<Team>()
                    .custom_attachable::<Embed>(),
            );
        })
        .create()
}

fn attach(sgid: &str) -> String {
    format!(
        r#"<rich-text-attachment sgid="{sgid}" content-type="text/html" content="<i>old</i>"></rich-text-attachment>"#
    )
}

#[laravel::test(app = create)]
async fn finds_attached_models_at_once_and_in_order() -> laravel::Result<()> {
    let ana = create!(User { name: "Ana" }).await?;
    let bob = create!(User { name: "Bob" }).await?;
    let team = create!(Team { name: "Core" }).await?;
    let (a, b, t) = (
        ana.to_rich_text_sgid(),
        bob.to_rich_text_sgid(),
        team.to_rich_text_sgid(),
    );
    let content = Content::from_canonical(format!(
        "<p>{}{}{}{}</p>",
        attach(&b),
        attach(&t),
        attach(&a),
        attach(&b)
    ));

    LOADED.with(|loaded| loaded.store(0, Ordering::Relaxed));
    let users = content.attachables_of::<User>().await?;

    assert_eq!(
        users.iter().map(|user| &*user.name).collect::<Vec<_>>(),
        ["Bob!", "Ana!", "Bob!"]
    );
    assert_eq!(LOADED.with(|loaded| loaded.load(Ordering::Relaxed)), 1);
    assert_eq!(content.attachables_of::<Team>().await?[0].name, "Core");

    Ok(())
}

#[laravel::test(app = create)]
async fn deleted_models_are_missing_even_with_content() -> laravel::Result<()> {
    let user = create!(User { name: "Ana" }).await?;
    let content = Content::from_canonical(attach(&user.to_rich_text_sgid()));
    user.delete().await?;

    assert!(
        content.attachments().await?[0]
            .downcast_ref::<MissingAttachable>()
            .is_some()
    );

    Ok(())
}

#[laravel::test(app = create)]
async fn sgids_that_dont_verify_fall_back_to_the_content() -> laravel::Result<()> {
    let user = create!(User { name: "Ana" }).await?;
    let other_purpose = user.to_signed_global_id().never_expires().to_string();
    let other_app = user.to_global_id().with_app("elsewhere").unwrap();
    let other_app = globalid::SignedGlobalId::new(other_app)
        .for_purpose("rich-text-laravel")
        .to_string();
    let tampered = user.to_rich_text_sgid() + "0";

    for sgid in ["garbage", &other_purpose, &other_app, &tampered] {
        let attachments = Content::from_canonical(attach(sgid)).attachments().await?;

        assert_eq!(
            attachments[0].downcast_ref::<ContentAttachment>().unwrap().html,
            "<i>old</i>"
        );
    }

    Ok(())
}

#[laravel::test(app = common::create)]
async fn models_that_arent_registered_keep_their_content() -> laravel::Result<()> {
    let user = create!(User { name: "Ana" }).await?;
    let content = Content::new(&attach(&user.to_rich_text_sgid()));

    assert!(
        content.attachments().await?[0]
            .downcast_ref::<ContentAttachment>()
            .is_some()
    );

    Ok(())
}

#[laravel::test(app = create)]
async fn saving_drops_the_content_of_models() -> laravel::Result<()> {
    let user = create!(User { name: "Ana" }).await?;

    let sgid = user.to_rich_text_sgid();
    assert_eq!(
        Content::new(&attach(&sgid)).as_str(),
        format!(r#"<rich-text-attachment sgid="{sgid}" content-type="text/html"></rich-text-attachment>"#)
    );

    let forged = sgid + "0";
    assert!(Content::new(&attach(&forged)).as_str().contains("old"));

    Ok(())
}

#[laravel::test(app = create)]
async fn models_become_attributes() -> laravel::Result<()> {
    let user = create!(User { name: "Ana" }).await?;
    let attributes = user.to_attachment_attributes();

    assert_eq!(attributes.get("sgid"), Some(&*user.to_rich_text_sgid()));
    assert_eq!(attributes.get("content-type"), Some("application/octet-stream"));
    assert_eq!(attributes.get("filename"), Some("Ana"));
    assert_eq!(attributes.get("previewable"), None);

    Ok(())
}

#[laravel::test(app = create)]
async fn custom_attachables_come_first() -> laravel::Result<()> {
    let content = Content::from_canonical(
        r#"<rich-text-attachment content-type="text/embed+html" href="/x" content="x"></rich-text-attachment>"#,
    );

    assert_eq!(content.attachables_of::<Embed>().await?[0].0, "/x");

    Ok(())
}

#[laravel::test(app = create)]
async fn finds_remote_images_and_files() -> laravel::Result<()> {
    let content = Content::from_canonical(concat!(
        r#"<rich-text-attachment content-type="image/png" url="/a.png" width="20" caption="<A> cat"></rich-text-attachment>"#,
        r#"<rich-text-attachment content-type="application/pdf" url="/a.pdf" filename="a.pdf" filesize="2048"></rich-text-attachment>"#,
        r#"<rich-text-attachment content-type="application/x-unknown" url="/a.exe"></rich-text-attachment>"#,
    ));
    let attachments = content.attachments().await?;
    let html = |index: usize| attachments[index].attachable().render(&RenderOptions::default());

    let image = attachments[0].downcast_ref::<RemoteImage>().unwrap();
    assert_eq!((&*image.url, image.width.as_deref()), ("/a.png", Some("20")));
    assert_eq!(attachments[0].caption(), Some("<A> cat"));
    assert!(html(0)?.as_str().contains(r#"width="20""#));
    assert!(html(0)?.as_str().contains("&lt;A&gt; cat"));

    let file = attachments[1].downcast_ref::<RemoteFile>().unwrap();
    assert_eq!(file.filename.as_deref(), Some("a.pdf"));
    assert!(html(1)?.as_str().contains("2.00 KB"));
    assert!(html(1)?.as_str().contains("attachment--pdf"));

    assert!(attachments[2].downcast_ref::<MissingAttachable>().is_some());
    assert!(html(2)?.as_str().contains("&#8864;"));

    Ok(())
}

#[laravel::test(app = create)]
async fn finds_galleries() -> laravel::Result<()> {
    let image = |name: &str| {
        format!(
            r#"<rich-text-attachment presentation="gallery" content-type="image/png" url="{name}"></rich-text-attachment>"#
        )
    };
    let (a, b, c, d) = (image("a"), image("b"), image("c"), image("d"));
    let content = Content::new(&format!(
        "<div>{a}<div class='x'>{b} {c}</div><div>{d}{a}{b}</div></div>"
    ));

    let urls: Vec<Vec<String>> = content
        .galleries()
        .await?
        .iter()
        .map(|gallery| {
            let images = gallery.attachments().iter();
            images
                .map(|image| image.downcast_ref::<RemoteImage>().unwrap().url.clone())
                .collect()
        })
        .collect();

    assert_eq!(urls, [vec!["b", "c"], vec!["d", "a", "b"]]);

    Ok(())
}

#[test]
fn handlers_can_await_attachments() {
    fn assert_send<T: Send>(_: T) {}

    let content = Content::default();
    assert_send(content.attachments());
    assert_send(content.attachables_of::<User>());
    assert_send(content.galleries());
}

struct Elsewhere;

impl Locator<User> for Elsewhere {
    async fn locate(&self, _: &GlobalId) -> laravel::Result<Option<User>> {
        Ok(Some(create!(User { name: "Elsewhere" }).await?))
    }
}

fn with_global_id() -> Application {
    without_providers()
        .with_providers(|providers| {
            providers.add(GlobalIdServiceProvider);
            providers.add(RichTextServiceProvider::new().attachable::<User>());
            providers.add(GlobalIdServiceProvider);
        })
        .with_services(|app| {
            app.instance(Locators::new().add::<User>("elsewhere", Elsewhere));
        })
        .create()
}

#[laravel::test(app = with_global_id)]
async fn applications_may_also_register_global_id() -> laravel::Result<()> {
    let user = create!(User { name: "Ana" }).await?;
    let content = Content::from_canonical(attach(&user.to_rich_text_sgid()));

    assert_eq!(content.attachables_of::<User>().await?[0].name, "Ana!");

    let elsewhere = user.to_global_id().with_app("elsewhere").unwrap();
    assert_eq!(elsewhere.locate::<User>().await?.unwrap().name, "Elsewhere");

    Ok(())
}

#[tokio::test]
async fn the_global_id_app_name_is_validated() {
    let app = configure().with_env("GLOBALID_APP_NAME", "!!!").create();

    assert!(app.boot().await.is_err());
}
