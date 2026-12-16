//! Where an agent's command works in this window, for the suite's agent pointer ([`craft_automation::pointer`]).

use craft_automation::pointer::{Stop, Work, aim, now_at};
use egui::{Context, Id, Pos2, Rect, pos2, vec2};
use serde_json::Value;
use texturecraft_engine::core::LayerId;
use texturecraft_engine::geom::glam::{Vec2, Vec3};
use texturecraft_engine::{StackTarget, Tool};

use crate::TextureCraftApp;
use crate::i18n::{tr, trf};
use crate::nav_buttons::{NavButton, NavView};

/// How much nearer than the pointer's place the model may be before the place counts as hidden, as a share of its distance
const HIDDEN_SLACK: f32 = 0.02;

/// How near a place the pointer must be for its click there to open what its next place needs, in points
const ARRIVED: f32 = 6.0;

/// How far a turn of the view drags across it, in points a degree, and the most of the view's size it drags
const DRAG_PER_DEGREE: f32 = 3.0;
const DRAG_REACH: f32 = 0.35;

/// Where a swatch is looked for under its section's tab while the section is still scrolled away
const BELOW_TAB: f32 = 90.0;

/// The most rows a command on several layers visits
const MOST_ROWS: usize = 4;

/// How far in from the canvas corner the pointer rests (the shared pointer's resting place), for commands with no place on screen
const REST_INSET: egui::Vec2 = vec2(76.0, 48.0);

/// The view commands that change what the 3D view shows, which its view-mode picker sets
const VIEW_MODES: [&str; 6] =
    ["viewport.view", "viewport.displayMaterial", "viewport.nextChannel", "viewport.previousChannel", "viewport.nextMeshMap", "viewport.previousMeshMap"];

/// The camera commands its camera picker shows the result of
const CAMERA_PICKS: [&str; 7] = ["camera.select", "camera.add", "camera.remove", "camera.rename", "camera.next", "camera.previous", "camera.set"];

/// What a click of the pointer opens, so its next place shows
enum Opens {
    /// A layer's effects (in its mask with `true`), as the disclosure on its thumbnail opens them
    Effects(LayerId, bool),
    /// A section of the Properties panel, as its tab scrolls to it
    Section(String),
}

/// Tells the agent pointer where the command it shows works now
pub(crate) fn point(app: &mut TextureCraftApp, ctx: &Context) {
    // Read before `aim`: it holds the pointer while it asks
    let at = now_at(ctx).0;
    let mut opens = None;
    let shown: &TextureCraftApp = app;
    aim(ctx, |command, params, ran| Some(if ran { after(shown, ctx, command, params) } else { before(shown, ctx, command, params, at, &mut opens) }));
    match opens {
        Some(Opens::Effects(layer, in_mask)) => app.layer_panel.expanded_effects = Some((layer, in_mask)),
        Some(Opens::Section(title)) => crate::property_sheet::ask_jump(ctx, &title),
        None => {}
    }
}

/// What every command's work has: its name, the app's accent and the canvas; nothing settles in the 3D or 2D view, where the model shows the change itself
fn base(app: &TextureCraftApp, ctx: &Context, command: &str, params: &Value) -> Work {
    let accent = Some(crate::theme::Tokens::get(ctx).viewport_accent);
    Work { label: label(app, command, params), accent, canvas: Some(app.viewport_rect), still: vec![app.viewport_rect], ..Work::default() }
}

fn anchor() -> Id {
    Id::new("agent pointer anchor")
}

/// Once the command ran: what it changed lights up and the pointer goes to it, or rests on the paint it left
fn after(app: &TextureCraftApp, ctx: &Context, command: &str, params: &Value) -> Work {
    let mut work = base(app, ctx, command, params);
    ctx.data_mut(|data| data.remove::<bool>(opens_key(command, params)));
    // After a slider drag the pointer stays on the slider
    if sliders(ctx, command, params).is_empty() {
        work.changed = changed(app, ctx, command, params);
    }
    // The pointer rests on the paint it left: it follows the model as the view turns
    let place = ctx.data(|data| data.get_temp::<Vec3>(anchor()));
    if let Some((at, hidden)) = place.and_then(|place| on_screen(app, place)) {
        (work.rests_at, work.behind) = (Some(at), hidden);
    }
    work
}

/// Before the command runs: the button that starts it, then the control or place it changes
fn before(app: &TextureCraftApp, ctx: &Context, command: &str, params: &Value, at: Option<Pos2>, opens: &mut Option<Opens>) -> Work {
    let mut work = base(app, ctx, command, params);
    ctx.data_mut(|data| data.remove_temp::<Vec3>(anchor()));
    let view = app.viewport_rect;
    let arrived = |rect: Rect| at.is_some_and(|at| rect.expand(ARRIVED).contains(at));
    let mut stops = Vec::new();

    if command == "tool.material" || command.starts_with("swatch.") {
        // The brush's colour, and the swatches taken from it, are its swatch in the Material section of Properties
        let title = tr("Material");
        let tab = spot(ctx, &format!("section_tab_{title}"));
        let swatch = swatch(ctx, params);
        if let Some(tab) = tab {
            stops.push(Stop::Click(tab.center()));
            if swatch.is_none() && arrived(tab) {
                *opens = Some(Opens::Section(title.to_owned()));
            }
        }
        stops.push(Stop::Click(match (swatch, tab) {
            (Some(swatch), _) => swatch.center(),
            (None, Some(tab)) => tab.center() + vec2(0.0, BELOW_TAB),
            // Not on screen: a quiet place, never another control
            (None, None) => rest(view),
        }));
    } else if VIEW_MODES.contains(&command) {
        stops.push(Stop::Click(spot(ctx, "v3d_mode").map_or(view.center(), |picker| picker.center())));
    } else if command.starts_with("camera.") || command.starts_with("viewport.") {
        view_stops(app, ctx, command, params, &mut stops);
    } else if command.starts_with("textureSet.") {
        let ts = params.get("ts").and_then(Value::as_u64).map_or(app.session.ts(), |ts| ts as usize);
        stops.push(set_stop(app, ctx, ts).unwrap_or(Stop::Click(rest(view))));
    } else if ["layer.", "effect.", "mask.", "material.apply"].iter().any(|group| command.starts_with(group)) {
        layer_stops(app, ctx, command, params, &arrived, opens, &mut stops);
        // Its row is folded away in a closed folder: a quiet place, never another control found by a like name
        if stops.is_empty() {
            stops.push(Stop::Click(rest(view)));
        }
    } else if command.starts_with("tool.") {
        tool_stops(app, ctx, command, params, &mut stops);
    }
    // Anything else: the shared pointer finds the command's own button by its name
    work.stops = stops;
    work
}

/// Commands on the 3D view: its pickers, its buttons, a drag across it or the place they name
fn view_stops(app: &TextureCraftApp, ctx: &Context, command: &str, params: &Value, stops: &mut Vec<Stop>) {
    let view = app.viewport_rect;
    let nav = |button: NavButton| if app.ui.nav_buttons { crate::nav_buttons::button_rect(view, NavView::Scene, button) } else { None };
    let named = (params.get("x").is_some() && params.get("y").is_some()).then(|| stroke_points(app, params)).and_then(|points| points.first().copied());
    match command {
        "camera.orbit" | "camera.snapRotate" => {
            // A turn of the view is a drag across it
            let turn = |key: &str| params.get(key).and_then(Value::as_f64).unwrap_or(0.0) as f32;
            let (wide, high) = (view.width() * DRAG_REACH, view.height() * DRAG_REACH);
            let reach = vec2((turn("dx") * DRAG_PER_DEGREE).clamp(-wide, wide), (turn("dy") * DRAG_PER_DEGREE).clamp(-high, high));
            let from = view.center() - reach * 0.5;
            stops.push(Stop::Drag(vec![from, from + reach]));
        }
        "viewport.frame" | "viewport.frameSelection" => {
            if let Some(zoom) = nav(NavButton::Zoom) {
                stops.push(Stop::Click(zoom.center()));
            }
            stops.push(Stop::Click(view.center()));
        }
        _ if CAMERA_PICKS.contains(&command) || command.starts_with("camera.view") => {
            if let Some(picker) = spot(ctx, "v3d_cam") {
                stops.push(Stop::Click(picker.center()));
            }
            stops.push(Stop::Click(view.center()));
        }
        _ => stops.push(Stop::Click(named.map_or(view.center(), |point| screen(view, point)))),
    }
}

/// Tools: their button, the sliders their numbers drag, and the strokes and clicks they make on the model
fn tool_stops(app: &TextureCraftApp, ctx: &Context, command: &str, params: &Value, stops: &mut Vec<Stop>) {
    let drags = sliders(ctx, command, params);
    // The brush's settings are its sliders: no button named "Brush" stands for them
    if !(command == "tool.brush" && !drags.is_empty()) {
        stops.push(Stop::Control(String::new()));
    }
    stops.extend(drags.into_iter().map(Stop::Drag));
    if matches!(command, "tool.stroke" | "tool.click") {
        let view = app.viewport_rect;
        let path = stroke_points(app, params);
        if let Some(hit) = path.iter().rev().find_map(|point| app.session.pick(*point, app.session.viewport)) {
            ctx.data_mut(|data| data.insert_temp(anchor(), hit.pos));
        }
        stops.push(Stop::Trace(path.into_iter().map(|point| screen(view, point)).collect()));
    }
}

/// Commands on layers, effects and masks: the row they work on, the toolbar button that starts them, the control they change
fn layer_stops(
    app: &TextureCraftApp,
    ctx: &Context,
    command: &str,
    params: &Value,
    arrived: &dyn Fn(Rect) -> bool,
    opens: &mut Option<Opens>,
    stops: &mut Vec<Stop>,
) {
    let project = &app.session.doc.project;
    let named = ids(params);
    let selected = app.session.selected_layer_id();
    let layer = named.first().copied().or(selected);
    let row = |id: LayerId| row_part(ctx, id, Part::Row);
    let click = |rect: Rect| Stop::Click(rect.center());

    // An effect's own row: its layer's effects are opened first when they are folded
    let effect = if command.starts_with("effect.") && !command.starts_with("effect.add") { id(params, "effect").or(selected_effect(app)) } else { None };
    if let Some(effect) = effect {
        let owner = project.effect(effect).map(|(owner, _)| owner);
        let in_mask = owner.and_then(|owner| project.layers.get(&owner)).is_some_and(|layer| !layer.content_effects.iter().any(|found| found.id == effect));
        let folded = row(effect).is_none();
        if opens_effects(ctx, command, params, folded)
            && let Some(owner) = owner
            && let Some(disclosure) = row_part(ctx, owner, if in_mask { Part::Mask } else { Part::Thumb }).or_else(|| row(owner))
        {
            stops.push(click(disclosure));
            let opened = app.session.selected_layer() == Some(owner) && crate::dock::targets_content(app) != in_mask;
            if folded && opened && arrived(disclosure) {
                *opens = Some(Opens::Effects(owner, in_mask));
            }
        }
        if let Some(rect) = part(app, ctx, command, params) {
            stops.push(click(rect));
        }
        stops.extend(sliders(ctx, command, params).into_iter().map(Stop::Drag));
        return;
    }

    // What a toolbar button adds goes on the selected layer: another layer is picked first
    if let Some(button) = toolbar(command) {
        if command == "layer.remove" {
            // What is removed is shown first, then the button that removes it
            let removed = if named.is_empty() { selected.into_iter().collect() } else { named };
            stops.extend(removed.into_iter().filter_map(row).take(MOST_ROWS).map(click));
        } else if let Some(layer) = named.first().copied().filter(|layer| Some(*layer) != selected)
            && let Some(rect) = row(layer)
        {
            stops.push(click(rect));
        }
        stops.push(Stop::Control(tr(button).to_owned()));
        return;
    }

    let from = layer.and_then(row);
    match command {
        "layer.move" => {
            // A move is a drag of the row from its place to where it goes
            if let Some(from) = from {
                let to = layer.and_then(|layer| move_to(app, ctx, params, layer, from));
                stops.push(to.map_or(click(from), |to| Stop::Drag(vec![from.center(), to])));
            }
        }
        "layer.instance" => {
            stops.extend(from.map(click));
            if let Some(ts) = params.get("ts").and_then(Value::as_u64) {
                stops.extend(set_stop(app, ctx, ts as usize));
            }
        }
        "layer.instantiateAll" => {
            stops.extend(from.map(click));
            let others = (0..project.texture_sets.len()).filter(|ts| *ts != app.session.ts());
            stops.extend(others.take(MOST_ROWS).filter_map(|ts| set_stop(app, ctx, ts)));
        }
        "layer.rename" => {
            // A rename sweeps across the name, as typing would
            if let Some(name) = part(app, ctx, command, params) {
                let y = name.center().y;
                let (left, right) = (name.left() + 4.0, (name.right() - 4.0).max(name.left() + 4.0));
                stops.push(if right - left > 8.0 { Stop::Drag(vec![pos2(left, y), pos2(right, y)]) } else { click(name) });
            }
        }
        _ => {
            if creates(command) {
                // Commands with no button of their own: the shared pointer finds one by name when there is one
                stops.push(Stop::Control(String::new()));
            }
            stops.extend(part(app, ctx, command, params).map(click));
            stops.extend(sliders(ctx, command, params).into_iter().map(Stop::Drag));
        }
    }
}

/// Whether a command's effect row must be opened first: decided once per command, so the pointer's places keep their count
fn opens_effects(ctx: &Context, command: &str, params: &Value, folded: bool) -> bool {
    let key = opens_key(command, params);
    let kept = ctx.data(|data| data.get_temp::<bool>(key));
    kept.unwrap_or_else(|| {
        ctx.data_mut(|data| data.insert_temp(key, folded));
        folded
    })
}

fn opens_key(command: &str, params: &Value) -> Id {
    Id::new(("agent pointer opens effects", command, params.to_string()))
}

/// The toolbar button of the Layers panel that starts a command
fn toolbar(command: &str) -> Option<&'static str> {
    Some(match command {
        "layer.add.paint" => "Add paint layer",
        "layer.add.fill" => "Add fill layer",
        "layer.add.group" => "Add folder",
        "material.apply" => "Add smart material",
        "layer.remove" => "Remove layer",
        _ if command.starts_with("effect.add") => "Add effect",
        _ if command.starts_with("mask.add") || command == "mask.smart.apply" => "Add mask",
        _ => return None,
    })
}

/// Commands that make a new layer, effect or mask, which is selected once they ran
fn creates(command: &str) -> bool {
    ["layer.add", "effect.add", "mask.add"].iter().any(|group| command.starts_with(group))
        || matches!(
            command,
            "layer.duplicate"
                | "layer.paste"
                | "layer.pasteInstance"
                | "layer.group"
                | "effect.duplicate"
                | "effect.paste"
                | "material.apply"
                | "mask.smart.apply"
                | "mask.paste"
        )
}

/// What lights up once a command ran
fn changed(app: &TextureCraftApp, ctx: &Context, command: &str, params: &Value) -> Vec<Rect> {
    let project = &app.session.doc.project;
    let found: Vec<Option<Rect>> = match command {
        _ if command == "tool.material" || command.starts_with("swatch.") => vec![swatch(ctx, params)],
        _ if VIEW_MODES.contains(&command) => vec![spot(ctx, "v3d_mode")],
        _ if CAMERA_PICKS.contains(&command) => vec![spot(ctx, "v3d_cam")],
        _ if command.starts_with("textureSet.") => {
            vec![spot(ctx, &format!("texture_set_{}", params.get("ts").and_then(Value::as_u64).map_or(app.session.ts(), |ts| ts as usize)))]
        }
        "layer.instance" => match params.get("ts").and_then(Value::as_u64).map(|ts| ts as usize).filter(|ts| *ts != app.session.ts()) {
            Some(ts) => vec![spot(ctx, &format!("texture_set_{ts}"))],
            None => vec![app.session.selected_layer_id().and_then(|layer| row_part(ctx, layer, Part::Row))],
        },
        "layer.instantiateAll" => {
            (0..project.texture_sets.len()).filter(|ts| *ts != app.session.ts()).map(|ts| spot(ctx, &format!("texture_set_{ts}"))).collect()
        }
        "layer.remove" => Vec::new(),
        _ if command.starts_with("tool.") || command.starts_with("camera.") || command.starts_with("viewport.") => Vec::new(),
        _ if creates(command) => vec![created(app, ctx, command, params)],
        _ => vec![part(app, ctx, command, params)],
    };
    found.into_iter().flatten().collect()
}

/// The new layer's row, effect's row or mask's thumbnail, which the command selected
fn created(app: &TextureCraftApp, ctx: &Context, command: &str, params: &Value) -> Option<Rect> {
    let layer = ids(params).first().copied().or(app.session.selected_layer_id());
    if command.starts_with("mask.") {
        return layer.and_then(|layer| row_part(ctx, layer, Part::Mask));
    }
    if command.starts_with("effect.")
        && let Some(effect) = selected_effect(app)
    {
        let owner = app.session.doc.project.effect(effect).map(|(owner, _)| owner);
        return row_part(ctx, effect, Part::Row).or_else(|| owner.and_then(|owner| row_part(ctx, owner, Part::Row)));
    }
    app.session.selected_layer_id().and_then(|layer| row_part(ctx, layer, Part::Row))
}

/// Where a moved layer goes: above or into the layer it names, its steps up or down, or its place in the stack
fn move_to(app: &TextureCraftApp, ctx: &Context, params: &Value, layer: LayerId, from: Rect) -> Option<Pos2> {
    let x = from.center().x;
    let stack = &app.session.doc.project.texture_sets.get(app.session.ts())?.stack;
    if let Some(above) = params.get("above") {
        let Some(target) = above.as_u64().map(LayerId) else {
            // Above nothing: the bottom of the stack
            return stack.first().and_then(|bottom| row_part(ctx, *bottom, Part::Row)).map(|row| pos2(x, row.bottom()));
        };
        let row = row_part(ctx, target, Part::Row)?;
        let inside = params.get("inside").and_then(Value::as_bool).unwrap_or(false);
        return Some(pos2(x, if inside { row.center().y } else { row.top() }));
    }
    if let Some(delta) = params.get("delta").and_then(Value::as_i64) {
        // Up the stack is up the list
        return Some(pos2(x, from.center().y - delta as f32 * from.height()));
    }
    let index = params.get("index").and_then(Value::as_u64)? as usize;
    let target = stack.get(index.min(stack.len().saturating_sub(1))).copied().filter(|target| *target != layer)?;
    row_part(ctx, target, Part::Row).map(|row| pos2(x, row.center().y))
}

/// A texture set's row in the Texture Sets panel, or the control with its name
fn set_stop(app: &TextureCraftApp, ctx: &Context, ts: usize) -> Option<Stop> {
    spot(ctx, &format!("texture_set_{ts}"))
        .map(|row| Stop::Click(row.center()))
        .or_else(|| app.session.doc.project.texture_sets.get(ts).map(|set| Stop::Control(set.name.clone())))
}

/// The tool's colour swatch of the channel a command names
fn swatch(ctx: &Context, params: &Value) -> Option<Rect> {
    let channel = params.get("channel").and_then(Value::as_str).unwrap_or("baseColor");
    spot(ctx, &format!("tool_{channel}"))
}

/// Where the pointer rests in the canvas
fn rest(view: Rect) -> Pos2 {
    view.right_bottom() - REST_INSET
}

/// The layers a command names, one or a list
fn ids(params: &Value) -> Vec<LayerId> {
    let list = |value: &Value| value.as_array().map(|list| list.iter().filter_map(Value::as_u64).map(LayerId).collect::<Vec<_>>());
    params
        .get("layers")
        .and_then(list)
        .or_else(|| params.get("layer").and_then(|value| value.as_u64().map(|id| vec![LayerId(id)]).or_else(|| list(value))))
        .unwrap_or_default()
}

fn id(params: &Value, key: &str) -> Option<LayerId> {
    params.get(key).and_then(Value::as_u64).map(LayerId)
}

fn selected_effect(app: &TextureCraftApp) -> Option<LayerId> {
    match app.session.target {
        StackTarget::Effect(effect) => Some(effect),
        _ => None,
    }
}

/// A part of a row in the Layers panel
#[derive(Clone, Copy, Debug)]
pub(crate) enum Part {
    Row,
    Eye,
    Name,
    Mode,
    Opacity,
    /// The layer's mask thumbnail, or the empty slot that adds one
    Mask,
    /// The layer's content thumbnail, whose corner opens its effects
    Thumb,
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

/// The control a command changes in the Layers panel: the eye, the name, the blend mode, the opacity or the mask of the
/// row it names. An effect's command goes to the effect's row, or while it is folded to its own layer's row.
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
        _ if command.starts_with("mask.") => Part::Mask,
        _ => Part::Row,
    };
    if command.starts_with("effect.")
        && let Some(effect) = id(params, "effect").or(selected_effect(app))
    {
        let owner = app.session.doc.project.effect(effect).map(|(owner, _)| owner);
        return row_part(ctx, effect, which).or_else(|| row_part(ctx, effect, Part::Row)).or_else(|| owner.and_then(|owner| row_part(ctx, owner, Part::Row)));
    }
    let layer = ids(params).first().copied().or(app.session.selected_layer_id())?;
    row_part(ctx, layer, which).or_else(|| row_part(ctx, layer, Part::Row))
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

/// The labels of the sliders an `effect.set` key moves, where they differ from the key
fn aliases(key: &str) -> &'static [&'static str] {
    match key {
        "wearLevel" => &["Dirt Coverage", "Wear Coverage"],
        "wearContrast" => &["Dirt Definition", "Wear Definition"],
        "grungeAmount" => &["Pattern Influence"],
        "grungeScale" => &["Pattern Repeats"],
        "edgesMasking" => &["Keep Raised Edges Clean"],
        "edgesSmoothness" => &["Edge Falloff"],
        "aoMasking" => &["Keep Recesses Clean"],
        "curvatureWeight" => &["Convex Edge Influence"],
        "triplanarContrast" => &["Projection Blend Hardness"],
        _ => &[],
    }
}

/// The drags across the sliders that show a command's numbers, from each slider's value to the new one
fn sliders(ctx: &Context, command: &str, params: &Value) -> Vec<Vec<Pos2>> {
    const NOT_SLIDERS: [&str; 12] = ["layer", "layers", "effect", "ts", "x", "y", "index", "tag", "dx", "dy", "visible", "name"];
    // A layer's blending has its own field in the row, which other sliders share names with
    if command.starts_with("camera.") || command.starts_with("viewport.") || command == "layer.blend" {
        return Vec::new();
    }
    // So has an effect's
    let row_fields = command == "effect.set";
    let Some(object) = params.as_object() else { return Vec::new() };
    let now = ctx.cumulative_pass_nr();
    object
        .iter()
        .filter(|(key, _)| !NOT_SLIDERS.contains(&key.as_str()) && !(row_fields && matches!(key.as_str(), "opacity" | "mode" | "blend")))
        .filter_map(|(key, value)| {
            let target = value.as_f64()? as f32;
            let mut labels = vec![key.clone()];
            labels.extend(aliases(key).iter().map(|alias| tr(alias).to_owned()));
            let slider = labels
                .iter()
                .filter_map(|label| ctx.data(|data| data.get_temp::<Slider>(slider_key(label))))
                .find(|slider| now.saturating_sub(slider.pass) <= 2)?;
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

/// What the pointer's caption says: what the command does, to what, and to which value
fn label(app: &TextureCraftApp, command: &str, params: &Value) -> Option<String> {
    let project = &app.session.doc.project;
    let layer = ids(params).first().copied().or(app.session.selected_layer_id());
    let layer_name = layer.and_then(|layer| project.layers.get(&layer)).map(|layer| layer.name.clone()).unwrap_or_default();
    let set_name = |ts: usize| project.texture_sets.get(ts).map(|set| set.name.clone()).unwrap_or_default();
    let flag = |key: &str| params.get(key).and_then(Value::as_bool);
    let number = |key: &str| params.get(key).and_then(Value::as_f64);
    let text = |key: &str| params.get(key).and_then(Value::as_str);
    let spec = texturecraft_engine::commands::find(command).map(|spec| tr(spec.label).to_owned());
    let said = match command {
        "layer.visible" => match flag("visible") {
            Some(true) => Some(trf("Show {name}", &[("name", &layer_name)])),
            Some(false) => Some(trf("Hide {name}", &[("name", &layer_name)])),
            None => None,
        },
        "effect.set" => {
            let effect = id(params, "effect").or(selected_effect(app));
            let name = effect.and_then(|effect| project.effect(effect)).map(|(_, effect)| effect.name.clone()).unwrap_or_default();
            effect_label(params, &name)
        }
        "layer.rename" => text("name").map(|name| trf("Rename to {name}", &[("name", &name)])),
        "layer.blend" => match (number("opacity"), text("mode")) {
            (Some(opacity), _) => Some(trf("{name} opacity {value}%", &[("name", &layer_name), ("value", &((opacity * 100.0).round() as i64))])),
            (None, Some(mode)) => Some(trf("{name} blending: {mode}", &[("name", &layer_name), ("mode", &mode)])),
            _ => None,
        },
        "layer.select" => Some(trf("Select {name}", &[("name", &layer_name)])),
        "layer.duplicate" => Some(trf("Duplicate {name}", &[("name", &layer_name)])),
        "layer.remove" => match ids(params).len() {
            0 | 1 => Some(trf("Remove {name}", &[("name", &layer_name)])),
            count => Some(trf("Remove {count} layers", &[("count", &count)])),
        },
        "layer.move" => {
            let target = id(params, "above").and_then(|target| project.layers.get(&target)).map(|target| target.name.clone());
            Some(match (target, flag("inside").unwrap_or(false)) {
                (Some(target), true) => trf("Move {name} into {target}", &[("name", &layer_name), ("target", &target)]),
                (Some(target), false) => trf("Move {name} above {target}", &[("name", &layer_name), ("target", &target)]),
                (None, _) => trf("Move {name}", &[("name", &layer_name)]),
            })
        }
        "layer.instance" => {
            let ts = params.get("ts").and_then(Value::as_u64).map_or(app.session.ts(), |ts| ts as usize);
            Some(trf("Instance {name} into {set}", &[("name", &layer_name), ("set", &set_name(ts))]))
        }
        "layer.instantiateAll" => Some(trf("Instance {name} into every texture set", &[("name", &layer_name)])),
        "textureSet.select" => {
            let ts = params.get("ts").and_then(Value::as_u64).map_or(app.session.ts(), |ts| ts as usize);
            Some(trf("Texture set: {name}", &[("name", &set_name(ts))]))
        }
        "viewport.view" => text("mode").map(|mode| trf("View: {mode}", &[("mode", &mode)])),
        "tool.brush" => params
            .as_object()
            .and_then(|object| object.iter().find(|(_, value)| value.is_number()))
            .map(|(key, value)| trf("Brush {setting} {value}", &[("setting", &plain(key)), ("value", &shown(value))])),
        "tool.material" => text("color").map(|color| trf("Brush color {color}", &[("color", &color)])),
        "swatch.add" => text("color").map(|color| trf("Add swatch {color}", &[("color", &color)])),
        "tool.click" if app.session.tool.tool == Tool::ColorPicker => Some(tr("Pick color").to_owned()),
        "camera.orbit" => number("dx").map(|turn| trf("Orbit {turn}°", &[("turn", &(turn.round() as i64))])),
        // What a toolbar button adds, and the layer it adds it to or its name
        _ if toolbar(command).is_some() && command != "layer.remove" => {
            let to = text("name").map_or(layer_name, str::to_owned);
            spec.as_ref().filter(|_| !to.is_empty()).map(|spec| format!("{spec} · {to}"))
        }
        _ => None,
    };
    said.or(spec)
}

/// An effect's change in words: hidden or shown, renamed, or its first setting and value
fn effect_label(params: &Value, name: &str) -> Option<String> {
    if let Some(visible) = params.get("visible").and_then(Value::as_bool) {
        return Some(if visible { trf("Show {name}", &[("name", &name)]) } else { trf("Hide {name}", &[("name", &name)]) });
    }
    if let Some(new) = params.get("name").and_then(Value::as_str) {
        return Some(trf("Rename to {name}", &[("name", &new)]));
    }
    let (key, value) = params.as_object()?.iter().find(|(key, _)| key.as_str() != "effect")?;
    let setting = aliases(key).first().map_or_else(|| plain(key), |alias| tr(alias).to_owned());
    Some(trf("{name}: {setting} {value}", &[("name", &name), ("setting", &setting), ("value", &shown(value))]))
}

/// A parameter's value as the caption shows it: `0.3`, `30`, `on`
fn shown(value: &Value) -> String {
    match value {
        Value::Number(number) => number.as_f64().map_or_else(
            || number.to_string(),
            |v| {
                let fixed = format!("{v:.2}");
                if fixed.contains('.') { fixed.trim_end_matches('0').trim_end_matches('.').to_owned() } else { fixed }
            },
        ),
        Value::Bool(true) => tr("on").to_owned(),
        Value::Bool(false) => tr("off").to_owned(),
        Value::String(text) => text.clone(),
        _ => "…".to_owned(),
    }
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
