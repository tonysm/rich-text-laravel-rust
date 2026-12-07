/// What can go wrong with rich text.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The configured attachment tag isn't the name of a custom element.
    #[error(
        "Invalid attachment tag \"{0}\". It must start with a lowercase letter, contain a hyphen, and otherwise only \
         have lowercase letters, digits and hyphens."
    )]
    InvalidAttachmentTag(String),
}
