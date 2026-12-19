//! A user smart mask (`.tcmask`) read from its file, ready to go on a layer

use std::collections::BTreeMap;
use std::sync::Arc;

use texturecraft_core::{LayerId, Mask, Source};
use texturecraft_formats::ProjectFile;

use crate::session::Document;
use crate::smart_masks::{copy_mask, replace_mask, sources_mut};
use crate::{EngineError, Result, Session};

pub(crate) struct SmartMaskFile {
    pub(crate) label: String,
    mask: Mask,
    /// The file's own project, which holds the mask's painted pixels
    document: Document,
    resources: BTreeMap<String, Arc<Vec<u8>>>,
}

impl SmartMaskFile {
    /// The mask in a loaded `.tcmask` file
    pub(crate) fn read(file: ProjectFile) -> Result<SmartMaskFile> {
        let set = file.project.texture_sets.first();
        let label = set.map(|set| set.name.clone()).unwrap_or_default();
        let mask = set
            .and_then(|set| set.stack.last())
            .and_then(|root| file.project.layers.get(root))
            .and_then(|layer| layer.mask.clone())
            .ok_or_else(|| EngineError::Other("the smart mask file has no mask".into()))?;

        let resources = file.resources.into_iter().map(|(name, bytes)| (name, Arc::new(bytes))).collect();
        let document = Document {
            bake_meshes: Default::default(),
            bake_paint: BTreeMap::new(),
            project: file.project,
            pixels: file.pixels,
            stroke_replays: Default::default(),
            baked: BTreeMap::new(),
            resources: BTreeMap::new(),
            painted_regions: Default::default(),
        };

        Ok(SmartMaskFile { label, mask, document, resources })
    }

    /// Replaces the mask of `layer`, inside the caller's edit. [`Session::sync_images`] follows it
    pub(crate) fn put_on(&self, s: &mut Session, layer: LayerId) -> Result<()> {
        let (ts, _, _) = s.doc.project.locate(layer).ok_or_else(|| EngineError::Other("layer not in a stack".into()))?;
        let size = s.doc.project.texture_set(ts)?.size();
        let renames = self.add_resources(s);

        let mut mask = copy_mask(&self.document, &self.mask, &mut s.doc, size)?;
        for source in mask.effects.iter_mut().flat_map(|effect| sources_mut(&mut effect.kind)) {
            if let Source::Image { name, .. } = source
                && let Some(renamed) = renames.get(name.as_str())
            {
                *name = renamed.clone();
            }
        }

        replace_mask(s, layer, mask)
    }

    /// Adds the images the mask reads. One whose name the project already uses for other bytes comes in under a new name: returns old name → new name
    fn add_resources(&self, s: &mut Session) -> BTreeMap<String, String> {
        let mut renames = BTreeMap::new();
        for (name, bytes) in &self.resources {
            let mut taken = name.clone();
            let mut number = 2;
            while s.doc.resources.get(&taken).is_some_and(|have| have != bytes) {
                let (stem, ext) = name.rsplit_once('.').map_or((name.as_str(), String::new()), |(stem, ext)| (stem, format!(".{ext}")));
                taken = format!("{stem}_{number}{ext}");
                number += 1;
            }

            s.doc.resources.entry(taken.clone()).or_insert_with(|| bytes.clone());
            if taken != *name {
                renames.insert(name.clone(), taken);
            }
        }

        renames
    }
}
