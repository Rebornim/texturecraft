//! Where an agent's command works in this window, for the suite's agent pointer ([`craft_automation::pointer`]).

use craft_automation::pointer::{Stop, Work, aim};
use egui::{Context, Id, Pos2, Rect, pos2};
use serde_json::Value;
use texturecraft_engine::geom::glam::{Vec2, Vec3};

use crate::TextureCraftApp;

/// How much nearer than the pointer's place the model may be before the place counts as hidden, as a share of its distance
const HIDDEN_SLACK: f32 = 0.02;

/// Tells the agent pointer where the command it shows works now
pub(crate) fn point(app: &TextureCraftApp, ctx: &Context) {
    aim(ctx, |command, params, ran| {
        let view = app.viewport_rect;
        let mut work =
            Work { label: label(command), accent: Some(crate::theme::Tokens::get(ctx).viewport_accent), canvas: Some(view), ..Work::default() };
        let anchor = Id::unique("agent pointer anchor");
        if ran {
            // The pointer rests on the paint it left: it follows the model as the view turns
            let place = ctx.data(|data| data.get_temp::<Vec3>(anchor));
            if let Some((at, hidden)) = place.and_then(|place| on_screen(app, place)) {
                (work.rests_at, work.behind) = (Some(at), hidden);
            }
            return Some(work);
        }

        ctx.data_mut(|data| data.remove_temp::<Vec3>(anchor));
        // A command on a layer goes to its row in the Layers panel after its own button, if it has one.
        if !command.starts_with("layer.add") && !command.starts_with("tool.") {
            let id = params.get("layer").and_then(Value::as_u64).map(texturecraft_engine::core::LayerId).or_else(|| app.session.selected_layer_id());
            if let Some(layer) = id.and_then(|id| app.session.doc.project.layer(id).ok()) {
                work.stops = vec![Stop::Control(String::new()), Stop::Control(layer.name.clone())];
            }
        }
        if matches!(command, "tool.stroke" | "tool.click") {
            let path = stroke_points(app, params);
            if let Some(hit) = path.iter().rev().find_map(|point| app.session.pick(*point, app.session.viewport)) {
                ctx.data_mut(|data| data.insert_temp(anchor, hit.pos));
            }
            work.stops.push(Stop::Trace(path.into_iter().map(|point| screen(view, point)).collect()));
        }
        Some(work)
    });
}

/// The command's name as the menus have it
fn label(command: &str) -> Option<String> {
    texturecraft_engine::commands::find(command).map(|spec| crate::i18n::tr(spec.label).to_owned())
}

fn screen(view: Rect, point: Vec2) -> Pos2 {
    view.min + egui::vec2(point.x, point.y)
}

/// The points of a stroke or click in the view's own pixels: the command gives them in the size it names
fn stroke_points(app: &TextureCraftApp, params: &Value) -> Vec<Vec2> {
    let pair = |value: &Value| Some(Vec2::new(value.get(0)?.as_f64()? as f32, value.get(1)?.as_f64()? as f32));
    let given = params.get("viewport").and_then(pair).unwrap_or(app.session.viewport);
    let scale = app.session.viewport / given.max(Vec2::ONE);
    let single = || Some(vec![Vec2::new(params.get("x")?.as_f64()? as f32, params.get("y")?.as_f64()? as f32)]);
    let points = params.get("points").and_then(Value::as_array).map(|points| points.iter().filter_map(pair).collect());
    points.or_else(single).unwrap_or_default().into_iter().map(|point| point * scale).collect()
}

/// Where the 3D view draws `place` now, and whether the model hides it
fn on_screen(app: &TextureCraftApp, place: Vec3) -> Option<(Pos2, bool)> {
    let (session, view) = (&app.session, app.viewport_rect);
    let size = session.viewport;
    let ndc = session.camera.project(place, size.x / size.y)?;
    let point = Vec2::new((ndc.x + 1.0) * 0.5 * size.x, (1.0 - ndc.y) * 0.5 * size.y);
    let at = pos2(view.min.x + point.x, view.min.y + point.y);
    let ray = session.camera.ray(Vec2::new(ndc.x, ndc.y), size.x / size.y);
    let hidden = session.pick(point, size).is_some_and(|hit| hit.pos.distance(ray.origin) < place.distance(ray.origin) * (1.0 - HIDDEN_SLACK));
    view.contains(at).then_some((at, hidden))
}
