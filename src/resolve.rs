//! Finding what's attached to a document.

use std::sync::Arc;

use globalid::{GlobalId, SignedGlobalId};

use crate::attachable::{Attachable, ContentAttachment, MissingAttachable, RemoteFile, RemoteImage, SGID_PURPOSE};
use crate::attachment::{Attachment, AttachmentAttributes};
use crate::config::RichTextConfig;
use crate::registry::Registry;

/// Returns the Global ID of an attachment, if it's signed by this application.
pub(crate) fn global_id(attributes: &AttachmentAttributes) -> Option<GlobalId> {
    let sgid = SignedGlobalId::parse_for(attributes.get("sgid")?, SGID_PURPOSE).ok()?;

    Some(sgid.global_id().clone()).filter(|gid| gid.app().eq_ignore_ascii_case(&GlobalId::app_name()))
}

/// Finds what's attached, in order. Each registered type is loaded at once.
pub(crate) async fn resolve(attributes: Vec<AttachmentAttributes>) -> laravel::Result<Vec<Attachment>> {
    let config = laravel::config();
    let registry = config.section::<Registry>().clone();
    let mut found: Vec<Option<Arc<dyn Attachable>>> = vec![None; attributes.len()];

    for custom in &registry.custom {
        let pending: Vec<usize> = (0..found.len()).filter(|&index| found[index].is_none()).collect();
        let candidates = pending.iter().map(|&index| attributes[index].clone()).collect();

        for (index, attachable) in pending.into_iter().zip((custom.build)(candidates).await?) {
            found[index] = attachable;
        }
    }

    let gids: Vec<Option<GlobalId>> = attributes
        .iter()
        .zip(&found)
        .map(|(attributes, found)| found.is_none().then(|| global_id(attributes))?)
        .collect();

    for gid in gids.iter().flatten().filter(|gid| registry.model(gid).is_none()) {
        tracing::warn!(
            "The model `{}` is attached to a document, but it isn't registered as an attachable",
            gid.model_name()
        );
    }

    for model in &registry.models {
        let (indexes, wanted): (Vec<usize>, Vec<GlobalId>) = gids
            .iter()
            .enumerate()
            .filter_map(|(index, gid)| Some((index, gid.clone()?)))
            .filter(|(index, gid)| found[*index].is_none() && (model.accepts)(gid.model_name()))
            .unzip();

        if wanted.is_empty() {
            continue;
        }

        for (index, attachable) in indexes.into_iter().zip((model.locate)(wanted).await?) {
            found[index] = Some(attachable.unwrap_or_else(|| Arc::new(MissingAttachable)));
        }
    }

    let config = config.section::<RichTextConfig>();

    Ok(attributes
        .into_iter()
        .zip(found)
        .map(|(attributes, found)| Attachment {
            attachable: found.unwrap_or_else(|| built_in(&attributes, config)),
            attributes,
        })
        .collect())
}

fn built_in(attributes: &AttachmentAttributes, config: &RichTextConfig) -> Arc<dyn Attachable> {
    if let Some(content) = ContentAttachment::from_attributes(attributes) {
        Arc::new(content)
    } else if let Some(image) = RemoteImage::from_attributes(attributes) {
        Arc::new(image)
    } else if let Some(file) = RemoteFile::from_attributes(attributes, &config.file_content_types) {
        Arc::new(file)
    } else {
        Arc::new(MissingAttachable)
    }
}
