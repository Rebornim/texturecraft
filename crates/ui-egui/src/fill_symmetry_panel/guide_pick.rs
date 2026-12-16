//! Keep the guide eyedropper scoped to its originating Properties view.

use crate::TextureCraftApp;
use crate::color_picker::ColorPick;
use crate::property_sheet::{SectionScope, current_scope};

/// A pending pick belongs to the bar that started it, even when the other Properties view shows the same fill.
#[derive(Clone, Copy)]
pub(crate) struct GuidePick {
    bar: egui::Id,
    scope: SectionScope,
    layer: texturecraft_engine::core::LayerId,
    target: texturecraft_engine::StackTarget,
    pass: u64,
}

impl GuidePick {
    fn active(self, app: &TextureCraftApp) -> bool {
        let visible = match self.scope {
            SectionScope::Docked => !app.ui.hide_ui && app.ui.dock.is_visible(crate::docking::Panel::Properties),
            SectionScope::Popup => matches!(app.properties_popup, Some(crate::properties_popup::PropertiesPopup::Open { .. })),
            SectionScope::Shelf => false,
        };

        visible && app.session.selected_layer() == Some(self.layer) && app.session.target == self.target && crate::symmetry::guide_symmetry(app).is_some()
    }

    fn cancel(self, app: &mut TextureCraftApp, ctx: &egui::Context) {
        app.fill_guide_pick = None;
        if app.picking_color == Some(self.bar) {
            app.picking_color = None;
            app.screen_pick = None;
        }
        ColorPick::delivered(ctx, self.bar);
    }
}

/// Release a dismissed bar before the screen picker or viewport can consume another click.
pub(crate) fn sync_pick(app: &mut TextureCraftApp, ctx: &egui::Context) {
    let Some(pick) = app.fill_guide_pick else { return };

    if !pick.active(app) {
        pick.cancel(app, ctx);
    } else if app.picking_color != Some(pick.bar) {
        app.fill_guide_pick = None;
    }
}

/// The panel can also switch pages or close during drawing, after input was synchronized.
pub(crate) fn finish_hidden_pick(app: &mut TextureCraftApp, ctx: &egui::Context) {
    if let Some(pick) = app.fill_guide_pick
        && (pick.pass != ctx.cumulative_pass_nr_for(egui::ViewportId::ROOT) || !pick.active(app))
    {
        pick.cancel(app, ctx);
    }
}

/// Remember the root pass even when the Properties panel floats in its own window.
pub(super) fn observe(app: &mut TextureCraftApp, ui: &egui::Ui, pick: ColorPick) {
    if pick.eyedropper
        && app.picking_color == Some(pick.id)
        && let Some(layer) = app.session.selected_layer()
    {
        let pass = ui.ctx().cumulative_pass_nr_for(egui::ViewportId::ROOT);
        app.fill_guide_pick = Some(GuidePick { bar: pick.id, scope: current_scope(ui), layer, target: app.session.target, pass });
    } else if let Some(owner) = &mut app.fill_guide_pick
        && owner.bar == pick.id
    {
        owner.pass = ui.ctx().cumulative_pass_nr_for(egui::ViewportId::ROOT);
    }
}
