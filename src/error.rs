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

    /// The configured editor isn't registered.
    #[error("The rich text editor \"{name}\" isn't registered. The registered editors are: {registered}.")]
    UnknownEditor {
        /// The configured name.
        name: String,
        /// The names of the registered editors.
        registered: String,
    },
}
