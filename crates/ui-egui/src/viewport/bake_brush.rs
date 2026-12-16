//! Project the bake brush onto the low poly and share its map edits with the UV view

use egui::{PointerButton, Pos2, Response, Ui};
use serde_json::json;
use texturecraft_engine::core::BakePaintTarget;
use texturecraft_engine::geom::glam::Vec2;

use crate::TextureCraftApp;
use crate::state::Mode;

pub(super) fn paint(app: &mut TextureCraftApp, points: &[[f32; 2]], merge: bool) -> bool {
    let brush = app.ui.bake_paint_brush;
    let command = match brush.target {
        BakePaintTarget::Skew => "bake.skew.paint",
        BakePaintTarget::Cage => "bake.cage.paint",
    };
    app.run(command, json!({"points": points, "radius": brush.radius, "value": brush.value, "hardness": brush.hardness, "continue": merge})).is_some()
}

/// Keep the last screen point and whether this drag has already made an undo step
pub(super) fn on_model(app: &mut TextureCraftApp, ui: &Ui, response: &Response, free: bool) {
    let brush = app.ui.bake_paint_brush;
    if app.ui.mode != Mode::Baking || !brush.on {
        return;
    }
    let set = app.session.ts();
    let key = response.id.with(("bake_drag", app.session.log_id, set, brush.target as u8));
    let previous = ui.data_mut(|d| d.remove_temp::<(Pos2, bool)>(key));
    if !free || !app.ui.bake_visualization.project_mesh.shown {
        return;
    }
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
    }

    let primary = PointerButton::Primary;
    let Some(end) = response.interact_pointer_pos() else { return };
    let (start, mut painted) = if response.clicked_by(primary) {
        (end, false)
    } else if response.drag_started_by(primary) {
        (ui.input(|i| i.pointer.press_origin()).unwrap_or(end), false)
    } else if response.dragged_by(primary) || response.drag_stopped_by(primary) {
        let Some(last) = previous else { return };
        last
    } else {
        return;
    };

    let rect = response.rect;
    if start != end || previous.is_none() {
        // Sample at screen point intervals. Only interpolate within a triangle or between
        // overlapping brush footprints so a UV seam never draws a line across the map
        let steps = start.distance(end).min(rect.size().length()).ceil() as usize;
        let mut points = Vec::new();
        let mut last = None;
        for i in 0..=steps {
            let at = start.lerp(end, i as f32 / steps.max(1) as f32);
            let local = at - rect.min;
            let hit = rect.contains(at).then(|| app.session.pick(Vec2::new(local.x, local.y), app.session.viewport)).flatten()
                .filter(|hit| app.session.texture_set_of_material(hit.material) == Some(set));
            let joined = last.zip(hit.as_ref()).is_some_and(|((tri, uv), hit)| tri == hit.tri || hit.uv.distance(uv) <= brush.radius);
            if !joined && !points.is_empty() {
                if !paint(app, &points, painted) {
                    return;
                }
                painted = true;
                points.clear();
            }
            last = hit.map(|hit| {
                points.push(hit.uv.to_array());
                (hit.tri, hit.uv)
            });
        }
        if !points.is_empty() {
            if !paint(app, &points, painted) {
                return;
            }
            painted = true;
        }
    }
    if response.dragged_by(primary) {
        ui.data_mut(|d| d.insert_temp(key, (end, painted)));
    }
}
