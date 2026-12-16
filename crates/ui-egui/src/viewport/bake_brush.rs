//! Project the bake brush onto the low poly and share its map edits with the UV view

use egui::{PointerButton, Pos2, Response, Ui};
use serde_json::json;
use texturecraft_engine::core::BakePaintTarget;
use texturecraft_engine::geom::{Mesh, glam::Vec2};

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
    if !free || super::bake_visualization(app).is_some_and(|view| !view.low_poly.shown) {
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
        // Measure the spacing in the same full grid as the bake brush, including smaller tiles
        let layout = app.session.doc.project.texture_sets[set].block_scales();
        let (_, columns, scales) = layout.layout();
        let aspect = if scales.is_empty() { 1.0 } else { columns as f32 / (scales.len() as u32 / columns) as f32 };
        let grid = |uv: Vec2| {
            let [u, v] = layout.view_uv(uv.to_array(), uv.to_array());
            Vec2::new(u, v / aspect)
        };

        // Pick along the screen segment to detect gaps, but let the brush set its own dab spacing
        let steps = start.distance(end).min(rect.size().length()).ceil() as usize;
        let mut points = Vec::new();
        let mut last: Option<(u32, Vec2)> = None;
        let mut triangle_start = 0;
        for i in 0..=steps {
            let at = start.lerp(end, i as f32 / steps.max(1) as f32);
            let local = at - rect.min;
            let hit = rect
                .contains(at)
                .then(|| app.session.pick(Vec2::new(local.x, local.y), app.session.viewport))
                .flatten()
                .filter(|hit| app.session.texture_set_of_material(hit.material) == Some(set));
            let joined = last
                .zip(hit.as_ref())
                .is_some_and(|((tri, uv), hit)| tri == hit.tri || grid(hit.uv).distance(uv) <= brush.radius || shared_uv_edge(&app.session.mesh, tri, hit.tri));
            if !joined && !points.is_empty() {
                if !paint(app, &points, painted) {
                    return;
                }
                painted = true;
                points.clear();
            }
            last = hit.map(|hit| {
                // A straight screen segment inside one triangle is straight in UV space too
                if last.is_none_or(|(tri, _)| tri != hit.tri) {
                    triangle_start = points.len();
                } else if points.len() > triangle_start + 1 {
                    points.pop();
                }
                points.push(hit.uv.to_array());
                (hit.tri, grid(hit.uv))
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

/// A hard normal can split vertices without splitting their UVs
fn shared_uv_edge(mesh: &Mesh, a: u32, b: u32) -> bool {
    let (Some(a), Some(b)) = (mesh.tri(a as usize), mesh.tri(b as usize)) else { return false };
    a.into_iter().filter(|&i| b.iter().any(|&j| mesh.positions[i] == mesh.positions[j] && mesh.uvs[i] == mesh.uvs[j])).count() >= 2
}
