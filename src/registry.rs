use std::sync::Arc;

use crate::editor::{Editor, Lexxy, Trix};
use crate::error::Error;

/// What was registered on the service provider.
///
/// It's kept as a configuration section, so each application has its own and saving a document can
/// read it without waiting.
#[derive(Clone)]
pub(crate) struct Registry {
    pub(crate) editors: Vec<Arc<dyn Editor>>,
}

impl Registry {
    /// Returns the editor with a name. One registered later replaces an earlier one.
    pub(crate) fn editor(&self, name: &str) -> Result<&Arc<dyn Editor>, Error> {
        self.editors
            .iter()
            .rfind(|editor| editor.name() == name)
            .ok_or_else(|| Error::UnknownEditor {
                name: name.to_owned(),
                registered: self
                    .editors
                    .iter()
                    .map(|editor| editor.name())
                    .collect::<Vec<_>>()
                    .join(", "),
            })
    }
}

impl Default for Registry {
    fn default() -> Self {
        Self {
            editors: vec![Arc::new(Lexxy), Arc::new(Trix)],
        }
    }
}
