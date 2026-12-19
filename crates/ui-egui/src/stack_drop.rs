//! An image or alpha dropped on the Layers panel's rows waits for a menu pick there: the mask of a new fill layer, or one of its channels

use craft::layers::ui::panel::LayerPosition;
use craft::ui::contract::overlay::Anchor;
use craft::ui::contract::{Bind, Trigger};
use craft::ui::menu::Menu;
use craft::ui::runtime::drag;
use egui::{Context, Pos2, Response, Ui, ViewportId};
use serde_json::json;
use texturecraft_engine::core::LayerId;

use crate::TextureCraftApp;
use crate::decal_drop::choices;
use crate::i18n::tr;
use crate::shelf::{Asset, ShelfDrag};
use crate::state::Mode;

/// An image or alpha dropped beside a layer, added as a fill layer once the menu at the drop point is picked
#[derive(Clone, Debug, PartialEq)]
pub struct StackDrop {
    /// The image or alpha
    asset: Asset,
    /// The layer it was dropped beside
    layer: LayerId,
    /// Where beside that layer
    position: LayerPosition,
    /// The project, texture set and mode it was dropped in
    place: (u64, usize, Mode),
    /// The window it was dropped in
    window: ViewportId,
    /// The drop point on screen, where the menu opens
    screen_position: Pos2,
    /// Whether the Layers panel showed the menu since the last pass began
    shown: bool,
}

/// Where the app is now, for a waiting drop to compare with
fn place_of(app: &TextureCraftApp) -> (u64, usize, Mode) {
    (app.session.project_id, app.session.ts(), app.ui.mode)
}

/// Opens the menu for the image or alpha `drag` released `position` of the row of `layer`, in the release's own pass
pub(crate) fn ask(app: &mut TextureCraftApp, ctx: &Context, drag: &ShelfDrag, layer: LayerId, position: LayerPosition) {
    // The session's pointer stays right when the drag began in another window
    let dropped_at = drag::dragging::<ShelfDrag>(ctx).map(|(_, pointer)| pointer).or_else(|| ctx.input(|input| input.pointer.latest_pos()));
    let Some(screen_position) = dropped_at else { return };

    app.stack_drop =
        Some(StackDrop { asset: drag.asset.clone(), layer, position, place: place_of(app), window: ctx.viewport_id(), screen_position, shown: true });
}

/// Begins a pass: a drop whose menu the last pass did not show is let go, so a hidden Layers panel keeps nothing waiting
pub(crate) fn begin_pass(app: &mut TextureCraftApp) {
    app.stack_drop = app.stack_drop.take().filter(|drop| drop.shown).map(|drop| StackDrop { shown: false, ..drop });
}

/// Shows the waiting drop's menu (`app.stack_drop`) over the Layers panel `panel`. A pick adds the layer; Escape or a press
/// outside lets the drop go, and so does anything that takes away the place it was dropped on.
pub(crate) fn show(app: &mut TextureCraftApp, ui: &mut Ui, panel: &Response) {
    let Some(drop) = app.stack_drop.take() else { return };
    let project = &app.session.doc.project;
    let target_is_here = project.locate(drop.layer).is_some_and(|(set, _, _)| set == app.session.ts());
    if drop.place != place_of(app) || drop.window != ui.ctx().viewport_id() || !target_is_here {
        return;
    }

    let mut open = true;
    let picked = Menu::new(tr("Add image as").to_owned())
        .open(Bind::bound(&mut open))
        .opened_by(panel, Trigger::Manual)
        .anchor(Anchor::Point(drop.screen_position))
        .pick(ui, &choices(app, app.session.ts()))
        .picked;

    // The menu writes `false` through its binding for every way it closes
    match picked {
        Some(channel) => add_layer(app, &drop, channel),
        None if open => app.stack_drop = Some(StackDrop { shown: true, ..drop }),
        None => {}
    }
}

fn add_layer(app: &mut TextureCraftApp, drop: &StackDrop, channel: &str) {
    let params = match &drop.asset {
        Asset::Texture(image) => json!({"name": image, "channel": channel}),
        Asset::Alpha(alpha) => json!({"alpha": alpha, "channel": channel}),
        _ => return,
    };

    app.run("layer.add.image", crate::shelf_drop::beside(params, drop.layer, drop.position));
}
