//! Older writers keep an untouched path's paint settings but can redraw it as a brush.

use serde_json::{Map, Value, json};
use texturecraft_compose::{PaintTarget, PixelStore};
use texturecraft_core::{Channel, EffectKind, LayerId, Project};

use crate::{EngineError, Result, Session};

const ERASE_RASTER: &str = "eraseRaster";

/// One checkpoint per sublayer, inside the first eraser's opaque paint settings.
fn erase_rasters(project: &mut Project, pixels: &PixelStore, mut visit: impl FnMut(LayerId, LayerId, &mut Map<String, Value>, Value)) {
    for layer in project.layers.values_mut() {
        let masks = layer.mask.iter_mut().flat_map(|mask| &mut mask.effects).map(|effect| (PaintTarget::Mask(effect.id), effect));
        let content = layer.content_effects.iter_mut().map(|effect| (PaintTarget::Layer(effect.id), effect));
        for (target, effect) in masks.chain(content) {
            let EffectKind::Path(paths) = &mut effect.kind else { continue };
            let Some(paint) = paths.iter_mut().find(|path| path.erases()).and_then(|path| path.paint.as_object_mut()) else { continue };
            let raster = crate::stroke_replay::raster_fingerprints(target, pixels).collect::<Vec<_>>();
            visit(layer.id, effect.id, paint, json!(raster));
        }
    }
}

/// Only the archive copy carries the checkpoint. Live paths compare by their paint settings.
pub(crate) fn stamp_erase_rasters(project: &mut Project, pixels: &PixelStore) {
    erase_rasters(project, pixels, |_, _, paint, raster| {
        paint.insert(ERASE_RASTER.into(), raster);
    });
}

impl Session {
    /// Run while opening a fresh session, after restoring brush images. Never return an
    /// inconsistent project for export if a stale sublayer cannot be reconstructed.
    pub(crate) fn restore_erase_rasters(&mut self) -> Result<()> {
        let mut stale = Vec::new();
        erase_rasters(&mut self.doc.project, &self.doc.pixels, |owner, effect, paint, raster| {
            if paint.remove(ERASE_RASTER) != Some(raster) {
                stale.push((owner, effect));
            }
        });
        if stale.is_empty() {
            return Ok(());
        }

        let selection = (self.active_set, self.selected.clone());
        let revisions = (self.modified, self.revision, self.save_revision);
        for (owner, effect) in stale {
            let Some((set, _, _)) = self.doc.project.locate(owner) else {
                return Err(EngineError::Other(format!("Cannot restore erase paths outside a texture set on layer {}", owner.0)));
            };
            self.active_set = set;
            self.select_one(set, owner);

            // Layer and set channels can be switched off after the last path edit.
            // Repaint the stored raster channels, then put the user's switches back.
            let project = &mut self.doc.project;
            let layer_channels = project.layer(owner)?.channels.clone();
            let set_channels = project.texture_set(set)?.channels.clone();
            let stored = Channel::ALL.into_iter().filter(|&channel| self.doc.pixels.layer(effect, channel).is_some()).collect::<Vec<_>>();
            if !stored.is_empty() {
                project.layer_mut(owner)?.channels.retain(|channel, _| stored.contains(channel));
                for channel in stored {
                    project.layer_mut(owner)?.channels.entry(channel).or_default();
                    project.texture_set_mut(set)?.add_channel(channel);
                }
            }
            self.render_paths(effect).map_err(|error| EngineError::Other(format!("Cannot restore erase paths on sublayer {}: {error}", effect.0)))?;
            self.doc.project.layer_mut(owner)?.channels = layer_channels;
            self.doc.project.texture_set_mut(set)?.channels = set_channels;
            self.path_cache = None;
            self.log.warn("Project", format!("Rebuilt path sublayer {} from its saved paths to restore erasing.", effect.0));
        }
        self.display_stroke_end = None;
        (self.active_set, self.selected) = selection;
        (self.modified, self.revision, self.save_revision) = revisions;
        self.sync_caches()
    }
}
