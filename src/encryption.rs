use std::fmt;

use laravel::model::FillValue;
use laravel::prelude::Newtype;

use crate::content::Content;
use crate::registry::Registry;

/// Encrypts documents. Register one with
/// [`RichTextServiceProvider::encrypt_using`](crate::RichTextServiceProvider::encrypt_using).
pub trait Cipher: Send + Sync + 'static {
    /// Encrypts a document's canonical HTML.
    ///
    /// # Errors
    ///
    /// Returns an error when encrypting fails.
    fn encrypt(&self, html: &str) -> laravel::Result<String>;

    /// Decrypts what [`encrypt`](Self::encrypt) returned.
    ///
    /// # Errors
    ///
    /// Returns an error when the payload can't be decrypted.
    fn decrypt(&self, payload: &str) -> laravel::Result<String>;
}

/// Encrypts with the application's key, as the PHP package does.
pub(crate) struct AppKey;

impl Cipher for AppKey {
    fn encrypt(&self, html: &str) -> laravel::Result<String> {
        laravel::crypt::encrypt_string(html)
    }

    fn decrypt(&self, payload: &str) -> laravel::Result<String> {
        laravel::crypt::decrypt_string(payload)
    }
}

/// A [`Content`] that's encrypted in the database.
///
/// It's a type for model columns, which accept the HTML that an editor submits.
///
/// ```no_run
/// use laravel::model::model;
/// use rich_text::EncryptedContent;
///
/// #[model]
/// pub struct Note {
///     pub id: i64,
///     #[serde(skip)]
///     pub body: EncryptedContent,
/// }
///
/// async fn show(note: Note) -> laravel::Result<laravel::view::Html> {
///     note.body.decrypt()?.render().await
/// }
/// ```
#[derive(Clone, Default, PartialEq, Eq, Newtype)]
pub struct EncryptedContent(String);

impl EncryptedContent {
    /// Encrypts a document.
    ///
    /// # Errors
    ///
    /// Returns an error when encrypting fails, such as without an `APP_KEY`.
    ///
    /// # Panics
    ///
    /// Panics outside of an application.
    pub fn encrypt(content: &Content) -> laravel::Result<Self> {
        let config = laravel::config();
        let payload = config.section::<Registry>().cipher.encrypt(content.as_str())?;

        Ok(Self(payload))
    }

    /// Decrypts the document.
    ///
    /// # Errors
    ///
    /// Returns an error when the document can't be decrypted, such as when it was encrypted with
    /// another key.
    ///
    /// # Panics
    ///
    /// Panics outside of an application.
    pub fn decrypt(&self) -> laravel::Result<Content> {
        if self.0.is_empty() {
            return Ok(Content::default());
        }

        let config = laravel::config();
        let html = config.section::<Registry>().cipher.decrypt(&self.0)?;

        Ok(Content::from_canonical(html))
    }
}

impl fmt::Debug for EncryptedContent {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("EncryptedContent(..)")
    }
}

macro_rules! values {
    ($($value:ty => $content:expr),*) => { $(
        impl FillValue<EncryptedContent> for $value {
            fn fill(self) -> impl Future<Output = laravel::Result<EncryptedContent>> + Send + 'static {
                let to_content: fn(&$value) -> Content = $content;
                let encrypted = EncryptedContent::encrypt(&to_content(&self));

                async move { encrypted }
            }
        }
    )* };
}

values!(
    &str => |html| Content::new(html),
    String => |html| Content::new(html),
    &String => |html| Content::new(html),
    Content => |content| content.clone(),
    &Content => |content| (*content).clone()
);
