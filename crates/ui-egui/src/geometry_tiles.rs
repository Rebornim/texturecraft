//! Mock on the old UI: the UV tile half of a layer's geometry mask, kept in memory only

use std::collections::BTreeMap;
use std::sync::Mutex;

use egui::Ui;

use crate::TextureCraftApp;
use crate::i18n::tr;

/// What a layer's geometry mask chooses by
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum LimitBy {
    UvTiles,
    MeshParts,
}

#[derive(Clone, Copy)]
struct Limit {
    by: LimitBy,
    /// Bit `n` hides the set's `n`th tile
    hidden: u32,
}

static LIMITS: Mutex<BTreeMap<u64, Limit>> = Mutex::new(BTreeMap::new());

fn limit(layer: u64) -> Limit {
    let limits = LIMITS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    limits.get(&layer).copied().unwrap_or(Limit { by: LimitBy::UvTiles, hidden: 0 })
}

fn set_limit(layer: u64, limit: Limit) {
    LIMITS.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(layer, limit);
}

/// The UV tiles of texture set `ts`, when it has several to choose from
pub(crate) fn tiles(app: &TextureCraftApp, ts: usize) -> Option<Vec<u32>> {
    app.session.doc.project.texture_sets.get(ts).map(|set| set.uv_tiles.clone()).filter(|tiles| tiles.len() >= 2)
}

/// Whether the selected layer is limited by UV tiles rather than mesh parts
pub(crate) fn by_tiles(app: &TextureCraftApp) -> bool {
    app.session.selected_layer().is_some_and(|id| {
        let ts = app.session.doc.project.locate(id).map_or(app.session.ts(), |(ts, _, _)| ts);
        tiles(app, ts).is_some() && limit(id.0).by == LimitBy::UvTiles
    })
}

pub(crate) fn limit_by(layer: u64) -> LimitBy {
    limit(layer).by
}

pub(crate) fn set_limit_by(layer: u64, by: LimitBy) {
    set_limit(layer, Limit { by, hidden: 0 });
}

pub(crate) fn shown(layer: u64, index: usize) -> bool {
    limit(layer).hidden & (1 << index) == 0
}

pub(crate) fn limited(layer: u64) -> bool {
    limit(layer).hidden != 0
}

pub(crate) fn toggle(layer: u64, index: usize) {
    let current = limit(layer);
    set_limit(layer, Limit { by: LimitBy::UvTiles, hidden: current.hidden ^ (1 << index) });
}

pub(crate) fn show_all(layer: u64) {
    set_limit(layer, Limit { hidden: 0, ..limit(layer) });
}

/// What the mask chooses by and, while that is UV tiles, one check per tile; false while the mesh part rows follow
pub(crate) fn rows(app: &mut TextureCraftApp, ui: &mut Ui) -> bool {
    let Some(layer) = app.session.selected_layer() else { return false };
    let ts = app.session.doc.project.locate(layer).map_or(app.session.ts(), |(ts, _, _)| ts);
    let Some(tiles) = tiles(app, ts) else { return false };
    let layer = layer.0;
    let current = limit(layer).by;

    // Laid out as the Clone tool's Copy from
    ui.horizontal(|ui| {
        ui.label(tr("Limit by"));
        for (by, label) in [(LimitBy::UvTiles, tr("UV tiles")), (LimitBy::MeshParts, tr("Mesh parts"))] {
            if crate::widgets::chip(ui, label, current == by).clicked() && current != by {
                set_limit(layer, Limit { by, hidden: 0 });
            }
        }
    });
    if current == LimitBy::MeshParts {
        return false;
    }

    let dim = crate::theme::Tokens::get(ui.ctx()).text_dim;
    ui.label(egui::RichText::new(tr("Tick the UV tiles the selected layer shows on.")).color(dim));
    for (index, tile) in tiles.iter().enumerate() {
        let mut on = shown(layer, index);
        if ui.checkbox(&mut on, tile.to_string()).changed() {
            toggle(layer, index);
        }
    }
    if ui.add_enabled(limited(layer), egui::Button::new(tr("Show on all UV tiles"))).clicked() {
        show_all(layer);
    }
    true
}
