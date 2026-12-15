//! Where an agent's command works in this window, for the suite's agent pointer ([`craft_automation::pointer`]).

use craft_automation::pointer::{Stop, Work, aim};
use egui::{Context, Id, Pos2, Rect, pos2};
use serde_json::Value;
use texturecraft_engine::StackTarget;
use texturecraft_engine::core::LayerId;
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
            // What the command changed lights up and the pointer goes to it; a new layer or effect is the selected one.
            // After a slider drag the pointer stays on the slider.
            if !command.starts_with("tool.") && command != "layer.remove" && sliders(ctx, command, params).is_empty() {
                work.changed = part(app, ctx, command, params).into_iter().collect();
            }
            // The pointer rests on the paint it left: it follows the model as the view turns
            let place = ctx.data(|data| data.get_temp::<Vec3>(anchor));
            if let Some((at, hidden)) = place.and_then(|place| on_screen(app, place)) {
                (work.rests_at, work.behind) = (Some(at), hidden);
            }
            return Some(work);
        }

        ctx.data_mut(|data| data.remove_temp::<Vec3>(anchor));
        // The button that starts the command, then the control it changes: a slider is dragged to the new value
        let mut stops = vec![Stop::Control(button(command).unwrap_or_default().to_owned())];
        let drags = sliders(ctx, command, params);
        if drags.is_empty() {
            if let Some(rect) = part(app, ctx, command, params).filter(|_| !command.starts_with("layer.add") && !command.starts_with("tool.")) {
                // What is removed is shown first, then the button that removes it
                if command.ends_with(".remove") || command.ends_with(".delete") || command.ends_with(".cut") {
                    stops.insert(0, Stop::Click(rect.center()));
                } else {
                    stops.push(Stop::Click(rect.center()));
                }
            }
        } else {
            stops.extend(drags.into_iter().map(Stop::Drag));
        }
        // The brush's colour, and the swatches taken from it, are its swatch in Properties
        if command == "tool.material" || command.starts_with("swatch.") {
            let channel = params.get("channel").and_then(Value::as_str).unwrap_or("baseColor");
            if let Some(rect) = spot(ctx, &format!("tool_{channel}")) {
                stops.push(Stop::Click(rect.center()));
            }
        }
        // A command that also names a texture set goes there too
        if let Some(set) = params.get("ts").and_then(Value::as_u64).and_then(|ts| app.session.doc.project.texture_sets.get(ts as usize)) {
            stops.push(Stop::Control(set.name.clone()));
        }
        // Commands on the view work in it: a spot it names, or its middle
        if command.starts_with("camera.") || command.starts_with("viewport.") {
            let named = (params.get("x").is_some() && params.get("y").is_some()).then(|| stroke_points(app, params)).and_then(|points| points.first().copied());
            if command != "camera.orbit" {
                stops.push(Stop::Click(named.map_or(view.center(), |point| screen(view, point))));
            }
        }
        if command == "camera.orbit" {
            // A turn of the view is a drag across it: two pixels a degree, at most a third of the view
            let turn = |key: &str| params.get(key).and_then(Value::as_f64).unwrap_or(0.0) as f32;
            let (wide, high) = (view.width() / 3.0, view.height() / 3.0);
            let reach = egui::vec2((turn("dx") * 2.0).clamp(-wide, wide), (turn("dy") * 2.0).clamp(-high, high));
            let from = view.center() - reach * 0.5;
            stops.push(Stop::Drag(vec![from, from + reach]));
        }
        if matches!(command, "tool.stroke" | "tool.click") {
            let path = stroke_points(app, params);
            if let Some(hit) = path.iter().rev().find_map(|point| app.session.pick(*point, app.session.viewport)) {
                ctx.data_mut(|data| data.insert_temp(anchor, hit.pos));
            }
            stops.push(Stop::Trace(path.into_iter().map(|point| screen(view, point)).collect()));
        }
        if stops.len() > 1 {
            work.stops = stops;
        }
        Some(work)
    });
}

/// The toolbar button that starts a command whose own name differs from it
fn button(command: &str) -> Option<&'static str> {
    let group = command.rsplit_once('.').map_or(command, |(group, _)| group);
    Some(match (group, command) {
        ("effect.add", _) => "Add effect",
        ("mask.add" | "mask.smart", _) => "Add mask",
        (_, "layer.add.group") => "Add folder",
        (_, "material.apply") => "Add smart material",
        (_, "layer.remove") => "Remove layer",
        _ => return None,
    })
}

/// A part of a row in the Layers panel
#[derive(Clone, Copy, Debug)]
pub(crate) enum Part {
    Row,
    Eye,
    Name,
    Mode,
    Opacity,
}

/// Notes where the Layers panel drew a part of the row of a layer or effect, while it shows
pub(crate) fn drawn(ui: &egui::Ui, id: LayerId, part: Part, rect: Rect) {
    let shown = rect.intersect(ui.clip_rect());
    let key = part_key(id, part);
    // Read before the data is locked: the context cannot be asked again inside it
    let pass = ui.ctx().cumulative_pass_nr();
    ui.ctx().data_mut(|data| {
        if shown.is_positive() && shown.height() > rect.height() * 0.5 {
            data.insert_temp(key, (shown, pass));
        } else {
            data.remove::<(Rect, u64)>(key);
        }
    });
}

/// Notes where a control the window drew by its own id is, such as the tool's colour swatch `tool_baseColor`
pub(crate) fn drawn_spot(ui: &egui::Ui, id: &str, rect: Rect) {
    let shown = rect.intersect(ui.clip_rect());
    if shown.is_positive() {
        let pass = ui.ctx().cumulative_pass_nr();
        ui.ctx().data_mut(|data| data.insert_temp(Id::new(("agent pointer spot", id)), (shown, pass)));
    }
}

fn spot(ctx: &Context, id: &str) -> Option<Rect> {
    fresh(ctx, ctx.data(|data| data.get_temp::<(Rect, u64)>(Id::new(("agent pointer spot", id)))))
}

/// A place the window drew on this pass or the one before: a row of a folded layer is gone, whatever it was before
fn fresh(ctx: &Context, drawn: Option<(Rect, u64)>) -> Option<Rect> {
    drawn.filter(|(_, pass)| ctx.cumulative_pass_nr().saturating_sub(*pass) <= 2).map(|(rect, _)| rect)
}

fn part_key(id: LayerId, part: Part) -> Id {
    Id::new(("agent pointer row", id.0, part as u8))
}

fn row_part(ctx: &Context, id: LayerId, part: Part) -> Option<Rect> {
    fresh(ctx, ctx.data(|data| data.get_temp::<(Rect, u64)>(part_key(id, part))))
}

/// The control a command changes in the Layers panel: the eye, the name, the blend mode or opacity of the row it names
/// (its effect, its layer, or else what is selected), or the row itself
fn part(app: &TextureCraftApp, ctx: &Context, command: &str, params: &Value) -> Option<Rect> {
    let has = |key: &str| params.get(key).is_some();
    if !["layer.", "effect.", "mask."].iter().any(|group| command.starts_with(group)) {
        return None;
    }
    let which = match command {
        "layer.visible" => Part::Eye,
        "layer.rename" => Part::Name,
        "layer.blend" | "effect.set" if has("opacity") => Part::Opacity,
        "layer.blend" | "effect.set" if has("mode") || has("blend") => Part::Mode,
        "effect.set" if has("visible") => Part::Eye,
        "effect.set" if has("name") => Part::Name,
        _ => Part::Row,
    };
    let id = |key: &str| params.get(key).and_then(Value::as_u64).map(LayerId);
    let selected_effect = match app.session.target {
        StackTarget::Effect(effect) => Some(effect),
        _ => None,
    };
    let rows = [id("effect"), id("layer"), selected_effect.filter(|_| command.starts_with("effect.")), app.session.selected_layer_id()];
    rows.into_iter().flatten().find_map(|row| row_part(ctx, row, which).or_else(|| row_part(ctx, row, Part::Row)))
}

/// A slider as the window drew it: its track from left to right at a height, its range and value, and the pass
#[derive(Clone, Debug)]
struct Slider {
    track: std::ops::RangeInclusive<f32>,
    y: f32,
    range: std::ops::RangeInclusive<f32>,
    value: f32,
    pass: u64,
}

/// Notes a slider the window draws, by its label
pub(crate) fn drawn_slider(ui: &egui::Ui, label: &str, track: std::ops::RangeInclusive<f32>, y: f32, range: std::ops::RangeInclusive<f32>, value: f32) {
    let shown = ui.clip_rect();
    if !(shown.x_range().contains(*track.start()) && shown.y_range().contains(y)) {
        return;
    }
    let pass = ui.ctx().cumulative_pass_nr();
    ui.ctx().data_mut(|data| data.insert_temp(slider_key(label), Slider { track, y, range, value, pass }));
}

fn slider_key(label: &str) -> Id {
    Id::new(("agent pointer slider", plain(label)))
}

/// `Noise scale:` or `noiseScale` as `noise scale`
fn plain(name: &str) -> String {
    let mut out = String::new();
    for c in name.trim().trim_end_matches([':', '…', '.']).chars() {
        if c.is_ascii_uppercase() && !out.is_empty() && !out.ends_with(' ') {
            out.push(' ');
        }
        out.extend(if c == '_' { ' ' } else { c }.to_lowercase());
    }
    out
}

/// The drags across the sliders that show a command's numbers, from each slider's value to the new one
fn sliders(ctx: &Context, command: &str, params: &Value) -> Vec<Vec<Pos2>> {
    const NOT_SLIDERS: [&str; 8] = ["layer", "effect", "ts", "x", "y", "index", "tag", "dx"];
    // A layer's blending has its own field in the row, which other sliders share names with
    if command.starts_with("camera.") || command.starts_with("viewport.") || command == "layer.blend" {
        return Vec::new();
    }
    let Some(object) = params.as_object() else { return Vec::new() };
    let now = ctx.cumulative_pass_nr();
    object
        .iter()
        .filter(|(key, _)| !NOT_SLIDERS.contains(&key.as_str()))
        .filter_map(|(key, value)| {
            let target = value.as_f64()? as f32;
            let slider = ctx.data(|data| data.get_temp::<Slider>(slider_key(key)))?;
            if now.saturating_sub(slider.pass) > 2 {
                return None;
            }
            let (lo, hi) = (*slider.range.start(), *slider.range.end());
            // A share given as 0..1 where the slider counts in percent
            let target = if key.contains("opacity") && hi > 1.5 && target <= 1.0 { target * 100.0 } else { target };
            let at = |v: f32| {
                let t = if hi > lo { ((v - lo) / (hi - lo)).clamp(0.0, 1.0) } else { 0.0 };
                pos2(slider.track.start() + (slider.track.end() - slider.track.start()) * t, slider.y)
            };
            Some(vec![at(slider.value), at(target)])
        })
        .take(3)
        .collect()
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
