//! Project the bake brush onto the low poly and share its map edits with the UV view

use egui::{PointerButton, Pos2, Response, Ui};
use serde_json::json;
use texturecraft_engine::Session;
use texturecraft_engine::core::BakePaintTarget;
use texturecraft_engine::geom::{
    Mesh,
    glam::{Mat4, Vec2},
};
use texturecraft_engine::paint::SurfaceHit;

use crate::TextureCraftApp;
use crate::state::Mode;

pub(super) fn paint(app: &mut TextureCraftApp, paths: &[Vec<[f32; 2]>], merge: bool) -> bool {
    let brush = app.ui.bake_paint_brush;
    let command = match brush.target {
        BakePaintTarget::Skew => "bake.skew.paint",
        BakePaintTarget::Cage => "bake.cage.paint",
    };
    let mut params = json!({"radius": brush.radius, "value": brush.value, "hardness": brush.hardness, "continue": merge});
    if let [points] = paths {
        params["points"] = json!(points);
    } else {
        params["paths"] = json!(paths);
    }
    app.run(command, params).is_some()
}

/// Keep the last screen point only until another edit, focus loss or a change of brush target.
pub(super) fn on_model(app: &mut TextureCraftApp, ui: &Ui, response: &Response, free: bool) {
    let brush = app.ui.bake_paint_brush;
    let key = response.id.with("bake_drag");
    let previous = ui.data_mut(|d| d.remove_temp::<(u64, Pos2, bool)>(key));
    if app.ui.mode != Mode::Baking || !brush.on || !free || super::bake_visualization(app).is_some_and(|view| !view.low_poly.shown) {
        return;
    }
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
    }

    let set = app.session.ts();
    let owner = |s: &Session| key.with((s.log_id, set, brush.target as u8, s.steps_added(), s.document_revision())).value();
    let primary = PointerButton::Primary;
    let Some(end) = response.interact_pointer_pos() else { return };
    let (start, mut painted) = if response.clicked_by(primary) {
        (end, false)
    } else if response.drag_started_by(primary) {
        (ui.input(|i| i.pointer.press_origin()).unwrap_or(end), false)
    } else if response.dragged_by(primary) || response.drag_stopped_by(primary) {
        let Some((id, start, painted)) = previous else { return };
        if id != owner(&app.session) {
            return;
        }
        (start, painted)
    } else {
        return;
    };

    let rect = response.rect;
    if start != end || previous.is_none() {
        // Pick along the screen segment to detect gaps, but let the brush set its own dab spacing.
        let steps = start.distance(end).min(rect.size().length()).ceil() as usize;
        let mut paths = Vec::new();
        let mut points = Vec::new();
        let mut last: Option<SurfaceHit> = None;
        let viewport = app.session.viewport;
        let mut trace = Trace { projection: app.session.camera.view_proj(viewport.x / viewport.y), picks: MAX_EXTRA_PICKS, crossings: Vec::new() };
        for i in 0..=steps {
            let at = start.lerp(end, i as f32 / steps.max(1) as f32);
            let local = at - rect.min;
            let hit = rect
                .contains(at)
                .then(|| app.session.pick(Vec2::new(local.x, local.y), viewport))
                .flatten()
                .filter(|hit| app.session.texture_set_of_material(hit.material) == Some(set));

            // Inside a triangle the screen line is straight in UV space. Keep just
            // the ends and the edge crossings, without noisy intermediate picks.
            match (last, hit) {
                (Some(a), Some(b)) => trace.between(&app.session, a, b, MAX_SUBDIVISIONS),
                (None, Some(b)) => trace.crossings.push(Some(b.uv)),
                (Some(a), None) => trace.crossings.extend([Some(a.uv), None]),
                (None, None) => {}
            }
            if i == steps
                && let Some(b) = hit
            {
                trace.crossings.extend([Some(b.uv), None]);
            }
            for crossing in trace.crossings.drain(..) {
                if let Some(uv) = crossing {
                    push_point(&mut points, uv);
                } else if !points.is_empty() {
                    paths.push(std::mem::take(&mut points));
                }
            }
            last = hit;
        }
        // A single map copy and history edit even when the pointer crosses many islands.
        if !paths.is_empty() {
            if !paint(app, &paths, painted) {
                return;
            }
            painted = true;
        }
    }
    if response.dragged_by(primary) {
        ui.data_mut(|d| d.insert_temp(key, (owner(&app.session), end, painted)));
    }
}

/// Each segment ends in a dab. Keep bends and reversals but remove straight subdivisions,
/// allowing for rounding when consecutive triangles share the same UV line.
fn push_point(points: &mut Vec<[f32; 2]>, uv: Vec2) {
    if points.last() == Some(&uv.to_array()) {
        return;
    }
    if let [.., start, end] = points.as_mut_slice() {
        let (a, b) = (Vec2::from(*start), Vec2::from(*end));
        if (b - a).dot(uv - b) >= 0.0 && (b - a).perp_dot(uv - b).abs() <= 1e-6 * (uv - a).length() {
            *end = uv.to_array();
            return;
        }
    }
    points.push(uv.to_array());
}

/// A hard normal can split vertices without splitting their UVs.
fn shared_uv_vertices(mesh: &Mesh, a: u32, b: u32) -> Option<(usize, Option<usize>)> {
    let (a, b) = (mesh.tri(a as usize)?, mesh.tri(b as usize)?);
    let mut shared = a.into_iter().filter(|&i| b.iter().any(|&j| mesh.positions[i] == mesh.positions[j] && mesh.uvs[i] == mesh.uvs[j]));
    Some((shared.next()?, shared.next()))
}

// Bound the depth of a subpixel search and the total extra ray casts per pointer update.
const MAX_SUBDIVISIONS: u8 = 12;
const MAX_EXTRA_PICKS: usize = 16_384;

struct Trace {
    projection: Mat4,
    picks: usize,
    /// UV corners of the line, with a break at each unconnected interval.
    crossings: Vec<Option<Vec2>>,
}

impl Trace {
    /// Resolve a chain of adjacent triangles. Never infer connectivity from brush size.
    fn between(&mut self, session: &Session, a: SurfaceHit, b: SurfaceHit, depth: u8) {
        if a.tri == b.tri {
            return;
        }
        if let Some(vertices) = shared_uv_vertices(&session.mesh, a.tri, b.tri)
            && let Some(uv) = self.crossing(session, a.screen, b.screen, vertices)
        {
            self.crossings.push(Some(uv));
            return;
        }
        let screen = a.screen.lerp(b.screen, 0.5);
        if depth > 0 && self.picks > 0 && screen != a.screen && screen != b.screen {
            self.picks -= 1;
            if let Some(mid) = session.pick(screen, session.viewport).filter(|mid| mid.material == a.material) {
                self.between(session, a, mid, depth - 1);
                self.between(session, mid, b, depth - 1);
                return;
            }
        }

        // Keep both pieces up to their last known surface points without bridging the gap.
        self.crossings.extend([Some(a.uv), None, Some(b.uv)]);
    }

    /// Intersect the screen line with the edge in homogeneous coordinates. The parameter
    /// along the edge then interpolates the UV correctly even with perspective.
    fn crossing(&self, session: &Session, start: Vec2, end: Vec2, (i, other): (usize, Option<usize>)) -> Option<Vec2> {
        let direction = end - start;
        let relative = |index: usize| {
            let p = self.projection * session.mesh.positions[index].extend(1.0);
            let xy = Vec2::new(p.w + p.x, p.w - p.y) * session.viewport * 0.5 - start * p.w;
            (xy, p.w)
        };
        let (a, wa) = relative(i);
        // At a fan's centre the next face may share only the vertex itself.
        // Accept it only if the pointer segment actually passes through it.
        let Some(j) = other else {
            let along = (a / wa).dot(direction) / direction.length_squared();
            return (wa > 0.0 && (0.0..=1.0).contains(&along) && (a / wa - direction * along).length() <= 0.0001).then_some(session.mesh.uvs[i]);
        };
        let (b, wb) = relative(j);
        let t = direction.perp_dot(a) / direction.perp_dot(a - b);
        if !(0.0..=1.0).contains(&t) {
            return None;
        }

        // Overlapping projected faces can share an edge outside the pointer segment.
        let w = wa + t * (wb - wa);
        let distance = a.lerp(b, t).dot(direction.normalize()) / w;
        if w <= 0.0 || !(-0.001..=direction.length() + 0.001).contains(&distance) {
            return None;
        }
        Some(session.mesh.uvs[i].lerp(session.mesh.uvs[j], t))
    }
}
