//! Shelf assets dropped between the layer stack's rows or on an empty mask slot

use egui::{Id, Pos2, Ui};
use serde_json::{Value, json};
use texturecraft_engine::core::LayerId;

use crate::TextureCraftApp;
use crate::decal_drop::{MASK_CHOICE, image_menu};
use crate::shelf::Asset;

/// The share of a row's height at its top and bottom where a drop lands between the rows
const BETWEEN_ZONE: f32 = 0.25;

/// Where a drop on a layer's row lands
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StackPlace {
    Above,
    Onto,
    Below,
}

impl StackPlace {
    pub(crate) fn at(pointer: Pos2, row: egui::Rect) -> Self {
        let share = (pointer.y - row.top()) / row.height();
        if share < BETWEEN_ZONE {
            StackPlace::Above
        } else if share > 1.0 - BETWEEN_ZONE {
            StackPlace::Below
        } else {
            StackPlace::Onto
        }
    }
}

/// An image or alpha dropped on the layer stack, added as a fill layer once the menu at the drop point is picked
#[derive(Clone)]
pub(crate) struct StackDrop {
    pub(crate) asset: Asset,
    pub(crate) label: String,
    /// The layer it was dropped beside, or `None` at the bottom of the stack
    pub(crate) layer: Option<LayerId>,
    pub(crate) place: StackPlace,
    pub(crate) texture_set: usize,
    pub(crate) screen_position: Pos2,
}

impl StackDrop {
    fn menu_id() -> Id {
        Id::unique("stack_drop_menu")
    }

    pub(crate) fn open(self, ui: &Ui) {
        ui.ctx().data_mut(|data| data.insert_temp(Self::menu_id(), self));
    }

    /// Show the waiting drop's menu; a pick adds the layer
    pub(crate) fn show_menu(app: &mut TextureCraftApp, ui: &Ui) {
        let id = Self::menu_id();
        let Some(drop) = ui.ctx().data(|data| data.get_temp::<StackDrop>(id)) else { return };

        let (picked, closes) = image_menu(app, ui, id, drop.texture_set, drop.screen_position, ui.layer_id());
        if picked.is_some() || closes {
            ui.ctx().data_mut(|data| data.remove::<StackDrop>(id));
        }
        if let Some(choice) = picked {
            add_image_layer(app, &drop, choice);
        }
    }
}

/// Whether an empty mask slot takes `asset`: what a new mask can start with
pub(crate) fn slot_takes(asset: &Asset) -> bool {
    matches!(asset, Asset::Texture(_) | Asset::Alpha(_) | Asset::Filter(_) | Asset::SmartMask(_) | Asset::SavedMask(_))
}

/// MOCK: the shipped drop is one engine command, so it is one undo step
pub(crate) fn fill_slot(app: &mut TextureCraftApp, layer: LayerId, asset: &Asset) {
    let layer = layer.0;
    app.run("layer.select", json!({"layer": layer}));
    match asset {
        Asset::Texture(image) => app.run("mask.add.bitmap", json!({"layer": layer, "image": image})),
        Asset::Alpha(alpha) => app.run("mask.add.bitmap", json!({"layer": layer, "alpha": alpha})),
        Asset::Filter(filter) => app.run("effect.add.filter", json!({"layer": layer, "filter": filter, "target": "mask"})),
        Asset::SmartMask(name) => app.run("mask.smart.apply", json!({"layer": layer, "name": name})),
        Asset::SavedMask(path) => app.run("mask.smart.apply", json!({"layer": layer, "path": path})),
        _ => None,
    };
}

/// MOCK: the shipped pick is one engine command
fn add_image_layer(app: &mut TextureCraftApp, drop: &StackDrop, choice: &str) {
    let Asset::Texture(image) = &drop.asset else { return };
    let name = std::path::Path::new(&drop.label).file_stem().and_then(|stem| stem.to_str()).unwrap_or(&drop.label).to_owned();
    let added = if choice == MASK_CHOICE {
        app.run("layer.add.fill", json!({"name": name}))
    } else {
        app.run("layer.add.image", json!({"name": image, "channel": choice}))
    };
    let Some(layer) = added.and_then(|added| added["layer"].as_u64()) else { return };
    if choice == MASK_CHOICE {
        app.run("mask.add.bitmap", json!({"layer": layer, "image": image}));
    }
    app.run("layer.rename", json!({"layer": layer, "name": name}));
    place_layer(app, layer, drop.layer, drop.place);
}

/// MOCK: a new Passthrough paint layer holding `filter`, beside a layer or on top of the stack
pub(crate) fn add_filter_layer(app: &mut TextureCraftApp, filter: &str, label: &str, beside: Option<(LayerId, StackPlace)>) {
    let Some(layer) = app.run("layer.add.paint", json!({"name": label})).and_then(|added| added["layer"].as_u64()) else { return };
    app.run("layer.blend", json!({"layer": layer, "channel": "all", "mode": "passthrough"}));
    app.run("effect.add.filter", json!({"layer": layer, "filter": filter, "target": "content"}));
    match beside {
        Some((target, place)) => place_layer(app, layer, Some(target), place),
        None => to_top(app, layer),
    }
}

/// MOCK: a new fill layer with the smart mask `params` names, on top of the stack
pub(crate) fn add_smart_mask_layer(app: &mut TextureCraftApp, mut params: Value) {
    let Some(layer) = app.run("layer.add.fill", json!({})).and_then(|added| added["layer"].as_u64()) else { return };
    params["layer"] = json!(layer);
    app.run("mask.smart.apply", params);
    to_top(app, layer);
}

fn to_top(app: &mut TextureCraftApp, layer: u64) {
    let top = app.session.doc.project.texture_sets[app.session.ts()].stack.last().copied();
    if let Some(top) = top.filter(|top| top.0 != layer) {
        app.run("layer.move", json!({"layer": layer, "above": top.0}));
    }
}

fn place_layer(app: &mut TextureCraftApp, layer: u64, target: Option<LayerId>, place: StackPlace) {
    let stack = &app.session.doc.project.texture_sets[app.session.ts()].stack;
    let params = match (target, place) {
        (Some(target), StackPlace::Above) => json!({"layer": layer, "above": target.0}),
        (Some(target), _) => {
            let under = stack.iter().take_while(|id| **id != target).filter(|id| id.0 != layer).last();
            under.map_or(json!({"layer": layer, "index": 0}), |under| json!({"layer": layer, "above": under.0}))
        }
        (None, _) => json!({"layer": layer, "index": 0}),
    };
    app.run("layer.move", params);
}
