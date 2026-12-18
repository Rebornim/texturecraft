//! Mock on the old UI: the UV tile half of a layer's geometry mask, kept in memory only

use std::collections::BTreeMap;
use std::sync::Mutex;

use egui::Ui;

use crate::TextureCraftApp;
use crate::i18n::tr;
use crate::property_sheet::PropertySheet;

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

/// The Geometry mask section in a set with several UV tiles: what the mask chooses by, then one check per tile or the mesh parts
pub(crate) fn section(app: &mut TextureCraftApp, ui: &mut Ui, layer: u64, tiles: &[u32]) {
    PropertySheet::show(ui, ("geometry_tiles", layer), |sheet| {
        sheet.space(10.0);
        sheet.embed(|ui| ui.label(crate::theme::caption(tr("Geometry mask"))));
        sheet.space(4.0);
        let current = limit(layer).by;
        let name = |by: LimitBy| if by == LimitBy::UvTiles { tr("UV tiles") } else { tr("Mesh parts") };
        let modes = [LimitBy::UvTiles, LimitBy::MeshParts];
        let picked = if app.session.doc.project.name == "List variant" {
            sheet.dropdown(tr("Limit by"), current, &modes, |by| name(by).to_owned(), None).0
        } else {
            sheet.switch(tr("Limit by"), &modes.map(name), usize::from(current == LimitBy::MeshParts)).map(|index| modes[index])
        };
        if let Some(by) = picked.filter(|by| *by != current) {
            set_limit(layer, Limit { by, hidden: 0 });
        }
        if current == LimitBy::MeshParts {
            sheet.space(4.0);
            sheet.embed(|ui| crate::dock::geometry_part_rows(app, ui));
            return;
        }

        for (index, tile) in tiles.iter().enumerate() {
            let mut on = shown(layer, index);
            if sheet.check(&tile.to_string(), &mut on) {
                toggle(layer, index);
            }
        }
        sheet.space(4.0);
        let show = egui::Button::new(tr("Show on all UV tiles"));
        if sheet.embed(|ui| ui.add_enabled(limited(layer), show)).clicked() {
            show_all(layer);
        }
    });
}
