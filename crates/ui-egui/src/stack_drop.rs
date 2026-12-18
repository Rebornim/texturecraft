//! An image or alpha dropped between the Layers panel's rows waits for a menu pick there: the mask of a new fill layer, or one of its channels

use craft::layers::ui::panel::LayerPosition;
use craft::ui::contract::overlay::Anchor;
use craft::ui::contract::{Bind, Trigger};
use craft::ui::menu::Menu;
use egui::{Pos2, Response, Ui};
use serde_json::json;
use texturecraft_engine::core::LayerId;

use crate::TextureCraftApp;
use crate::decal_drop::{MASK_CHOICE, choices};
use crate::i18n::tr;
use crate::shelf::Asset;

/// An image or alpha dropped on the layer stack, added as a fill layer once the menu at the drop point is picked
#[derive(Clone, Debug, PartialEq)]
pub struct StackDrop {
    /// The image or alpha
    pub asset: Asset,
    /// Its name on the shelf, the new layer's name
    pub label: String,
    /// The layer it was dropped beside
    pub layer: LayerId,
    /// Where beside that layer
    pub position: LayerPosition,
    /// The texture set whose stack it was dropped on
    pub texture_set: usize,
    /// The drop point on screen, where the menu opens
    pub screen_position: Pos2,
}

/// Shows the waiting drop's menu (`app.stack_drop`) over the Layers panel `panel`. A pick adds the layer; Escape or a
/// press outside drops it, and so does another texture set.
pub(crate) fn show(app: &mut TextureCraftApp, ui: &mut Ui, panel: &Response) {
    let Some(drop) = app.stack_drop.clone() else { return };
    if drop.texture_set != app.session.ts() {
        app.stack_drop = None;
        return;
    }

    let mut open = true;
    let picked = Menu::new(tr("Add image as").to_owned())
        .open(Bind::bound(&mut open))
        .opened_by(panel, Trigger::Manual)
        .anchor(Anchor::Point(drop.screen_position))
        .pick(ui, &choices(app, drop.texture_set))
        .picked;

    if picked.is_some() || !open {
        app.stack_drop = None;
    }
    if let Some(choice) = picked {
        add_layer(app, &drop, choice);
    }
}

/// MOCK: the shipped pick runs one engine command, so it is one undo step
fn add_layer(app: &mut TextureCraftApp, drop: &StackDrop, choice: &str) {
    let Asset::Texture(image) = &drop.asset else { return };
    let added = if choice == MASK_CHOICE {
        app.run("layer.add.fill", json!({"name": drop.label}))
    } else {
        app.run("layer.add.image", json!({"name": image, "channel": choice}))
    };
    let Some(layer) = added.and_then(|added| added["layer"].as_u64()) else { return };
    if choice == MASK_CHOICE {
        app.run("mask.add.bitmap", json!({"layer": layer, "image": image}));
    }
    let name = std::path::Path::new(&drop.label).file_stem().and_then(|stem| stem.to_str()).unwrap_or(&drop.label).to_owned();
    app.run("layer.rename", json!({"layer": layer, "name": name}));
    place(app, layer, drop.layer, drop.position);
}

/// MOCK: a new Passthrough paint layer holding `filter`, `beside` a layer or on top of the stack
pub(crate) fn add_filter_layer(app: &mut TextureCraftApp, filter: &str, label: &str, beside: Option<(LayerId, LayerPosition)>) {
    let Some(layer) = app.run("layer.add.paint", json!({"name": label})).and_then(|added| added["layer"].as_u64()) else { return };
    app.run("layer.blend", json!({"layer": layer, "channel": "all", "mode": "passthrough"}));
    app.run("effect.add.filter", json!({"layer": layer, "filter": filter, "target": "content"}));
    match beside {
        Some((target, position)) => place(app, layer, target, position),
        None => to_top(app, layer),
    }
}

/// MOCK: a new fill layer with the smart mask `params` names, on top of the stack
pub(crate) fn add_smart_mask_layer(app: &mut TextureCraftApp, mut params: serde_json::Value) {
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

fn place(app: &mut TextureCraftApp, layer: u64, target: LayerId, position: LayerPosition) {
    let params = match position {
        LayerPosition::Before => json!({"layer": layer, "above": target.0}),
        LayerPosition::Into => json!({"layer": layer, "above": target.0, "inside": true}),
        _ => json!({"layer": layer, "index": 0}),
    };
    app.run("layer.move", params);
}
