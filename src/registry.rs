use std::collections::HashMap;
use std::pin::Pin;
use std::sync::Arc;

use globalid::{GlobalId, Locate};

use crate::attachable::{Attachable, FromAttachment};
use crate::attachment::AttachmentAttributes;
use crate::editor::{Editor, Lexxy, Trix};
use crate::encryption::{AppKey, Cipher};
use crate::error::Error;
use crate::sanitize::Customize;

/// What was registered on the service provider.
///
/// It's kept as a configuration section, so each application has its own and saving a document can
/// read it without waiting.
#[derive(Clone)]
pub(crate) struct Registry {
    pub(crate) editors: Vec<Arc<dyn Editor>>,
    pub(crate) models: Vec<Model>,
    pub(crate) custom: Vec<Custom>,
    pub(crate) sanitizer: Option<Customize>,
    pub(crate) cipher: Arc<dyn Cipher>,
}

impl Registry {
    /// Returns the model that a Global ID points to, if it's registered.
    pub(crate) fn model(&self, gid: &GlobalId) -> Option<&Model> {
        self.models.iter().find(|model| (model.accepts)(gid.model_name()))
    }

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
            models: Vec::new(),
            custom: Vec::new(),
            sanitizer: None,
            cipher: Arc::new(AppKey),
        }
    }
}

/// What was found for each thing that was looked for, in the same order.
type Found = Pin<Box<dyn Future<Output = laravel::Result<Vec<Option<Arc<dyn Attachable>>>>> + Send>>;

/// A model that can be attached.
#[derive(Clone, Copy)]
pub(crate) struct Model {
    pub(crate) accepts: fn(&str) -> bool,
    pub(crate) locate: fn(Vec<GlobalId>) -> Found,
}

impl Model {
    pub(crate) fn of<T: Attachable + Locate>() -> Self {
        Self {
            accepts: T::accepts,
            locate: |gids| Box::pin(locate::<T>(gids)),
        }
    }
}

async fn locate<T: Attachable + Locate>(gids: Vec<GlobalId>) -> laravel::Result<Vec<Option<Arc<dyn Attachable>>>> {
    let mut positions = HashMap::new();
    let mut unique = Vec::new();

    for gid in &gids {
        positions.entry(gid).or_insert_with(|| {
            unique.push(gid);
            unique.len() - 1
        });
    }

    let found = load(T::locate_many(&unique).await?).await?;

    Ok(gids.iter().map(|gid| found[positions[gid]].clone()).collect())
}

/// Something that can be attached and isn't a model.
#[derive(Clone, Copy)]
pub(crate) struct Custom {
    pub(crate) build: fn(Vec<AttachmentAttributes>) -> Found,
}

impl Custom {
    pub(crate) fn of<T: FromAttachment>() -> Self {
        Self {
            build: |attributes| Box::pin(load(attributes.iter().map(T::from_attachment).collect())),
        }
    }
}

/// Calls [`Attachable::load`] with every attachable that was found.
async fn load<T: Attachable>(found: Vec<Option<T>>) -> laravel::Result<Vec<Option<Arc<dyn Attachable>>>> {
    let present: Vec<bool> = found.iter().map(Option::is_some).collect();
    let mut attachables: Vec<T> = found.into_iter().flatten().collect();

    if !attachables.is_empty() {
        T::load(&mut attachables).await?;
    }

    let mut attachables = attachables.into_iter();

    Ok(present
        .into_iter()
        .map(|present| {
            let attachable = present.then(|| attachables.next())??;

            Some(Arc::new(attachable) as Arc<dyn Attachable>)
        })
        .collect())
}
