//! Mock: the UV tile half of a layer's geometry mask, kept in memory only

use std::collections::BTreeMap;
use std::sync::Mutex;

use craft::ui::buttons::Button;
use craft::ui::choice::{Checkbox, Segmented};
use craft::ui::contract::{Bind, Entry, Props as _, Show as _, ShowContainer as _};
use craft::ui::form::Field;
use craft::ui::pickers::Select;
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

/// The Limit by row: what the geometry mask of `layer` chooses by
pub(crate) fn limit_by_row(app: &TextureCraftApp, ui: &mut Ui, layer: u64) -> LimitBy {
    let current = limit(layer).by;
    let entries = [Entry::new(LimitBy::UvTiles, tr("UV tiles")), Entry::new(LimitBy::MeshParts, tr("Mesh parts"))];
    let as_list = app.session.doc.project.name == "List variant";
    let picked = Field::new(tr("Limit by"))
        .show(ui, |ui, _| {
            if as_list {
                Select::new(tr("Limit by"), Bind::given(current), &entries).show(ui).value().copied()
            } else {
                Segmented::new(tr("Limit by"), Bind::given(current), &entries).show(ui).value().copied()
            }
        })
        .inner
        .flatten();
    if let Some(by) = picked.filter(|by| *by != current) {
        set_limit(layer, Limit { by, hidden: 0 });
    }
    current
}

/// One checkbox per UV tile, then the button that shows the layer on all of them
pub(crate) fn tile_rows(ui: &mut Ui, layer: u64, tiles: &[u32]) {
    for (index, tile) in tiles.iter().enumerate() {
        if Checkbox::new(Bind::given(shown(layer, index))).label(tile.to_string()).show(ui).value().is_some() {
            toggle(layer, index);
        }
    }

    if Button::new(tr("Show on all UV tiles")).enabled(limited(layer)).show(ui).clicked() {
        show_all(layer);
    }
}
