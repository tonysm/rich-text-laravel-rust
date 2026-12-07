use laravel::model::model;
use laravel::time::Timestamp;

use crate::content::Content;
use crate::encryption::EncryptedContent;

/// A document in the `rich_texts` table, which belongs to a field of a model.
///
/// Models declare it with [`#[has_rich_text]`](crate::has_rich_text).
#[model(table = "rich_texts")]
pub struct RichText {
    /// The key.
    pub id: i64,
    /// The morph name of the model that the document belongs to.
    pub record_type: String,
    /// The key of the model that the document belongs to.
    pub record_id: i64,
    /// The name of the model's field.
    pub field: String,
    /// The document.
    #[serde(skip)]
    pub body: Content,
    /// When the document was created.
    pub created_at: Timestamp,
    /// When the document was last saved.
    pub updated_at: Timestamp,
}

/// A [`RichText`] that's encrypted in the table.
#[model(table = "rich_texts")]
pub struct EncryptedRichText {
    /// The key.
    pub id: i64,
    /// The morph name of the model that the document belongs to.
    pub record_type: String,
    /// The key of the model that the document belongs to.
    pub record_id: i64,
    /// The name of the model's field.
    pub field: String,
    /// The encrypted document.
    #[serde(skip)]
    pub body: EncryptedContent,
    /// When the document was created.
    pub created_at: Timestamp,
    /// When the document was last saved.
    pub updated_at: Timestamp,
}
