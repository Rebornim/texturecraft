//! The line above the Bake button after a bake in which maps failed, read from the Baking Log, so the next clean bake or another project clears it

use egui::{Align2, Context, Rect, RichText, vec2};
use egui_phosphor::regular as icon;
use texturecraft_engine::bake::BakeMapState;

use crate::TextureCraftApp;
use crate::docking::Panel;
use crate::i18n::{tr, trf};
use crate::property_sheet::paint_focus_outline;
use crate::theme::Tokens;

/// Gap between the line and what it sits on, as for the pre-bake warnings
const GAP: f32 = 8.0;
/// How far the link's focus ring stands off its underline
const FOCUS_OFFSET: f32 = 3.0;

/// Draws the line above `below` when the last bake left failed maps; returns its rect
pub(crate) fn failed_maps_line(app: &mut TextureCraftApp, ctx: &Context, viewport: Rect, below: Rect) -> Option<Rect> {
    if app.bake_progress().is_some() {
        return None;
    }

    let text = failed_text(app)?;
    let tokens = Tokens::get(ctx);
    let above = (viewport.bottom() - below.top()).max(0.0) + GAP;
    let shown = egui::Area::new(egui::Id::unique("bake_failed_maps")).constrain_to(viewport).anchor(Align2::CENTER_BOTTOM, vec2(0.0, -above)).show(ctx, |ui| {
        egui::Frame::popup(ui.style()).fill(tokens.panel).show(ui, |ui| {
            ui.horizontal(|ui| {
                let line = ui.label(RichText::new(format!("{}  {text}", icon::WARNING_CIRCLE)).color(tokens.danger));
                ui.ctx().accesskit_node_builder(line.id, |node| node.set_live(egui::accesskit::Live::Polite));
                // Room for the focus ring on both sides of the link
                ui.add_space(FOCUS_OFFSET);
                let link = ui.link(tr("Open the Baking Log"));
                ui.add_space(FOCUS_OFFSET);
                if link.has_focus() {
                    paint_focus_outline(ui.painter(), link.rect.expand(FOCUS_OFFSET), tokens.text_strong);
                }
                if link.clicked() {
                    app.ui.dock.focus(Panel::BakingLog);
                }
            });
        });
    });

    Some(shown.response.rect)
}

/// What failed in the Baking Log's latest bake: the failed maps and the one set they belong to, or how many sets
fn failed_text(app: &TextureCraftApp) -> Option<String> {
    let failed: Vec<_> = app.session.bake_log.maps.iter().filter(|row| matches!(row.state, BakeMapState::Failed(_))).collect();
    let first = failed.first()?;
    let mut sets: Vec<usize> = failed.iter().map(|row| row.texture_set).collect();
    sets.dedup();
    let maps = failed.len();

    Some(match (maps, sets.len()) {
        (1, _) => trf("1 map of {set} failed.", &[("set", &first.set_name)]),
        (_, 1) => trf("{n} maps of {set} failed.", &[("n", &maps), ("set", &first.set_name)]),
        (_, count) => trf("{n} maps of {count} texture sets failed.", &[("n", &maps), ("count", &count)]),
    })
}
