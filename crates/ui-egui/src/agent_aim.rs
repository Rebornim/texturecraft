//! Where an agent's command works in this window, for the suite's agent pointer ([`craft_automation::pointer`]).

use craft_automation::pointer::{Keys, Stop, Work, aim, forget, note, noted, now_at, run_count};
use egui::{Context, Id, Pos2, Rect, pos2, vec2};
use serde_json::{Value, json};
use texturecraft_engine::core::{Channel, EffectKind, LayerId, LayerKind};
use texturecraft_engine::geom::glam::{Vec2, Vec3};
use texturecraft_engine::{StackTarget, Tool};

use crate::TextureCraftApp;
use crate::i18n::{tr, trf};
use crate::nav_buttons::{NavButton, NavView};
use crate::projection_kind::ProjectionKind;

/// How much nearer than the pointer's place the model may be before the place counts as hidden, as a share of its distance
const HIDDEN_SLACK: f32 = 0.02;

/// How near a place the pointer must be for its click there to open what its next place needs, in points
const ARRIVED: f32 = 6.0;

/// How far a turn of the view drags across it, in points a degree, and the most of the view's size it drags
const DRAG_PER_DEGREE: f32 = 3.0;
const DRAG_REACH: f32 = 0.35;

/// How far a snap turn of the view drags across it, in points
const SNAP_DRAG: f32 = 120.0;

/// The most rows a command on several layers visits
const MOST_ROWS: usize = 4;

/// The most rows the pointer clicks to select the layers a command names, before it clicks the command's button once
const MOST_MARKED: usize = 12;

/// How many of a run of the same command the pointer acts out in full (the shared pointer's count): later ones hop
const FULL: usize = 2;

/// How far either side of the eye column the pointer may be while it sweeps down the eyes, in points
const EYE_REACH: f32 = 14.0;

/// The most the list scrolls on under the pointer in a frame, in points
const FOLLOW_STEP: f32 = 26.0;

/// The view commands that change what the 3D view shows, which its view-mode picker sets
const VIEW_MODES: [&str; 6] =
    ["viewport.view", "viewport.displayMaterial", "viewport.nextChannel", "viewport.previousChannel", "viewport.nextMeshMap", "viewport.previousMeshMap"];

/// The camera commands its camera picker shows the result of
const CAMERA_PICKS: [&str; 7] = ["camera.select", "camera.add", "camera.remove", "camera.rename", "camera.next", "camera.previous", "camera.set"];

/// Questions that change nothing: the shared pointer stays where it is and says it is only looking
const READS: [&str; 5] = ["layer.layersAt", "effect.histogram", "tool.state", "edit.history", "textureSet.parts"];

/// Commands the pointer shows by the keys of their shortcut, the pointer over the place they work on
const KEYED: [&str; 16] = [
    "edit.undo",
    "edit.redo",
    "viewport.frame",
    "viewport.nextChannel",
    "viewport.previousChannel",
    "viewport.nextMeshMap",
    "viewport.previousMeshMap",
    "viewport.displayMaterial",
    "viewport.quickMask.clear",
    "viewport.quickMask.invert",
    "viewport.quickMask.toggleEdit",
    "camera.orthographic",
    "camera.perspective",
    "tool.swapMaskValue",
    "tool.clone.relative",
    "tool.clone.absolute",
];

/// Commands that act on the point of the model they name
const ON_MODEL: [&str; 4] = ["layer.pickAt", "effect.colorSelection.pick", "effect.generator.pickPoint", "tool.cloneSource"];

/// What a click of the pointer opens, so its next place shows
enum Opens {
    /// A layer's effects (in its mask with `true`), as the disclosure on its thumbnail opens them
    Effects(LayerId, bool),
    /// A section of the Properties panel, as its tab scrolls to it
    Section(String),
}

/// What the window does for the pointer this frame, besides the places it names
#[derive(Default)]
struct Wish {
    opens: Option<Opens>,
    /// The layers the pointer has clicked so far, selected as it goes, as Ctrl+clicks would
    select: Option<Vec<LayerId>>,
    /// The row the Layers panel scrolls to the middle (or the top), once for the command (the key)
    scroll: Option<(LayerId, Id)>,
    top: bool,
    /// The list scrolls on under the pointer as it goes down the rows
    follow: bool,
    /// The work is not on screen yet: the pointer waits while the list scrolls to it
    coming: bool,
    /// Commands the window runs as the pointer's clicks would: a texture set or a layer picked
    run: Vec<(&'static str, Value)>,
    /// Folders opened as their carets would open them
    unfold: Vec<LayerId>,
    /// The key (or the click with a key) the shared pointer shows beside it
    keys: Option<Keys>,
    /// A popup the window opens, as a click on its button would, until the command ran
    popup: Option<String>,
    /// A submenu of the menu the pointer opened, open while it is on its button and after
    submenu: Option<String>,
    /// The channel the Layers panel shows, as a pick in its channel list would (none: the whole material)
    channel: Option<Option<Channel>>,
    /// The shelf's type tab, as a click on it would
    shelf_tab: Option<usize>,
}

/// Tells the agent pointer where the command it shows works now
pub(crate) fn point(app: &mut TextureCraftApp, ctx: &Context) {
    // Read before `aim`: it holds the pointer while it asks
    let at = now_at(ctx).0;
    let count = run_count(ctx);
    // What the pointer shows in the Layers panel holds only while it acts the command out: a menu it opened closes
    // with the click on its item, which runs the command
    ctx.data_mut(|data| {
        data.remove::<Vec<(LayerId, bool)>>(eyes_key());
        data.remove::<(String, Pos2)>(menu_key());
        data.remove::<String>(submenu_key());
    });
    let mut wish = Wish::default();
    let shown: &TextureCraftApp = app;
    let mut done: Option<(String, Value)> = None;
    aim(ctx, |command, params, ran| {
        if ran {
            done = Some((command.to_owned(), params.clone()));
        }
        Some(if ran { after(shown, ctx, command, params) } else { before(shown, ctx, command, params, at, count, &mut wish) })
    });
    // The popups the pointer opened close once the command it opened them for ran
    if done.is_some() {
        let held = ctx.data_mut(|data| data.remove_temp::<Vec<String>>(held_key())).unwrap_or_default();
        for name in held {
            ctx.data_mut(|data| data.insert_temp(popup_key(&name), false));
        }
    }
    if let Some((command, params)) = &done {
        show_new_effect(app, ctx, command, params);
    }
    if let Some(channel) = wish.channel {
        match channel {
            Some(channel) => (app.ui.layer_channel, app.ui.layer_material_view) = (channel, false),
            None => app.ui.layer_material_view = true,
        }
    }
    if let Some(tab) = wish.shelf_tab {
        app.ui.shelf_tab = tab;
    }
    match wish.opens {
        Some(Opens::Effects(layer, in_mask)) => app.layer_panel.expanded_effects = Some((layer, in_mask)),
        Some(Opens::Section(title)) => crate::property_sheet::ask_jump(ctx, &title),
        None => {}
    }
    if let Some((layer, key)) = wish.scroll
        && !ctx.data(|data| data.get_temp::<bool>(key).is_some())
    {
        ctx.data_mut(|data| {
            data.insert_temp(key, true);
            data.insert_temp(scroll_key(), (layer, wish.top));
        });
    }
    // Past the middle of the list, the list scrolls on so the pointer stays in view of the rows still to come
    if wish.follow
        && let (Some(list), Some(at)) = (spot(ctx, "layers_list"), at)
        && list.x_range().contains(at.x)
        && at.y > list.center().y + 2.0
    {
        let step = (at.y - list.center().y).min(FOLLOW_STEP);
        ctx.data_mut(|data| data.insert_temp(follow_key(), step));
    }
    if let Some(layers) = wish.select {
        let _ = app.run("layer.select", json!({"layers": layers.iter().map(|layer| layer.0).collect::<Vec<_>>()}));
    }
    for folder in wish.unfold {
        if let Some(LayerKind::Group { collapsed, .. }) = app.session.doc.project.layers.get_mut(&folder).map(|layer| &mut layer.kind) {
            *collapsed = false;
        }
    }
    for (command, params) in wish.run {
        let _ = app.run(command, params);
    }
    if let Some(name) = wish.popup {
        ctx.data_mut(|data| {
            data.insert_temp(popup_key(&name), true);
            let mut held = data.get_temp::<Vec<String>>(held_key()).unwrap_or_default();
            if !held.contains(&name) {
                held.push(name);
            }
            data.insert_temp(held_key(), held);
        });
    }
    if let Some(name) = wish.submenu {
        ctx.data_mut(|data| data.insert_temp(submenu_key(), name));
    }
}

/// Once a command that made an effect ran, its layer's effects open and the list scrolls to its row, once
fn show_new_effect(app: &mut TextureCraftApp, ctx: &Context, command: &str, params: &Value) {
    if !(command.starts_with("effect.add") || matches!(command, "effect.duplicate" | "effect.paste")) {
        return;
    }
    let Some(effect) = selected_effect(app) else { return };
    let key = Id::unique(("agent pointer new effect", command, params.to_string(), effect.0));
    if ctx.data(|data| data.get_temp::<bool>(key).is_some()) {
        return;
    }
    ctx.data_mut(|data| data.insert_temp(key, true));
    let project = &app.session.doc.project;
    let Some((owner, _)) = project.effect(effect) else { return };
    let in_mask = !project.layers.get(&owner).is_some_and(|layer| layer.content_effects.iter().any(|found| found.id == effect));
    let folders = closed_folders(app, owner);
    for folder in folders {
        if let Some(LayerKind::Group { collapsed, .. }) = app.session.doc.project.layers.get_mut(&folder).map(|layer| &mut layer.kind) {
            *collapsed = false;
        }
    }
    app.layer_panel.expanded_effects = Some((owner, in_mask));
    ctx.data_mut(|data| data.insert_temp(scroll_key(), (effect, false)));
}

/// Whether the agent pointer opens popup `name` this frame (its button clicked: true) or closes it (the command it
/// opened it for ran: false), asked once
pub(crate) fn popup_wish(ctx: &Context, name: &str) -> Option<bool> {
    ctx.data_mut(|data| {
        let asked = data.get_temp::<bool>(popup_key(name));
        data.remove::<bool>(popup_key(name));
        asked
    })
}

/// Opens or closes the egui popup `popup` as the agent pointer's clicks on its button would (see [`popup_wish`])
pub(crate) fn steer_popup(ctx: &Context, name: &str, popup: Id) {
    match popup_wish(ctx, name) {
        Some(true) if !egui::Popup::is_id_open(ctx, popup) => egui::Popup::open_id(ctx, popup),
        Some(false) if egui::Popup::is_id_open(ctx, popup) => egui::Popup::close_id(ctx, popup),
        _ => {}
    }
}

fn popup_key(name: &str) -> Id {
    Id::unique(("agent pointer popup", name))
}

/// The popups the pointer opened for the command it acts out, closed once it ran
fn held_key() -> Id {
    Id::unique("agent pointer held popups")
}

/// The submenu the pointer opened in the menu it opened, while it acts the command out
fn submenu_key() -> Id {
    Id::unique("agent pointer submenu")
}

/// Whether the agent pointer has opened the submenu `name` of the menu it opened
pub(crate) fn submenu_open(ctx: &Context, name: &str) -> bool {
    ctx.data(|data| data.get_temp::<String>(submenu_key())).is_some_and(|open| open == name)
}

/// A submenu's button: egui's own, which opens as it is hovered, or while the agent pointer opens it the same items in
/// a menu beside the button, open until the command ran
pub(crate) fn submenu(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    if submenu_open(ui.ctx(), label) {
        let button = egui::Button::new(label).right_text(egui::containers::menu::SubMenuButton::arrow_atom(None));
        let response = ui.add(button);
        drawn_spot(ui, &format!("menu {label}"), response.rect);
        egui::Popup::menu(&response).id(response.id.with("agent submenu")).open(true).align(egui::RectAlign::RIGHT_START).show(add);
    } else {
        let response = ui.menu_button(label, add).response;
        drawn_spot(ui, &format!("menu {label}"), response.rect);
    }
}

/// What every command's work has: its name, the app's accent and the canvas. The shared pointer keeps the name said
/// before the command ran, so what it removed or renamed is still named once it ran.
fn base(app: &TextureCraftApp, ctx: &Context, command: &str, params: &Value) -> Work {
    let accent = Some(crate::theme::Tokens::get(ctx).viewport_accent);
    Work { label: said(app, command, params), accent, canvas: Some(app.viewport_rect), looking: READS.contains(&command), ..Work::default() }
}

/// The most the pointer waits for what a command changed to show before it goes nowhere instead, in seconds
const LATE: f64 = 0.7;

/// Whether what a command changed showed in time
#[derive(Clone, Copy, Debug, PartialEq)]
enum Late {
    Waiting,
    Found,
    GaveUp,
}

fn late_key() -> Id {
    Id::unique("agent pointer late")
}

fn anchor() -> Id {
    Id::unique("agent pointer anchor")
}

/// Once the command ran: what it changed lights up and the pointer goes to it, or rests on the paint it left
fn after(app: &TextureCraftApp, ctx: &Context, command: &str, params: &Value) -> Work {
    let mut work = base(app, ctx, command, params);
    ctx.data_mut(|data| {
        data.remove::<bool>(opens_key(command, params));
        data.remove::<f32>(progress_key(command, params));
        data.remove::<(String, Pos2)>(progress_key(command, params));
        data.remove::<(usize, Vec<String>)>(once_key(command, params));
        data.remove::<Vec<(String, bool)>>(decide_key(command, params));
    });
    // A question changed nothing: the pointer stays
    if READS.contains(&command) {
        return work;
    }
    // After a slider drag the pointer stays on the slider
    if sliders(ctx, command, params).is_empty() {
        work.changed = changed(app, ctx, command, params);
    }
    // What changed comes promptly or not at all: a row that shows only later is not gone to late
    let now = ctx.input(|input| input.time);
    let said = format!("{command} {params}");
    let (since, state) = match ctx.data(|data| data.get_temp::<(String, f64, Late)>(late_key())) {
        Some((kept, since, state)) if kept == said => (since, state),
        _ => (now, Late::Waiting),
    };
    let state = match state {
        Late::Waiting if !work.changed.is_empty() => Late::Found,
        Late::Waiting if now - since > LATE => Late::GaveUp,
        other => other,
    };
    if state == Late::GaveUp {
        work.changed.clear();
    }
    ctx.data_mut(|data| data.insert_temp(late_key(), (said, since, state)));
    // The pointer rests on the paint it left: it follows the model as the view turns
    let place = ctx.data(|data| data.get_temp::<Vec3>(anchor()));
    if let Some((at, hidden)) = place.and_then(|place| on_screen(app, place)) {
        (work.rests_at, work.behind) = (Some(at), hidden);
    }
    work
}

/// Before the command runs: the button that starts it, then the control or place it changes
fn before(app: &TextureCraftApp, ctx: &Context, command: &str, params: &Value, at: Option<Pos2>, count: usize, wish: &mut Wish) -> Work {
    let mut work = base(app, ctx, command, params);
    ctx.data_mut(|data| {
        data.remove_temp::<Vec3>(anchor());
        data.remove::<(String, f64, Late)>(late_key());
    });
    let doing = Doing { command, params, at, count };
    let arrived = |rect: Rect| doing.arrived(rect);
    let mut stops = Vec::new();
    wish.keys = shortcut(app, command, params).map(Keys::new);

    if READS.contains(&command) {
        // A question changes nothing: the shared pointer stays where it is
    } else if command.starts_with("edit.") {
        // Undo and redo are their keys, pressed where the pointer is
        stops.push(Stop::Stay);
    } else if command.starts_with("swatch.") {
        swatch_stops(ctx, &doing, wish, &mut stops);
    } else if command == "tool.material" && (params.get("channel").is_some() || params.get("color").is_some()) {
        brush_material_stops(ctx, &doing, wish, &mut stops);
    } else if command == "brush.preset.apply" {
        preset_stops(ctx, &doing, &arrived, wish, &mut stops);
    } else if command == "view.solo" {
        solo_stops(app, ctx, &doing, wish, &mut stops);
    } else if let Some(items) = viewport_menu_items(app, command, params) {
        menubar_route(ctx, &doing, "Viewport", items, wish, &mut stops);
    } else if let Some(item) = camera_pick(app, command, params) {
        popup_route(ctx, &doing, spot(ctx, "v3d_cam"), "v3d_cam", &[format!("menu {item}")], wish, &mut stops);
    } else if VIEW_MODES.contains(&command) {
        stops.push(spot(ctx, "v3d_mode").map_or_else(|| Stop::Missing("the view mode picker".to_owned()), |picker| Stop::Click(picker.center())));
    } else if ON_MODEL.contains(&command) {
        model_stops(app, params, &mut stops);
    } else if command.starts_with("camera.") || command.starts_with("viewport.") {
        view_stops(app, ctx, command, params, &mut stops);
    } else if command.starts_with("textureSet.") {
        set_stops(app, ctx, &doing, wish, &mut stops);
    } else if command.starts_with("folder.") {
        folder_stops(app, ctx, &doing, wish, &mut stops);
    } else if ["layer.", "effect.", "mask.", "material.apply"].iter().any(|group| command.starts_with(group)) {
        layer_stops(app, ctx, &doing, &arrived, wish, &mut stops);
        // Its row is folded away in a closed folder: nowhere, never another control found by a like name or an empty place
        if stops.is_empty() {
            stops.push(nowhere());
        }
    } else if command.starts_with("tool.") {
        tool_stops(app, ctx, command, params, &mut stops);
    }
    // Anything else: the shared pointer finds the command's own button by its name
    work.stops = stops;
    work.coming = wish.coming;
    work.keys = wish.keys.clone();
    work
}

/// The command being acted out: its id, its parameters, where the pointer is and which of a run it is
struct Doing<'a> {
    command: &'a str,
    params: &'a Value,
    at: Option<Pos2>,
    count: usize,
}

impl Doing<'_> {
    /// Whether the pointer is on `rect` now
    fn arrived(&self, rect: Rect) -> bool {
        self.at.is_some_and(|at| rect.expand(ARRIVED).contains(at))
    }
}

/// The place is not on screen: the shared pointer stays where it is, presses nothing and counts it as missed
fn nowhere() -> Stop {
    Stop::Missing(String::new())
}

/// The keys the pointer shows for a command: its shortcut, or the key held while clicking
fn shortcut(app: &TextureCraftApp, command: &str, params: &Value) -> Option<String> {
    let flag = |key: &str| params.get(key).and_then(Value::as_bool).unwrap_or(false);
    let keys = match command {
        "layer.select" if flag("all") => "Ctrl+A".to_owned(),
        "layer.select" if flag("toggle") => "Ctrl + click".to_owned(),
        "layer.select" if flag("range") => "Shift + click".to_owned(),
        "layer.pickAt" => "R + click".to_owned(),
        "tool.cloneSource" if params.get("x").is_some() => "V + click".to_owned(),
        "view.solo" => "Alt + click".to_owned(),
        "camera.snapRotate.left" | "camera.snapRotate.right" | "camera.snapRotate.up" | "camera.snapRotate.down" => "Alt+Shift + drag".to_owned(),
        _ if KEYED.contains(&command) || command.starts_with("camera.bookmark") => app.bindings.hint(command)?.into_owned(),
        _ => return None,
    };
    keys.is_ascii().then_some(keys)
}

/// What a command already did for the pointer, once per command (and per one of a run of it)
fn once_key(command: &str, params: &Value) -> Id {
    Id::unique(("agent pointer once", command, params.to_string()))
}

/// True the first time `what` is asked while the pointer acts out this command
fn once(ctx: &Context, doing: &Doing, what: &str) -> bool {
    let key = once_key(doing.command, doing.params);
    let mut done = ctx.data(|data| data.get_temp::<(usize, Vec<String>)>(key)).unwrap_or_default();
    if done.0 != doing.count {
        done = (doing.count, Vec::new());
    }
    if done.1.iter().any(|did| did == what) {
        return false;
    }
    done.1.push(what.to_owned());
    ctx.data_mut(|data| data.insert_temp(key, done));
    true
}

/// Whether `what` was done for this command already
fn did(ctx: &Context, doing: &Doing, what: &str) -> bool {
    let done = ctx.data(|data| data.get_temp::<(usize, Vec<String>)>(once_key(doing.command, doing.params)));
    done.is_some_and(|(count, done)| count == doing.count && done.iter().any(|did| did == what))
}

/// The items of the Viewport menu that do a command, its Camera submenu first where the item is in it
fn viewport_menu_items(app: &TextureCraftApp, command: &str, params: &Value) -> Option<Vec<String>> {
    let camera = |label: &str| Some(vec![tr("Camera").to_owned(), tr(label).to_owned()]);
    let view = match command {
        "camera.view" => params.get("view").and_then(Value::as_str).map(|view| format!("camera.view.{view}")),
        _ if command.starts_with("camera.view.") => Some(command.to_owned()),
        _ => None,
    };
    if let Some(view) = view {
        return crate::menus::CAMERA_VIEWS.iter().find(|(_, id)| *id == view).and_then(|(label, _)| camera(label));
    }
    let free = match command {
        "camera.rotation" => params.get("mode").and_then(Value::as_str).map(|mode| mode == "free"),
        "camera.rotation.free" => Some(true),
        "camera.rotation.constrained" => Some(false),
        _ => None,
    };
    if let Some(free) = free {
        return camera(if free { "Free rotation" } else { "Constrained rotation" });
    }
    if let Some(number) = command.strip_prefix("camera.bookmark").and_then(|number| number.parse::<usize>().ok()) {
        return (number <= app.session.doc.project.cameras.len()).then(|| vec![tr("Camera").to_owned(), trf("Go to camera {number}", &[("number", &number)])]);
    }
    let plain = |label: &str| Some(vec![tr(label).to_owned()]);
    match command {
        "camera.perspective" => camera("Perspective"),
        "camera.orthographic" => camera("Orthographic"),
        "camera.next" => camera("Next camera"),
        "camera.previous" => camera("Previous camera"),
        "viewport.quickMask" => plain("Enable Quick Mask"),
        "viewport.quickMask.edit" | "viewport.quickMask.toggleEdit" => plain("Edit Quick Mask"),
        "viewport.quickMask.invert" => plain("Invert Quick Mask"),
        _ => None,
    }
}

/// The item of the 3D view's camera picker that does a command
fn camera_pick(app: &TextureCraftApp, command: &str, params: &Value) -> Option<String> {
    match command {
        "camera.select" => match params.get("index").and_then(Value::as_u64) {
            Some(index) => app.session.doc.project.cameras.get(index as usize).map(|camera| camera.name.clone()),
            None => Some(tr(texturecraft_engine::camera_cmds::DEFAULT_CAMERA).to_owned()),
        },
        "camera.add" => Some(tr("Save view as camera").to_owned()),
        _ => None,
    }
}

/// A menu of the menu bar: its name opens it as the pointer gets there, then each item is clicked in turn, a submenu
/// opening as the pointer gets to it. It closes once the command ran.
fn menubar_route(ctx: &Context, doing: &Doing, top: &str, items: Vec<String>, wish: &mut Wish, stops: &mut Vec<Stop>) {
    let name = format!("menubar {top}");
    let Some(button) = spot(ctx, &name) else {
        stops.push(Stop::Missing(format!("the {top} menu")));
        return;
    };
    stops.push(Stop::Click(button.center()));
    if doing.arrived(button) && once(ctx, doing, "open") {
        wish.popup = Some(name);
    }
    stops.extend(menu_items(ctx, doing, items.into_iter().map(Stop::Control).collect(), wish));
}

/// Commands on the 3D view: its pickers, its buttons, a drag across it or the place they name. A command with no
/// button goes over the view, where its keys work, without clicking it.
fn view_stops(app: &TextureCraftApp, ctx: &Context, command: &str, params: &Value, stops: &mut Vec<Stop>) {
    let view = app.viewport_rect;
    let nav = |button: NavButton| if app.ui.nav_buttons { crate::nav_buttons::button_rect(view, NavView::Scene, button) } else { None };
    let named = (params.get("x").is_some() && params.get("y").is_some()).then(|| stroke_points(app, params)).and_then(|points| points.first().copied());
    let snap = match command {
        "camera.snapRotate.left" => Some(vec2(-SNAP_DRAG, 0.0)),
        "camera.snapRotate.right" => Some(vec2(SNAP_DRAG, 0.0)),
        "camera.snapRotate.up" => Some(vec2(0.0, -SNAP_DRAG)),
        "camera.snapRotate.down" => Some(vec2(0.0, SNAP_DRAG)),
        _ => None,
    };
    match command {
        _ if snap.is_some() => {
            let reach = snap.unwrap_or_default();
            let from = view.center() - reach * 0.5;
            stops.push(Stop::Drag(vec![from, from + reach]));
        }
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
            stops.push(Stop::Hop(view.center()));
        }
        _ if CAMERA_PICKS.contains(&command) => {
            stops.push(spot(ctx, "v3d_cam").map_or_else(|| Stop::Missing("the camera picker".to_owned()), |picker| Stop::Click(picker.center())));
        }
        _ => stops.push(named.map_or_else(|| Stop::Hop(view.center()), |point| Stop::Click(screen(view, point)))),
    }
}

/// A command on a point of the model: a click on that point (with its key held, shown by the pointer)
fn model_stops(app: &TextureCraftApp, params: &Value, stops: &mut Vec<Stop>) {
    let view = app.viewport_rect;
    match stroke_points(app, params).first() {
        Some(point) if params.get("x").is_some() => stops.push(Stop::Click(screen(view, *point))),
        _ => stops.push(nowhere()),
    }
}

/// Tools: their button, the options they have in the tool bar, the sliders their numbers drag, and the strokes and
/// clicks they make on the model or in the 2D view
fn tool_stops(app: &TextureCraftApp, ctx: &Context, command: &str, params: &Value, stops: &mut Vec<Stop>) {
    let view = app.viewport_rect;
    let text = |key: &str| params.get(key).and_then(Value::as_str);
    match command {
        "tool.select" => {
            // The tool's own button in the tool bar
            let tool = text("tool").and_then(Tool::parse);
            stops.push(tool.map_or_else(nowhere, |tool| Stop::Control(tr(tool.label()).to_owned())));
            return;
        }
        "tool.fillMode" => {
            stops.push(fill_mode_button(text("mode")).map_or_else(nowhere, |name| Stop::Control(tr(name).to_owned())));
            return;
        }
        "tool.fillSelection" => {
            let name = match text("hitTest") {
                Some("intersection") => Some("Intersection: fill polygons the rectangle touches"),
                Some("containedCenter") => Some("Contained center: fill polygons whose center is in the rectangle"),
                _ => None,
            };
            stops.push(name.map_or_else(nowhere, |name| Stop::Control(tr(name).to_owned())));
            return;
        }
        "tool.clone.relative" | "tool.clone.absolute" => {
            stops.push(Stop::Control(tr("Aligned").to_owned()));
            return;
        }
        "tool.swapMaskValue" => {
            stops.push(Stop::Hop(view.center()));
            return;
        }
        "tool.strokeUv" => {
            // The stroke goes in the 2D view, where its texture coordinates are
            let points: Vec<Pos2> = match uv_view(ctx) {
                Some(map) => params
                    .get("points")
                    .and_then(Value::as_array)
                    .map(|points| {
                        points.iter().filter_map(|point| Some(map.to_screen(point.get(0)?.as_f64()? as f32, point.get(1)?.as_f64()? as f32))).collect()
                    })
                    .unwrap_or_default(),
                None => Vec::new(),
            };
            stops.push(if points.is_empty() { nowhere() } else { Stop::Trace(points) });
            return;
        }
        "tool.path" if params.get("corners").is_some() && params.get("points").is_none() && params.get("uvPoints").is_none() => {
            // A corner is made at a point of the curve: the pointer goes to the first point whose corner changes
            let path = &app.session.tool.path;
            let flags = params.get("corners").and_then(Value::as_array).cloned().unwrap_or_default();
            let changed = (0..path.points.len()).find(|i| flags.get(*i).and_then(Value::as_bool).unwrap_or(false) != path.is_corner(*i));
            let at = changed.filter(|_| !path.uv).and_then(|i| path.points.get(i)).and_then(|point| on_screen(app, *point)).map(|(at, _)| at);
            stops.push(at.map_or_else(|| Stop::Missing(tr("the point of the path").to_owned()), Stop::Hop));
            return;
        }
        "tool.path" if params.get("points").is_some() => {
            // Each point of the curve is a click on the model
            let path = stroke_points(app, params);
            stops.push(Stop::Control(String::new()));
            stops.extend(path.into_iter().map(|point| Stop::Click(screen(view, point))));
            return;
        }
        _ => {}
    }
    let drags = sliders(ctx, command, params);
    // The brush's settings are its sliders: no button named "Brush" stands for them; a click with the colour picker is
    // on the model first, its result shows after
    let picking = command == "tool.click" && app.session.tool.tool == Tool::ColorPicker;
    if !(command == "tool.brush" && !drags.is_empty()) && !picking {
        stops.push(Stop::Control(String::new()));
    }
    stops.extend(drags.into_iter().map(Stop::Drag));
    let number = |key: &str| params.get(key).and_then(Value::as_f64).map(|value| value as f32);
    if command == "tool.click"
        && let (Some(x0), Some(y0), Some(x1), Some(y1)) = (number("x0"), number("y0"), number("x1"), number("y1"))
    {
        // A box fill is a box dragged from corner to corner
        let given = params.get("viewport").and_then(|size| Some(Vec2::new(size.get(0)?.as_f64()? as f32, size.get(1)?.as_f64()? as f32)));
        let scale = app.session.viewport / given.unwrap_or(app.session.viewport).max(Vec2::ONE);
        stops.push(Stop::Box(screen(view, Vec2::new(x0, y0) * scale), screen(view, Vec2::new(x1, y1) * scale)));
        return;
    }
    if matches!(command, "tool.stroke" | "tool.click") {
        let path = stroke_points(app, params);
        if let Some(hit) = path.iter().rev().find_map(|point| app.session.pick(*point, app.session.viewport)) {
            ctx.data_mut(|data| data.insert_temp(anchor(), hit.pos));
        }
        stops.push(Stop::Trace(path.into_iter().map(|point| screen(view, point)).collect()));
    }
}

/// The tool bar's button for a polygon fill mode
fn fill_mode_button(mode: Option<&str>) -> Option<&'static str> {
    Some(match mode? {
        "triangle" => "Triangle fill",
        "polygon" => "Polygon fill",
        "mesh" => "Mesh fill",
        "uvIsland" => "UV island fill",
        _ => return None,
    })
}

/// The brush's colour, value or channel in the Material section of Properties: its tab first while the control is
/// scrolled away (decided once), then its colour bar (the picker opens), its slider, or its channel pill
fn brush_material_stops(ctx: &Context, doing: &Doing, wish: &mut Wish, stops: &mut Vec<Stop>) {
    let params = doing.params;
    let channel = params.get("channel").and_then(Value::as_str).and_then(Channel::parse).unwrap_or(Channel::BaseColor);
    let label = tr(channel.label());
    let switched = params.get("solo").is_some() || params.get("enabled").is_some();
    let pill = format!("pill {}", tr(crate::fill_material_panel::pill_name(channel)));
    let bar = format!("color_bar {label}");
    let value = params.get("value").and_then(Value::as_f64).filter(|_| !switched);
    let shown = if switched {
        spot(ctx, &pill).is_some()
    } else if value.is_some() {
        slider_shown(ctx, label)
    } else {
        spot(ctx, &bar).is_some()
    };
    let title = tr("Material");
    let tab = spot(ctx, &format!("section_tab_{title}"));
    if decide(ctx, doing, "tab", tab.is_some() && !shown)
        && let Some(tab) = tab
    {
        stops.push(Stop::Click(tab.center()));
        if doing.arrived(tab) && once(ctx, doing, "jump") {
            wish.opens = Some(Opens::Section(title.to_owned()));
        }
    }
    if params.get("solo").and_then(Value::as_bool) == Some(true) {
        wish.keys = Some(Keys::brief(tr("Alt + click")));
    }
    if switched {
        stops.push(spot(ctx, &pill).map_or_else(|| Stop::Later(pill.clone()), |rect| Stop::Click(rect.center())));
    } else if let Some(value) = value {
        stops.push(if slider_shown(ctx, label) { slider_stop(ctx, label, value as f32) } else { Stop::Later(label.to_owned()) });
    } else {
        // The colour bar opens its picker as the pointer clicks it; the picker closes once the colour is set
        match spot(ctx, &bar) {
            Some(rect) => {
                stops.push(Stop::Click(rect.center()));
                if doing.arrived(rect) && once(ctx, doing, "picker") {
                    wish.popup = Some(bar);
                }
            }
            None => stops.push(Stop::Later(bar)),
        }
    }
}

/// Swatches are in the colour picker of the brush's base colour: its bar opens the picker, then its + adds the
/// colour, or a right-click on a swatch removes it
fn swatch_stops(ctx: &Context, doing: &Doing, wish: &mut Wish, stops: &mut Vec<Stop>) {
    let bar = format!("color_bar {}", tr(Channel::BaseColor.label()));
    let Some(button) = spot(ctx, &bar) else {
        stops.push(Stop::Missing(tr("the base color picker, which holds the swatches").to_owned()));
        return;
    };
    stops.push(Stop::Click(button.center()));
    if (doing.arrived(button) && once(ctx, doing, "picker")) || did(ctx, doing, "picker") {
        wish.popup = Some(bar);
    }
    match doing.command {
        "swatch.add" => stops.push(spot(ctx, "swatch_add").map_or_else(|| Stop::Later("the add swatch button".to_owned()), Stop::Press)),
        _ => {
            let index = doing.params.get("index").and_then(Value::as_u64).unwrap_or(0);
            let owner = format!("swatch {index}");
            match spot(ctx, &owner) {
                Some(chip) => menu_route(ctx, doing, &owner, chip, vec![Stop::Control(tr("Remove swatch").to_owned())], wish, stops),
                None => stops.extend([Stop::Later(owner.clone()), Stop::Later(tr("Remove swatch").to_owned())]),
            }
        }
    }
}

/// The Brush presets button, then the preset in the list it opens
fn preset_stops(ctx: &Context, doing: &Doing, arrived: &dyn Fn(Rect) -> bool, wish: &mut Wish, stops: &mut Vec<Stop>) {
    let Some(button) = spot(ctx, "brush_presets") else {
        stops.push(nowhere());
        return;
    };
    stops.push(Stop::Click(button.center()));
    if arrived(button) && once(ctx, doing, "presets") {
        wish.popup = Some("brush_presets".to_owned());
    }
    stops.push(preset_label(doing.params).map_or_else(nowhere, |label| Stop::Control(label.to_owned())));
}

/// A brush preset's name as its list shows it
fn preset_label(params: &Value) -> Option<&'static str> {
    let name = params.get("preset").and_then(Value::as_str)?;
    texturecraft_engine::paint::presets::find_preset(name).map(|preset| preset.label)
}

/// Solo is an Alt+click on the layer's eye; ending it is the same on the soloed layer
fn solo_stops(app: &TextureCraftApp, ctx: &Context, doing: &Doing, wish: &mut Wish, stops: &mut Vec<Stop>) {
    let layer = match doing.params.get("layer") {
        Some(Value::Null) => app.session.solo.as_ref().map(|solo| solo.layer),
        Some(value) => value.as_u64().map(LayerId),
        None => app.session.selected_layer(),
    };
    let Some(layer) = layer else {
        stops.push(nowhere());
        return;
    };
    if bring(app, ctx, doing, layer, wish, stops) {
        stops.push(row_part(ctx, layer, Part::Eye).map_or_else(nowhere, |eye| Stop::Click(eye.center())));
    }
}

/// Texture set commands: the set's row, its eye, the panel's buttons and menus, or the row's right-click menu
fn set_stops(app: &TextureCraftApp, ctx: &Context, doing: &Doing, wish: &mut Wish, stops: &mut Vec<Stop>) {
    let Doing { command, params, .. } = *doing;
    let ts = params.get("ts").and_then(Value::as_u64).map_or(app.session.ts(), |ts| ts as usize);
    let text = |key: &str| params.get(key).and_then(Value::as_str);
    let row_menu = |item: &str, wish: &mut Wish, stops: &mut Vec<Stop>| match spot(ctx, &format!("texture_set_{ts}")) {
        Some(row) => menu_route(ctx, doing, &format!("ts {ts}"), row, vec![Stop::Control(tr(item).to_owned())], wish, stops),
        None => stops.push(nowhere()),
    };
    match command {
        "textureSet.visible" => stops.push(spot(ctx, &format!("texture_set_eye_{ts}")).map_or_else(nowhere, |eye| Stop::Click(eye.center()))),
        "textureSet.visibility" if text("mode") == Some("solo") => {
            stops.extend(set_stop(app, ctx, ts).filter(|_| ts != app.session.ts()));
            stops.push(Stop::Control(tr("Show only the selected texture set").to_owned()));
        }
        "textureSet.visibility" => {
            let item = match text("mode") {
                Some("hideAll") => "Hide All",
                Some("invert") => "Invert Show/Hide",
                _ => "Show All",
            };
            let name = format!("menu button {}", tr("Show or hide texture sets"));
            popup_route(ctx, doing, spot(ctx, &name), &name, &[format!("menu {}", tr(item))], wish, stops);
        }
        "textureSet.rename" if params.get("reset").and_then(Value::as_bool) == Some(true) => row_menu("Reset Name to Original", wish, stops),
        "textureSet.rename" => row_menu("Edit Name", wish, stops),
        "textureSet.settings" if params.get("description").is_some() => row_menu("Edit Description", wish, stops),
        _ => stops.push(set_stop(app, ctx, ts).unwrap_or_else(nowhere)),
    }
}

/// A section of Properties: its tab first while what the command changes is out of view, decided once, which jumps
/// Properties to the section as the pointer gets there
fn section_first(ctx: &Context, doing: &Doing, title: &str, shown: bool, wish: &mut Wish, stops: &mut Vec<Stop>) {
    let tab = spot(ctx, &format!("section_tab_{title}"));
    if decide(ctx, doing, &format!("tab {title}"), tab.is_some() && !shown)
        && let Some(tab) = tab
    {
        stops.push(Stop::Click(tab.center()));
        if doing.arrived(tab) && once(ctx, doing, &format!("jump {title}")) {
            wish.opens = Some(Opens::Section(title.to_owned()));
        }
    }
}

/// A folder's settings: its row, then its Scale or Rotation, its seeds button or its reset, in Properties
fn folder_stops(app: &TextureCraftApp, ctx: &Context, doing: &Doing, wish: &mut Wish, stops: &mut Vec<Stop>) {
    let Doing { command, params, .. } = *doing;
    let Some(folder) = id(params, "layer").or(app.session.selected_layer()) else {
        stops.push(nowhere());
        return;
    };
    if !bring(app, ctx, doing, folder, wish, stops) {
        return;
    }
    // Its settings show in Properties once it is selected: selected first, while the pointer waits
    let row = row_part(ctx, folder, Part::Row);
    select_first(app, ctx, doing, (folder, row), json!("content"), StackTarget::Content, wish);
    stops.extend(row.map(|row| Stop::Click(row.center())));
    let number = |key: &str| params.get(key).and_then(Value::as_f64).map(|value| value as f32);
    match command {
        "folder.contents.set" => {
            // The Scale slider counts in doublings
            if let Some(scale) = number("scale") {
                stops.push(slider_stop(ctx, tr("Scale"), scale.max(1e-6).log2()));
            }
            if let Some(rotation) = number("rotation") {
                stops.push(slider_stop(ctx, tr("Rotation"), rotation));
            }
        }
        "folder.randomizeSeeds" => stops.push(Stop::Control(tr("Randomize seeds").to_owned())),
        "folder.contents.reset" => {
            let reset = format!("reset {}", tr("Contents"));
            section_first(ctx, doing, tr("Contents"), spot(ctx, &reset).is_some(), wish, stops);
            stops.push(spot(ctx, &reset).map_or_else(|| Stop::Later(tr("the Contents section's reset").to_owned()), Stop::Press));
        }
        _ => {}
    }
}

/// Whether the slider `label` is drawn now
fn slider_shown(ctx: &Context, label: &str) -> bool {
    let now = ctx.cumulative_pass_nr();
    ctx.data(|data| data.get_temp::<Slider>(slider_key(label))).is_some_and(|slider| now.saturating_sub(slider.pass) <= 2)
}

/// A choice made once for a command, so the pointer's places keep their count while what decided it changes
fn decide(ctx: &Context, doing: &Doing, what: &str, now: bool) -> bool {
    let key = decide_key(doing.command, doing.params);
    let mut kept = ctx.data(|data| data.get_temp::<Vec<(String, bool)>>(key)).unwrap_or_default();
    if let Some((_, decided)) = kept.iter().find(|(said, _)| said == what) {
        return *decided;
    }
    kept.push((what.to_owned(), now));
    ctx.data_mut(|data| data.insert_temp(key, kept));
    now
}

fn decide_key(command: &str, params: &Value) -> Id {
    Id::unique(("agent pointer decide", command, params.to_string()))
}

/// A drag of the slider `label` from its value to `target`, or a click on the control with that name while no such
/// slider is drawn
fn slider_stop(ctx: &Context, label: &str, target: f32) -> Stop {
    let now = ctx.cumulative_pass_nr();
    match ctx.data(|data| data.get_temp::<Slider>(slider_key(label))).filter(|slider| now.saturating_sub(slider.pass) <= 2) {
        Some(slider) => Stop::Drag(vec![slider_at(&slider, slider.value), slider_at(&slider, target)]),
        None => Stop::Control(label.to_owned()),
    }
}

fn slider_at(slider: &Slider, value: f32) -> Pos2 {
    let (lo, hi) = (*slider.range.start(), *slider.range.end());
    let t = if hi > lo { ((value - lo) / (hi - lo)).clamp(0.0, 1.0) } else { 0.0 };
    pos2(slider.track.start() + (slider.track.end() - slider.track.start()) * t, slider.y)
}

/// A layer, its mask or one of its effects selected as the pointer clicks `on` (its row or thumbnail), which shows its
/// settings in Properties; with nothing to click it is selected at once while the pointer waits
fn select_first(
    app: &TextureCraftApp,
    ctx: &Context,
    doing: &Doing,
    (layer, on): (LayerId, Option<Rect>),
    target: Value,
    wanted: StackTarget,
    wish: &mut Wish,
) {
    if app.session.selected_layer() == Some(layer) && app.session.target == wanted {
        return;
    }
    let now = on.is_none_or(|on| doing.arrived(on));
    if now && once(ctx, doing, "select") {
        wish.run.push(("layer.select", json!({"layer": layer.0, "target": target})));
    }
    if on.is_none() {
        wish.coming = true;
    }
}

/// Brings a layer's row into the Layers list: its texture set picked (and its row clicked), its folders opened and
/// the list scrolled to it, while the pointer waits. False while it is not there yet.
fn bring(app: &TextureCraftApp, ctx: &Context, doing: &Doing, layer: LayerId, wish: &mut Wish, stops: &mut Vec<Stop>) -> bool {
    let project = &app.session.doc.project;
    let Some((ts, _, _)) = project.locate(layer) else { return false };
    let mut ready = true;
    if ts != app.session.ts() {
        if once(ctx, doing, "set") {
            wish.run.push(("textureSet.select", json!({"ts": ts})));
        }
        ready = false;
    }
    // A set the pointer switched to is clicked first, in the Texture Sets panel
    if did(ctx, doing, "set")
        && let Some(row) = spot(ctx, &format!("texture_set_{ts}"))
    {
        stops.push(Stop::Click(row.center()));
    }
    let closed = closed_folders(app, layer);
    if !closed.is_empty() {
        wish.unfold.extend(closed);
        ready = false;
    }
    if ready && row_part(ctx, layer, Part::Row).is_none() {
        if listed(app, layer) {
            wish.scroll = Some((layer, scroll_once(doing.command, doing.params, layer)));
        }
        ready = false;
    }
    if !ready {
        wish.coming = true;
    }
    ready
}

/// The closed folders a layer is inside
fn closed_folders(app: &TextureCraftApp, layer: LayerId) -> Vec<LayerId> {
    let project = &app.session.doc.project;
    let mut closed = Vec::new();
    let mut at = layer;
    for _ in 0..64 {
        let Some((_, Some(parent), _)) = project.locate(at) else { break };
        if project.layers.get(&parent).is_some_and(|folder| matches!(folder.kind, LayerKind::Group { collapsed: true, .. })) {
            closed.push(parent);
        }
        at = parent;
    }
    closed
}

/// A right-click on `on` opens the menu of `owner` (a layer's or an effect's row, a texture set, a swatch) where the
/// pointer pressed, then each of `items` is clicked in it, a submenu opening as the pointer gets to its button; the menu
/// closes once the command ran
fn menu_route(ctx: &Context, doing: &Doing, owner: &str, on: Rect, items: Vec<Stop>, wish: &mut Wish, stops: &mut Vec<Stop>) {
    stops.push(Stop::Click(on.center()));
    let key = progress_key(doing.command, doing.params);
    let opened = ctx.data(|data| data.get_temp::<(String, Pos2)>(key)).or_else(|| {
        let spot = doing.at.filter(|_| doing.arrived(on))?;
        ctx.data_mut(|data| data.insert_temp(key, (owner.to_owned(), spot)));
        Some((owner.to_owned(), spot))
    });
    match opened {
        Some(opened) => {
            ctx.data_mut(|data| data.insert_temp(menu_key(), opened));
        }
        None => wish.keys = Some(Keys::brief(tr("Right-click"))),
    }
    stops.extend(menu_items(ctx, doing, items, wish));
}

/// The items of a menu the pointer opened: an item the menu notes where it drew (its name in the access tree carries
/// its shortcut too) is lit as it is clicked; one that is a submenu opens as the pointer gets to it
fn menu_items(ctx: &Context, doing: &Doing, items: Vec<Stop>, wish: &mut Wish) -> Vec<Stop> {
    items
        .into_iter()
        .map(|item| match item {
            Stop::Control(name) => match spot(ctx, &format!("menu {name}")) {
                Some(rect) => {
                    if SUBMENUS.contains(&name.as_str()) && (doing.arrived(rect) || did(ctx, doing, &format!("sub {name}"))) {
                        once(ctx, doing, &format!("sub {name}"));
                        wish.submenu = Some(name);
                    }
                    Stop::Press(rect)
                }
                // Not noted by the menu: the shared pointer finds it by its name
                None => Stop::Control(name),
            },
            other => other,
        })
        .collect()
}

/// The submenus the pointer opens on its way to an item in them
const SUBMENUS: [&str; 4] = ["Blending options", "Camera", "Copy settings to", "Geometry mask"];

/// A click on `button` (a menu's, a list's or a picker's) opens popup `name` as the pointer gets there; then each of
/// `items` (places the popup notes) is clicked in it, as each shows. The popup closes once the command ran.
fn popup_route(ctx: &Context, doing: &Doing, button: Option<Rect>, name: &str, items: &[String], wish: &mut Wish, stops: &mut Vec<Stop>) {
    // Not shown yet (its section is on the way): it and its items come later, so the pointer's places keep their count
    let Some(button) = button else {
        stops.push(Stop::Later(name.to_owned()));
        stops.extend(items.iter().map(|item| Stop::Later(item.clone())));
        return;
    };
    stops.push(Stop::Click(button.center()));
    if doing.arrived(button) && once(ctx, doing, &format!("open {name}")) {
        wish.popup = Some(name.to_owned());
    }
    for item in items {
        stops.push(spot(ctx, item).map_or_else(|| Stop::Later(item.clone()), Stop::Press));
    }
}

/// The item of a layer row's right-click menu that does a command
fn menu_item(app: &TextureCraftApp, command: &str, params: &Value, layer: LayerId) -> Option<&'static str> {
    let flag = |key: &str| params.get(key).and_then(Value::as_bool).unwrap_or(false);
    let many = params.get("layers").and_then(Value::as_array).is_some_and(|layers| layers.len() > 1);
    Some(match command {
        "layer.copy" => "Copy layer(s)",
        "layer.cut" => "Cut layer(s)",
        "layer.paste" => "Paste layer(s)",
        "layer.pasteInstance" => "Paste layer as instance",
        "layer.duplicate" if !many => "Duplicate layer(s)",
        "layer.group" if !many => "Group layer(s)",
        "layer.instantiateAll" if flag("copy") => "Copy to all texture sets",
        "layer.instantiateAll" => "Instantiate across texture sets",
        "layer.flatten" if app.session.doc.project.layers.get(&layer).is_some_and(|layer| layer.is_group()) => "Flatten folder",
        "layer.flatten" => "Flatten layer",
        "layer.flattenInstances" => "Flatten all instances",
        "effect.paste" => "Paste effect",
        "mask.add.white" => "Add white mask",
        "mask.add.black" => "Add black mask",
        "mask.add.colorSelection" => "Add mask with color selection",
        "mask.add.heightCombination" => "Add mask with height combination",
        "mask.toggle" => "Toggle mask",
        "mask.invertBackground" => "Invert mask background",
        "mask.invert" => "Invert mask",
        "mask.clear" => "Clear mask",
        "mask.remove" => "Remove mask",
        "mask.copy" => "Copy mask",
        "mask.paste" => "Paste mask",
        // Blending options: one channel's mode or opacity onto every channel, or a copied blending pasted
        "layer.blend" if params.get("channel").and_then(Value::as_str) == Some("all") => {
            match (params.get("mode").is_some(), params.get("opacity").is_some()) {
                (true, true) => "Apply both to all channels",
                (true, false) => "Apply blending mode to all channels",
                (false, _) => "Apply opacity to all channels",
            }
        }
        "layer.blending.set" => "Paste channel blending settings",
        _ => return None,
    })
}

/// The mesh part whose check in the Geometry mask menu turns a layer's shown parts into `wanted`; none when all show
fn geometry_part(app: &TextureCraftApp, layer: LayerId, wanted: &Value) -> Option<String> {
    let project = &app.session.doc.project;
    let ts = project.locate(layer).map_or(app.session.ts(), |(ts, _, _)| ts);
    let parts = texturecraft_engine::set_cmds::parts(&app.session, ts);
    let shown = project.layers.get(&layer).and_then(|layer| layer.geometry_mask.clone()).unwrap_or_else(|| parts.clone());
    let wanted: Vec<String> = wanted.as_array()?.iter().filter_map(Value::as_str).map(str::to_owned).collect();
    parts.into_iter().find(|part| shown.contains(part) != wanted.contains(part))
}

/// The submenu of a layer row's right-click menu its item is in
fn menu_submenu(command: &str, params: &Value) -> Option<&'static str> {
    let all = params.get("channel").and_then(Value::as_str) == Some("all");
    ((command == "layer.blend" && all) || command == "layer.blending.set").then_some("Blending options")
}

/// Commands on layers, effects and masks: the row they work on, the toolbar button or menu item that starts them,
/// the control they change
fn layer_stops(app: &TextureCraftApp, ctx: &Context, doing: &Doing, arrived: &dyn Fn(Rect) -> bool, wish: &mut Wish, stops: &mut Vec<Stop>) {
    let Doing { command, params, count, .. } = *doing;
    let project = &app.session.doc.project;
    let named = ids(params);
    let selected = app.session.selected_layer_id();
    let layer = named.first().copied().or(selected);
    let row = |id: LayerId| row_part(ctx, id, Part::Row);
    let click = |rect: Rect| Stop::Click(rect.center());

    // An effect's own row, its eye, name, blending, its menu, or its settings in Properties
    if command.starts_with("effect.") && !command.starts_with("effect.add") && command != "effect.paste" {
        effect_stops(app, ctx, doing, arrived, wish, stops);
        return;
    }

    // Many layers named at once: one sweep down their eyes, or a click on each row (selecting it, as a Ctrl+click
    // would) and then the command's button once
    let many = many_layers(app, command, params);
    if many.len() > 1 {
        if command == "layer.visible" {
            sweep(app, ctx, doing, &many, wish, stops);
            return;
        }
        if params.get("layers").is_some() && matches!(command, "layer.remove" | "layer.duplicate" | "layer.group" | "layer.select") {
            mark(app, ctx, doing, &many, arrived, wish, stops);
            match toolbar(command) {
                Some(button) => stops.push(Stop::Control(tr(button).to_owned())),
                None if command != "layer.select" => stops.push(Stop::Control(String::new())),
                None => {}
            }
            return;
        }
    }

    if command == "layer.select" && params.get("all").and_then(Value::as_bool).unwrap_or(false) {
        // Ctrl+A over the list
        let first = project.texture_sets.get(app.session.ts()).and_then(|set| set.stack.last().copied()).and_then(row);
        stops.push(first.or(spot(ctx, "layers_list")).map_or_else(nowhere, |rect| Stop::Hop(rect.center())));
        return;
    }

    // Its row is brought into the list: its texture set picked, its folders opened, the list scrolled to it
    if let Some(layer) = layer
        && project.layers.contains_key(&layer)
        && !bring(app, ctx, doing, layer, wish, stops)
    {
        return;
    }

    // A command of the row's right-click menu: the menu, then its item
    if let Some(layer) = layer
        && let Some(from) = row(layer)
    {
        if command == "layer.colorTag" {
            // The menu's colour chips: none, then each tag
            let chip = match params.get("tag").and_then(Value::as_u64) {
                Some(tag) => format!("layer_tag_{tag}"),
                None => "layer_tag_none".to_owned(),
            };
            let place = spot(ctx, &chip).map_or_else(|| Stop::Later(chip.clone()), Stop::Press);
            menu_route(ctx, doing, &row_owner(layer), from, vec![place], wish, stops);
            return;
        }
        if command == "layer.set"
            && let Some(wanted) = params.get("geometryMask")
        {
            // Geometry mask: the part whose check changes, or Show on all parts
            let item = geometry_part(app, layer, wanted).unwrap_or_else(|| tr("Show on all parts").to_owned());
            let items = vec![Stop::Control(tr("Geometry mask").to_owned()), Stop::Control(item)];
            menu_route(ctx, doing, &row_owner(layer), from, items, wish, stops);
            return;
        }
        if let Some(item) = menu_item(app, command, params, layer) {
            let mut items: Vec<Stop> = menu_submenu(command, params).into_iter().map(|sub| Stop::Control(tr(sub).to_owned())).collect();
            items.push(Stop::Control(tr(item).to_owned()));
            menu_route(ctx, doing, &row_owner(layer), from, items, wish, stops);
            return;
        }
    }

    // What a toolbar button adds goes on the selected layer: another layer is picked first
    if let Some(button) = toolbar(command) {
        if command == "layer.remove" {
            // What is removed is shown first, then the button that removes it
            let removed = if named.is_empty() { selected.into_iter().collect() } else { named };
            stops.extend(removed.into_iter().filter_map(row).take(MOST_ROWS).map(click));
        } else if let Some(layer) = named.first().copied().filter(|layer| Some(*layer) != selected || did(ctx, doing, "pick"))
            && let Some(rect) = row(layer)
        {
            // The layer it goes on is clicked, which selects it, before its button
            stops.push(click(rect));
            if arrived(rect) && once(ctx, doing, "pick") {
                wish.run.push(("layer.select", json!({"layer": layer.0})));
            }
        }
        if command == "mask.smart.apply" {
            smart_mask_stops(ctx, doing, wish, stops);
            return;
        }
        let name = format!("menu button {}", tr(button));
        match added_item(command, params) {
            Some(item) => popup_route(ctx, doing, spot(ctx, &name), &name, &[item], wish, stops),
            None => stops.push(Stop::Control(tr(button).to_owned())),
        }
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
            // Later in a run the layer stays picked: only the set
            if count <= FULL {
                stops.extend(from.map(click));
            }
            if let Some(ts) = params.get("ts").and_then(Value::as_u64) {
                stops.extend(set_stop(app, ctx, ts as usize));
            }
        }
        "layer.rename" => {
            // In a run the list keeps the next name in its middle, scrolling along with the pointer
            if count > 1
                && let Some(layer) = layer
                && listed(app, layer)
            {
                wish.scroll = Some((layer, scroll_once(command, params, layer)));
            }
            // A rename sweeps across the name, as typing would; later in a run a short hop to it
            if let Some(name) = part(app, ctx, command, params) {
                stops.push(if count > FULL { Stop::Hop(name.center()) } else { sweep_name(name) });
            }
        }
        "layer.select" => {
            // A layer's mask or content thumbnail, or its row
            let which = match params.get("target").and_then(Value::as_str) {
                Some("mask") => Part::Mask,
                Some("content") => Part::Thumb,
                _ => Part::Row,
            };
            stops.extend(layer.and_then(|layer| row_part(ctx, layer, which).or_else(|| row(layer))).map(click));
        }
        "layer.set" => {
            // The mask's height settings, in Properties once the mask is selected
            let (Some(layer), Some(height)) = (layer, params.get("heightMask")) else {
                stops.extend(from.map(click));
                return;
            };
            let on = row_part(ctx, layer, Part::Mask).or(from);
            select_first(app, ctx, doing, (layer, on), json!("mask"), StackTarget::Mask, wish);
            stops.extend(on.map(click));
            // Properties shows the switch only while it is on: turning it on has no control to go to
            let on = project.content_layer(layer).is_some_and(|content| content.height_mask.enabled);
            match height.get("enabled") {
                Some(_) if !on => stops.push(Stop::Missing(tr("Combine with the layer's height").to_owned())),
                Some(_) => {
                    stops.push(spot(ctx, "height_mask_toggle").map_or_else(|| Stop::Later(tr("Combine with the layer's height").to_owned()), Stop::Press))
                }
                None => {}
            }
            let number = |key: &str| height.get(key).and_then(Value::as_f64).map(|value| value as f32);
            if let Some(contrast) = number("contrast") {
                stops.push(slider_stop(ctx, tr("Contrast"), contrast));
            }
            if let Some(offset) = number("offset") {
                stops.push(slider_stop(ctx, tr("Height offset"), offset));
            }
        }
        "layer.blend" if params.get("channel").and_then(Value::as_str).and_then(Channel::parse).is_some() => {
            // One channel's blending: the channel picked in the list over the layers, then the row's mode or opacity
            let channel = params.get("channel").and_then(Value::as_str).and_then(Channel::parse).unwrap_or(Channel::BaseColor);
            let shown = !app.ui.layer_material_view && app.ui.layer_channel == channel;
            let item = format!("channel {}", tr(channel.label()));
            if decide(ctx, doing, "channel", !shown) {
                popup_route(ctx, doing, spot(ctx, "layer_channel"), "layer_channel", std::slice::from_ref(&item), wish, stops);
                if spot(ctx, &item).is_some_and(arrived) && once(ctx, doing, "pick channel") {
                    wish.channel = Some(Some(channel));
                }
            }
            let part = if params.get("mode").is_some() || params.get("blend").is_some() { Part::Mode } else { Part::Opacity };
            stops.push(layer.and_then(|layer| row_part(ctx, layer, part)).or(from).map_or_else(nowhere, click));
        }
        _ if command.starts_with("layer.fill.") => fill_stops(app, ctx, doing, layer, arrived, wish, stops),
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

/// A sweep across a name, as typing it would; a click on a name too short to sweep
fn sweep_name(name: Rect) -> Stop {
    let y = name.center().y;
    let (left, right) = (name.left() + 4.0, (name.right() - 4.0).max(name.left() + 4.0));
    if right - left > 8.0 { Stop::Drag(vec![pos2(left, y), pos2(right, y)]) } else { Stop::Click(name.center()) }
}

/// A fill layer's settings: its row, then the field in Properties that changes
fn fill_stops(
    app: &TextureCraftApp,
    ctx: &Context,
    doing: &Doing,
    layer: Option<LayerId>,
    arrived: &dyn Fn(Rect) -> bool,
    wish: &mut Wish,
    stops: &mut Vec<Stop>,
) {
    let Doing { command, params, .. } = *doing;
    let project = &app.session.doc.project;
    let effect = id(params, "effect");
    let owner = effect.and_then(|effect| project.effect(effect)).map(|(owner, _)| owner).or(layer);
    let Some(owner) = owner else {
        stops.push(nowhere());
        return;
    };
    let row = effect.and_then(|effect| row_part(ctx, effect, Part::Row)).or_else(|| row_part(ctx, owner, Part::Row));
    match effect {
        Some(effect) => select_first(app, ctx, doing, (owner, row), json!(effect.0), StackTarget::Effect(effect), wish),
        None => select_first(app, ctx, doing, (owner, row), json!("content"), StackTarget::Content, wish),
    }
    stops.extend(row.map(|row| Stop::Click(row.center())));
    match command {
        "layer.fill.set" => {
            let channel = params.get("channel").and_then(Value::as_str).and_then(Channel::parse).unwrap_or(Channel::BaseColor);
            let label = tr(channel.label());
            // The channels are in the Material section: its tab first while the field is scrolled away, decided once
            let title = tr("Material");
            let tab = spot(ctx, &format!("section_tab_{title}"));
            if decide(ctx, doing, "tab", tab.is_some() && !slider_shown(ctx, label))
                && let Some(tab) = tab
            {
                stops.push(Stop::Click(tab.center()));
                if arrived(tab) && once(ctx, doing, "jump") {
                    wish.opens = Some(Opens::Section(title.to_owned()));
                }
            }
            match params.get("value").and_then(Value::as_f64) {
                Some(value) => stops.push(slider_stop(ctx, label, value as f32)),
                None => stops.push(Stop::Control(label.to_owned())),
            }
        }
        "layer.fill.projection" if params.get("projection").is_some() => {
            // The Projection dropdown opens as the pointer clicks it, then the projection is picked in its list
            let wanted = params.get("projection").and_then(Value::as_str).and_then(|id| ProjectionKind::ALL.into_iter().find(|kind| kind.id() == id));
            let name = format!("dropdown {}", tr("Projection"));
            section_first(ctx, doing, tr("Fill"), spot(ctx, &name).is_some(), wish, stops);
            match wanted {
                Some(kind) => popup_route(ctx, doing, spot(ctx, &name), &name, &[format!("option {}", tr(kind.label()))], wish, stops),
                None => stops.push(Stop::Missing(tr("the projection").to_owned())),
            }
        }
        "layer.fill.resetProjection" => {
            let reset = format!("reset {}", tr("Fill"));
            section_first(ctx, doing, tr("Fill"), spot(ctx, &reset).is_some(), wish, stops);
            stops.push(spot(ctx, &reset).map_or_else(|| Stop::Later(tr("the Fill section's reset").to_owned()), Stop::Press));
        }
        "layer.fill.material" => {
            // The material card's picker, then the material's tile in it; no material is the card's clear
            let card = "material_card";
            section_first(ctx, doing, tr("Material"), spot(ctx, card).is_some(), wish, stops);
            // The card shows on the Material side of the section's switch
            if decide(ctx, doing, "side", spot(ctx, card).is_none()) {
                let side = format!("segment {}", tr("Material"));
                let found = spot(ctx, &side);
                stops.push(found.map_or_else(|| Stop::Later(side.clone()), Stop::Press));
                if found.is_some_and(|rect| doing.arrived(rect)) && once(ctx, doing, "side") {
                    wish.popup = Some("fill material side".to_owned());
                }
            }
            match params.get("material").and_then(Value::as_str).and_then(texturecraft_engine::materials::find) {
                Some(material) => popup_route(ctx, doing, spot(ctx, card), card, &[format!("tile {}", tr(material.label))], wish, stops),
                None => stops.push(spot(ctx, card).map_or_else(|| Stop::Later(tr("the material card").to_owned()), Stop::Press)),
            }
        }
        "layer.fill.copyChannel" => {
            // A right-click on the channel's slot, then Copy settings to and the channel it goes to
            let channel = |key: &str| params.get(key).and_then(Value::as_str).and_then(Channel::parse);
            let (Some(from), Some(to)) = (channel("from"), channel("to")) else {
                stops.push(nowhere());
                return;
            };
            let owner = format!("slot {}", from.id());
            section_first(ctx, doing, tr("Material"), spot(ctx, &owner).is_some(), wish, stops);
            let items = vec![Stop::Control(tr("Copy settings to").to_owned()), Stop::Control(tr(to.label()).to_owned())];
            match spot(ctx, &owner) {
                Some(slot) => menu_route(ctx, doing, &owner, slot, items, wish, stops),
                None => stops.extend([Stop::Later(owner.clone()), Stop::Later(tr("Copy settings to").to_owned()), Stop::Later(tr(to.label()).to_owned())]),
            }
        }
        _ => {}
    }
}

/// An effect's command: its layer's effects opened, then the effect's eye, name, blending, right-click menu or remove
/// button, or (once it is selected) its settings in Properties
fn effect_stops(app: &TextureCraftApp, ctx: &Context, doing: &Doing, arrived: &dyn Fn(Rect) -> bool, wish: &mut Wish, stops: &mut Vec<Stop>) {
    let Doing { command, params, .. } = *doing;
    let project = &app.session.doc.project;
    let Some(effect) = id(params, "effect").or(selected_effect(app)) else {
        stops.push(nowhere());
        return;
    };
    let Some(owner) = project.effect(effect).map(|(owner, _)| owner) else {
        stops.push(nowhere());
        return;
    };
    // The owner's row comes into the list first, never the selected layer's (its stops stay, so the pointer's places
    // keep their count); once the list lays out the effect's own row, that row is the one that must show
    let ready = bring(app, ctx, doing, owner, wish, stops);
    if laid(ctx, effect, Part::Row).is_some() {
        (wish.scroll, wish.coming) = (None, false);
    } else if !ready {
        return;
    }
    let in_mask = !project.layers.get(&owner).is_some_and(|layer| layer.content_effects.iter().any(|found| found.id == effect));
    // The stack as the list shows it, top first
    let stack: Vec<LayerId> = if in_mask {
        project
            .layers
            .get(&owner)
            .and_then(|layer| layer.mask.as_ref())
            .map(|mask| mask.effects.iter().rev().map(|found| found.id).collect())
            .unwrap_or_default()
    } else {
        project.layers.get(&owner).map(|layer| layer.content_effects.iter().rev().map(|found| found.id).collect()).unwrap_or_default()
    };
    let index = stack.iter().position(|found| *found == effect).unwrap_or(0);

    let settings = in_properties(command, params);
    let mut opening = false;
    if settings {
        // Its settings show in Properties once it is selected: selected first, while the pointer waits
        select_first(app, ctx, doing, (owner, row_part(ctx, effect, Part::Row)), json!(effect.0), StackTarget::Effect(effect), wish);
    } else if opens_effects(ctx, command, params, laid(ctx, effect, Part::Row).is_none())
        && let Some(disclosure) = row_part(ctx, owner, if in_mask { Part::Mask } else { Part::Thumb }).or_else(|| row_part(ctx, owner, Part::Row))
    {
        // Folded: the disclosure on the layer's thumbnail opens its effects
        stops.push(Stop::Click(disclosure.center()));
        opening = true;
        if row_part(ctx, effect, Part::Row).is_none() && arrived(disclosure) && once(ctx, doing, "open effects") {
            wish.run.push(("layer.select", json!({"layer": owner.0, "target": if in_mask { "mask" } else { "content" }})));
            wish.opens = Some(Opens::Effects(owner, in_mask));
        }
    }

    // The list lays the row out but out of view: it scrolls to the middle, asked each frame until it shows, while the
    // pointer waits
    if row_part(ctx, effect, Part::Row).is_none() && laid(ctx, effect, Part::Row).is_some() {
        ctx.data_mut(|data| data.insert_temp(scroll_key(), (effect, false)));
        wish.coming = true;
    }
    // A part of the effect's own row as the list shows it, never another row: while its layer opens it comes on the
    // way, otherwise a row out of view is missing
    let place = |part: Part| row_part(ctx, effect, part);
    let what = "the effect's row".to_owned();
    let scrolling = laid(ctx, effect, Part::Row).is_some();
    let missing = || if opening || scrolling { Stop::Later(what.clone()) } else { Stop::Missing(what.clone()) };
    let click = |rect: Rect| Stop::Click(rect.center());
    let at = |part: Part| place(part).map_or_else(missing, click);
    let has = |key: &str| params.get(key).is_some();
    let menu = |items: &[&str], wish: &mut Wish, stops: &mut Vec<Stop>| {
        let items: Vec<Stop> = items.iter().map(|item| Stop::Control(tr(item).to_owned())).collect();
        match place(Part::Row) {
            Some(row) => menu_route(ctx, doing, &row_owner(effect), row, items, wish, stops),
            None if opening => {
                stops.push(missing());
                stops.extend(items.into_iter().map(|_| missing()));
            }
            None => stops.push(missing()),
        }
    };
    match command {
        "effect.set" if has("visible") => stops.push(at(Part::Eye)),
        "effect.set" if has("name") => stops.push(place(Part::Name).map_or_else(missing, sweep_name)),
        "effect.set" if has("opacity") && !settings => stops.push(at(Part::Opacity)),
        "effect.set" if (has("blend") || has("mode")) && !settings => stops.push(at(Part::Mode)),
        "effect.move" | "effect.moveUp" | "effect.moveDown" => {
            // A drag of its row up or down its stack; the list shows the top first
            let to = match command {
                "effect.moveUp" => index.saturating_sub(1),
                "effect.moveDown" => (index + 1).min(stack.len().saturating_sub(1)),
                _ => params.get("index").and_then(Value::as_u64).map_or(index, |at| stack.len().saturating_sub(1).saturating_sub(at as usize)),
            };
            stops.push(place(Part::Row).map_or_else(missing, |row| {
                let by = (to as f32 - index as f32) * row.height();
                if by == 0.0 { click(row) } else { Stop::Drag(vec![row.center(), row.center() + vec2(0.0, by)]) }
            }));
        }
        "effect.remove" => stops.push(at(Part::Remove)),
        "effect.copy" => menu(&["Copy effect"], wish, stops),
        "effect.cut" => menu(&["Cut effect"], wish, stops),
        "effect.duplicate" => menu(&["Duplicate effect"], wish, stops),
        _ if command.starts_with("effect.blending.") => {
            let item = match command {
                "effect.blending.modeToEveryChannel" => "Use this blend mode on every channel",
                "effect.blending.opacityToEveryChannel" => "Use this opacity on every channel",
                "effect.blending.bothToEveryChannel" => "Use both on every channel",
                "effect.blending.copy" => "Copy channel blending",
                _ => "Paste channel blending",
            };
            menu(&["Blending options", item], wish, stops);
        }
        "effect.filter.restoreDefaults" => {
            stops.push(at(Part::Row));
            stops.push(Stop::Control(tr("Restore defaults").to_owned()));
        }
        _ => {
            stops.extend(place(Part::Row).map(click));
            // A filter swapped in its dropdown, named by the filter it shows
            if let Some(EffectKind::Filter(filter)) = project.effect(effect).map(|(_, found)| &found.kind)
                && has("filter")
            {
                stops.push(Stop::Control(tr(filter.label()).to_owned()));
            }
            stops.extend(sliders(ctx, command, params).into_iter().map(Stop::Drag));
        }
    }
}

/// Whether an effect's command changes a setting only Properties shows
fn in_properties(command: &str, params: &Value) -> bool {
    match command {
        "effect.set" => params.as_object().is_some_and(|object| {
            object.keys().any(|key| !matches!(key.as_str(), "effect" | "visible" | "name" | "opacity" | "blend" | "mode" | "channel" | "merge"))
        }),
        "effect.filter.restoreDefaults" => true,
        _ => false,
    }
}

/// The layers a command names when it names more than one, or the selected ones it works on when it names none
fn many_layers(app: &TextureCraftApp, command: &str, params: &Value) -> Vec<LayerId> {
    if params.get("layers").is_some() {
        return ids(params);
    }
    let on_selection = matches!(command, "layer.visible" | "layer.remove" | "layer.duplicate" | "layer.group");
    if on_selection && params.get("layer").is_none() { app.session.selected_layers() } else { Vec::new() }
}

/// Whether a layer's row is in the list: in the texture set shown, and not inside a closed folder
fn listed(app: &TextureCraftApp, layer: LayerId) -> bool {
    let project = &app.session.doc.project;
    let mut at = layer;
    for _ in 0..64 {
        match project.locate(at) {
            Some((ts, _, _)) if ts != app.session.ts() => return false,
            Some((_, Some(parent), _)) => {
                if project.layers.get(&parent).is_some_and(|folder| matches!(folder.kind, LayerKind::Group { collapsed: true, .. })) {
                    return false;
                }
                at = parent;
            }
            Some((_, None, _)) => return true,
            None => return false,
        }
    }
    false
}

/// One sweep down the eyes of the layers a command shows or hides: each eye shuts (or opens) as the pointer passes
/// it, and the command runs once at the end. A list too short for them all scrolls along under the pointer.
fn sweep(app: &TextureCraftApp, ctx: &Context, doing: &Doing, many: &[LayerId], wish: &mut Wish, stops: &mut Vec<Stop>) {
    let Doing { command, params, at, .. } = *doing;
    let eyes = laid_out(app, ctx, doing, many, Part::Eye, false, wish);
    let path: Vec<Pos2> = eyes.iter().map(|(_, eye)| eye.center()).collect();
    let Some(first) = path.first().copied() else { return };
    stops.push(if path.len() > 1 { Stop::Trace(path.clone()) } else { Stop::Click(first) });

    // The eye the engine follows: the one named, or the active one, or the first
    let project = &app.session.doc.project;
    let lead = id(params, "layer")
        .filter(|lead| many.contains(lead))
        .or(app.session.selected_layer().filter(|active| many.contains(active)))
        .or(many.first().copied());
    let to =
        params.get("visible").and_then(Value::as_bool).unwrap_or_else(|| !lead.and_then(|lead| project.layers.get(&lead)).is_some_and(|layer| layer.visible));
    // Once the pointer reached the first eye, every eye above it has been passed
    let key = progress_key(command, params);
    let started = ctx.data(|data| data.get_temp::<bool>(key).is_some()) || at.is_some_and(|at| at.distance(first) < EYE_REACH);
    let Some(at) = at.filter(|_| started) else { return };
    let shut: Vec<(LayerId, bool)> = eyes.iter().filter(|(_, eye)| eye.center().y <= at.y + 1.0).map(|(id, _)| (*id, to)).collect();
    ctx.data_mut(|data| {
        data.insert_temp(key, true);
        data.insert_temp(eyes_key(), shut);
    });
}

/// A click on each row a command names, top first, each selected as the pointer clicks it. A list too short for them
/// all scrolls along under the pointer.
fn mark(app: &TextureCraftApp, ctx: &Context, doing: &Doing, many: &[LayerId], arrived: &dyn Fn(Rect) -> bool, wish: &mut Wish, stops: &mut Vec<Stop>) {
    let Doing { command, params, .. } = *doing;
    let mut rows = laid_out(app, ctx, doing, many, Part::Row, true, wish);
    rows.truncate(MOST_MARKED);
    stops.extend(rows.iter().map(|(_, rect)| Stop::Click(rect.center())));
    // The rows the pointer has clicked so far, once it came to the first
    let key = progress_key(command, params);
    // Where each row truly is: one still coming into view is not reached yet
    let now = rows.iter().rposition(|(id, _)| laid(ctx, *id, Part::Row).is_some_and(arrived));
    let kept = ctx.data(|data| data.get_temp::<f32>(key)).map(|kept| kept as usize);
    let reached = match (kept, now) {
        (Some(kept), Some(now)) => Some(kept.max(now)),
        (None, Some(0)) => Some(0),
        (kept, _) => kept,
    };
    let Some(reached) = reached else { return };
    ctx.data_mut(|data| data.insert_temp(key, reached as f32));
    let mut caught: Vec<LayerId> = rows.iter().take(reached + 1).map(|(id, _)| *id).collect();
    let mut selected = app.session.selected_layers();
    caught.sort();
    selected.sort();
    if caught != selected {
        wish.select = Some(rows.iter().take(reached + 1).map(|(id, _)| *id).collect());
    }
}

/// Where the list lays out a part of each of the rows a command names, top first, shown or not (kept on the window).
/// The first comes to the top of the list while the pointer waits; the rest scroll into view under the pointer.
fn laid_out(app: &TextureCraftApp, ctx: &Context, doing: &Doing, many: &[LayerId], part: Part, in_list: bool, wish: &mut Wish) -> Vec<(LayerId, Rect)> {
    let screen = ctx.content_rect();
    let mut parts: Vec<(LayerId, Rect)> = many.iter().filter_map(|id| Some((*id, laid(ctx, *id, part)?))).collect();
    parts.sort_by(|a, b| a.1.center().y.total_cmp(&b.1.center().y));
    let list = spot(ctx, "layers_list");
    if let (Some(list), Some((top, rect))) = (list, parts.first().copied())
        && !doing_started(ctx, doing)
        && !(rect.top() >= list.top() - 1.0 && rect.bottom() <= list.bottom() + 1.0)
        && listed(app, top)
    {
        wish.scroll = Some((top, scroll_once(doing.command, doing.params, top)));
        wish.top = true;
        wish.coming = true;
    }
    // Only once the pointer is on the first: on its way there it may cross the list
    wish.follow = doing_started(ctx, doing) && list.is_some_and(|list| parts.iter().any(|(_, rect)| rect.bottom() > list.bottom() + 1.0));
    // Rows far up or down the list are kept on the window, or in the list's view for clicks: the list brings them in
    // under the pointer
    let (top, bottom) = match list.filter(|_| in_list) {
        Some(list) => (list.top(), list.bottom()),
        None => (screen.top(), screen.bottom()),
    };
    parts
        .into_iter()
        .map(|(id, rect)| {
            let half = (rect.height() * 0.5).min((bottom - top) * 0.5);
            (id, rect.translate(vec2(0.0, rect.center().y.clamp(top + half, bottom - half) - rect.center().y)))
        })
        .collect()
}

/// Whether the pointer has begun a command's sweep or clicks: the list no longer jumps for it
fn doing_started(ctx: &Context, doing: &Doing) -> bool {
    let key = progress_key(doing.command, doing.params);
    ctx.data(|data| data.get_temp::<bool>(key).is_some() || data.get_temp::<f32>(key).is_some())
}

/// Once per command and row: the list scrolls to it once, then the pointer follows it
fn scroll_once(command: &str, params: &Value, layer: LayerId) -> Id {
    Id::unique(("agent pointer scrolled", command, params.to_string(), layer.0))
}

/// How far a command's sweep or clicks have come, or where its menu opened
fn progress_key(command: &str, params: &Value) -> Id {
    Id::unique(("agent pointer progress", command, params.to_string()))
}

fn eyes_key() -> Id {
    Id::unique("agent pointer eyes")
}

fn menu_key() -> Id {
    Id::unique("agent pointer menu")
}

/// The owner key of a layer's or an effect's row menu
fn row_owner(row: LayerId) -> String {
    format!("row {}", row.0)
}

fn scroll_key() -> Id {
    Id::unique("agent pointer scroll")
}

fn follow_key() -> Id {
    Id::unique("agent pointer follow")
}

/// How far the Layers panel scrolls on under the agent pointer this frame, asked once
pub(crate) fn follow(ctx: &Context) -> Option<f32> {
    ctx.data_mut(|data| {
        let step = data.get_temp::<f32>(follow_key());
        data.remove::<f32>(follow_key());
        step
    })
}

/// How the Layers panel draws a layer's eye while the pointer sweeps past it: shut (or open) before the command runs
pub(crate) fn eye(ctx: &Context, layer: LayerId) -> Option<bool> {
    ctx.data(|data| data.get_temp::<Vec<(LayerId, bool)>>(eyes_key())).and_then(|eyes| eyes.iter().find(|(id, _)| *id == layer).map(|(_, shown)| *shown))
}

/// Where the pointer opened the right-click menu of a layer's or an effect's row, while it shows
pub(crate) fn menu(ctx: &Context, row: LayerId) -> Option<Pos2> {
    menu_at(ctx, &row_owner(row))
}

/// Where the pointer opened the right-click menu of `owner` (`ts 1`, `swatch 0`), while it shows
pub(crate) fn menu_at(ctx: &Context, owner: &str) -> Option<Pos2> {
    ctx.data(|data| data.get_temp::<(String, Pos2)>(menu_key())).filter(|(id, _)| id == owner).map(|(_, at)| at)
}

/// Where the Layers panel scrolls a layer's row now, for the pointer: to the list's top or its middle; asked once
pub(crate) fn scroll_here(ctx: &Context, layer: LayerId) -> Option<egui::Align> {
    ctx.data_mut(|data| {
        let (wanted, top) = data.get_temp::<(LayerId, bool)>(scroll_key())?;
        (wanted == layer).then(|| {
            data.remove::<(LayerId, bool)>(scroll_key());
            if top { egui::Align::Min } else { egui::Align::Center }
        })
    })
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
    Id::unique(("agent pointer opens effects", command, params.to_string()))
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

/// The item a toolbar button's menu or picker shows for a command, as the place the menu notes
fn added_item(command: &str, params: &Value) -> Option<String> {
    let item = match command {
        "effect.add.generator" => "Generator",
        "effect.add.paint" | "effect.add.paintStroke" => "Paint",
        "effect.add.fill" => "Fill",
        "effect.add.levels" => "Levels",
        "effect.add.compare" => "Compare mask",
        "effect.add.filter" => "Filter",
        "effect.add.colorSelection" => "Color selection",
        "effect.add.anchor" => "Anchor point",
        "mask.add.white" => "White",
        "mask.add.black" => "Black",
        "mask.add.bitmap" => "Bitmap",
        "mask.add.colorSelection" => "Color selection",
        "mask.add.heightCombination" => "Height combination",
        "material.apply" => {
            let material = params.get("material").and_then(Value::as_str).and_then(texturecraft_engine::materials::find)?;
            return Some(format!("tile {}", tr(material.label)));
        }
        _ => return None,
    };
    Some(format!("menu {}", tr(item)))
}

/// A smart mask is a tile of the shelf's Smart masks tab: the tab, then the tile, whose click puts it on the selected
/// layer
fn smart_mask_stops(ctx: &Context, doing: &Doing, wish: &mut Wish, stops: &mut Vec<Stop>) {
    let Some(mask) = doing.params.get("name").and_then(Value::as_str).and_then(texturecraft_engine::smart_masks::find) else {
        stops.push(Stop::Missing(tr("the smart mask").to_owned()));
        return;
    };
    let label = "Smart masks";
    let name = format!("shelf tab {label}");
    // A narrow shelf lists its types under its filter button
    if decide(ctx, doing, "filter", spot(ctx, &name).is_none()) {
        let filter = spot(ctx, "shelf filter");
        stops.push(filter.map_or_else(|| Stop::Missing(tr("the shelf's type filter").to_owned()), |rect| Stop::Click(rect.center())));
        if filter.is_some_and(|rect| doing.arrived(rect)) && once(ctx, doing, "filter") {
            wish.popup = Some("shelf filter".to_owned());
        }
    }
    let tab = spot(ctx, &name);
    stops.push(tab.map_or_else(|| Stop::Later(name.clone()), Stop::Press));
    if tab.is_some_and(|rect| doing.arrived(rect)) && once(ctx, doing, "tab") {
        wish.shelf_tab = crate::shelf::TABS.iter().position(|(_, _, shown)| *shown == label);
        // The type list closes with the click on its item, as it does for a person
        ctx.data_mut(|data| data.insert_temp(popup_key("shelf filter"), false));
    }
    let tile = format!("shelf {}", mask.label);
    stops.push(spot(ctx, &tile).map_or_else(|| Stop::Later(tile.clone()), |rect| Stop::Click(rect.center())));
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
    let many = many_layers(app, command, params);
    let found: Vec<Option<Rect>> = match command {
        // Selecting changes nothing
        "layer.select" if many.len() > 1 => Vec::new(),
        "layer.select" if params.get("all").is_some() => Vec::new(),
        "layer.visible" if many.len() > 1 => many.iter().map(|layer| row_part(ctx, *layer, Part::Row)).collect(),
        "tool.material" => {
            let channel = params.get("channel").and_then(Value::as_str).and_then(Channel::parse).unwrap_or(Channel::BaseColor);
            let pill = spot(ctx, &format!("pill {}", tr(crate::fill_material_panel::pill_name(channel))));
            let bar = spot(ctx, &format!("color_bar {}", tr(channel.label())));
            let switched = params.get("solo").is_some() || params.get("enabled").is_some();
            vec![if switched { pill } else { bar.or(swatch(ctx, params)) }]
        }
        _ if command.starts_with("swatch.") => vec![spot(ctx, &format!("color_bar {}", tr(Channel::BaseColor.label())))],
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
        "layer.remove" | "effect.remove" | "view.solo" => Vec::new(),
        // The picked layer's row
        "layer.pickAt" => vec![app.session.selected_layer_id().and_then(|layer| row_part(ctx, layer, Part::Row))],
        _ if command.starts_with("tool.")
            || command.starts_with("camera.")
            || command.starts_with("viewport.")
            || command.starts_with("folder.")
            || command.starts_with("brush.")
            || command.starts_with("edit.") =>
        {
            Vec::new()
        }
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
    /// An effect's remove button
    Remove,
}

/// Notes where the Layers panel drew a part of the row of a layer or effect, while it shows
pub(crate) fn drawn(ui: &egui::Ui, id: LayerId, part: Part, rect: Rect) {
    let shown = rect.intersect(ui.clip_rect());
    // Where the list lays it out, shown or scrolled away
    note(ui.ctx(), laid_key(id, part), rect);
    if shown.is_positive() && shown.height() > rect.height() * 0.5 {
        note(ui.ctx(), part_key(id, part), shown);
    } else {
        forget(ui.ctx(), part_key(id, part));
    }
}

/// Notes where a control the window drew by its own id is, such as the tool's colour swatch `tool_baseColor`
pub(crate) fn drawn_spot(ui: &egui::Ui, id: &str, rect: Rect) {
    let shown = rect.intersect(ui.clip_rect());
    if shown.is_positive() {
        note(ui.ctx(), spot_key(id), shown);
    }
}

/// Notes where a menu the pointer opened is drawn, whole
pub(crate) fn drawn_menu(ctx: &Context, rect: Rect) {
    note(ctx, spot_key("layer_menu"), rect);
}

/// Notes how the 2D view lays out the texture set this frame, so a stroke in UV space goes where it paints
pub(crate) fn drawn_uv_view(ctx: &Context, map: crate::uv_view_map::UvViewMap) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|data| data.insert_temp(Id::unique("agent pointer uv view"), (map, pass)));
}

fn uv_view(ctx: &Context) -> Option<crate::uv_view_map::UvViewMap> {
    let (map, pass) = ctx.data(|data| data.get_temp::<(crate::uv_view_map::UvViewMap, u64)>(Id::unique("agent pointer uv view")))?;
    (ctx.cumulative_pass_nr().saturating_sub(pass) <= 2).then_some(map)
}

/// A place the window drew on this pass or the one before: a row of a folded layer is gone, whatever it was before
fn spot(ctx: &Context, id: &str) -> Option<Rect> {
    noted(ctx, spot_key(id))
}

fn spot_key(id: &str) -> (&'static str, &str) {
    ("spot", id)
}

fn part_key(id: LayerId, part: Part) -> (&'static str, u64, u8) {
    ("row", id.0, part as u8)
}

fn laid_key(id: LayerId, part: Part) -> (&'static str, u64, u8) {
    ("laid", id.0, part as u8)
}

/// Where the list lays out a part of a row this frame, shown or scrolled away
fn laid(ctx: &Context, id: LayerId, part: Part) -> Option<Rect> {
    noted(ctx, laid_key(id, part))
}

fn row_part(ctx: &Context, id: LayerId, part: Part) -> Option<Rect> {
    noted(ctx, part_key(id, part))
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
    Id::unique(("agent pointer slider", plain(label)))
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

/// `uvChecker` as `UV checker`, `edge_wear` as `Edge wear`: an id in words, for a caption
fn words(id: &str) -> String {
    let said = plain(id);
    let said = said.strip_prefix("uv ").map_or(said.clone(), |rest| format!("UV {rest}"));
    let mut chars = said.chars();
    chars.next().map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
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
    if command.starts_with("camera.") || command.starts_with("viewport.") || command == "layer.blend" || command.starts_with("folder.") {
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
            let hi = *slider.range.end();
            // A share given as 0..1 where the slider counts in percent
            let target = if key.contains("opacity") && hi > 1.5 && target <= 1.0 { target * 100.0 } else { target };
            Some(vec![slider_at(&slider, slider.value), slider_at(&slider, target)])
        })
        .take(3)
        .collect()
}

/// What the pointer's caption says: what the command does, to what, and to which value (the shared pointer makes it
/// plain ASCII)
fn said(app: &TextureCraftApp, command: &str, params: &Value) -> Option<String> {
    let project = &app.session.doc.project;
    let layer = ids(params).first().copied().or(app.session.selected_layer_id());
    let layer_name = layer.and_then(|layer| project.layers.get(&layer)).map(|layer| layer.name.clone()).unwrap_or_default();
    let named = |layer: Option<LayerId>| layer.and_then(|layer| project.layers.get(&layer)).map(|layer| layer.name.clone()).unwrap_or_default();
    let set_name = |ts: usize| project.texture_sets.get(ts).map(|set| set.name.clone()).unwrap_or_default();
    let ts = params.get("ts").and_then(Value::as_u64).map_or(app.session.ts(), |ts| ts as usize);
    let flag = |key: &str| params.get(key).and_then(Value::as_bool);
    let number = |key: &str| params.get(key).and_then(Value::as_f64);
    let text = |key: &str| params.get(key).and_then(Value::as_str);
    let spec = texturecraft_engine::commands::find(command).map(|spec| tr(spec.label).to_owned());
    let many = many_layers(app, command, params).len();
    let effect = id(params, "effect").or(selected_effect(app));
    let effect_name = effect.and_then(|effect| project.effect(effect)).map(|(_, effect)| effect.name.clone()).unwrap_or_default();
    let channel_label = |key: &str| text(key).and_then(Channel::parse).map(|channel| tr(channel.label()).to_lowercase());
    if READS.contains(&command) {
        // The shared pointer says it is only looking
        return spec;
    }
    let said = match command {
        "layer.visible" if many > 1 => match flag("visible") {
            Some(true) => with("Show {count} layers", &[("count", &many)]),
            _ => with("Hide {count} layers", &[("count", &many)]),
        },
        "layer.select" if many > 1 => with("Select {count} layers", &[("count", &many)]),
        "layer.select" if flag("all") == Some(true) => Some(tr("Select all layers").to_owned()),
        "layer.select" if flag("toggle") == Some(true) => match layer.is_some_and(|layer| app.session.selected_layers().contains(&layer)) {
            true => with("Take {name} out of the selection", &[("name", &layer_name)]),
            false => with("Add {name} to the selection", &[("name", &layer_name)]),
        },
        "layer.select" if flag("range") == Some(true) => with("Select the layers up to {name}", &[("name", &layer_name)]),
        "layer.select" => match text("target") {
            Some("mask") => with("Select the mask of {name}", &[("name", &layer_name)]),
            _ => with("Select {name}", &[("name", &layer_name)]),
        },
        "layer.duplicate" if many > 1 => with("Duplicate {count} layers", &[("count", &many)]),
        "layer.group" if many > 1 => with("Group {count} layers", &[("count", &many)]),
        "layer.group" => with("Group {name} in a new folder", &[("name", &layer_name)]),
        "layer.visible" => {
            let visible = flag("visible").unwrap_or_else(|| !layer.and_then(|layer| project.layers.get(&layer)).is_some_and(|layer| layer.visible));
            if visible { with("Show {name}", &[("name", &layer_name)]) } else { with("Hide {name}", &[("name", &layer_name)]) }
        }
        "layer.rename" => text("name").and_then(|name| with("Rename {old} to {name}", &[("old", &layer_name), ("name", &name)])),
        "layer.blend" => {
            let channel = channel_label("channel").filter(|_| text("channel") != Some("all"));
            let on = |what: String| match &channel {
                Some(channel) => format!("{layer_name} {channel} {what}"),
                None => format!("{layer_name} {what}"),
            };
            match (number("opacity"), text("mode"), flag("enabled")) {
                (_, _, Some(false)) => with("Turn off {channel} on {name}", &[("channel", &channel.clone().unwrap_or_default()), ("name", &layer_name)]),
                (Some(opacity), _, _) => Some(on(trf("opacity {value}%", &[("value", &((opacity * 100.0).round() as i64))]))),
                (None, Some(mode), _) => Some(on(trf("blending: {mode}", &[("mode", &words(mode))]))),
                (None, None, Some(true)) => with("Turn on {channel} on {name}", &[("channel", &channel.clone().unwrap_or_default()), ("name", &layer_name)]),
                _ => None,
            }
        }
        "layer.blending.set" => {
            // Each channel's mode or opacity
            let parts: Vec<String> = params
                .get("channels")
                .and_then(Value::as_object)
                .map(|channels| {
                    channels
                        .iter()
                        .map(|(channel, blend)| {
                            let name = Channel::parse(channel).map_or_else(|| words(channel), |channel| tr(channel.label()).to_lowercase());
                            let opacity = blend.get("opacity").and_then(Value::as_f64).map(|opacity| format!(" opacity {}%", (opacity * 100.0).round() as i64));
                            let mode = blend.get("mode").and_then(Value::as_str).map(|mode| format!(" {}", words(mode)));
                            format!("{name}{}{}", mode.unwrap_or_default(), opacity.unwrap_or_default())
                        })
                        .collect()
                })
                .unwrap_or_default();
            Some(format!("{layer_name}: {}", parts.join(", ")))
        }
        "layer.colorTag" => match number("tag") {
            Some(tag) => with("{name} color tag {tag}", &[("name", &layer_name), ("tag", &(tag as i64))]),
            None => with("Clear the color tag of {name}", &[("name", &layer_name)]),
        },
        "layer.duplicate" => with("Duplicate {name}", &[("name", &layer_name)]),
        "layer.copy" => with("Copy {name}", &[("name", &layer_name)]),
        "layer.cut" => with("Cut {name}", &[("name", &layer_name)]),
        "layer.paste" => with("Paste above {name}", &[("name", &layer_name)]),
        "layer.pasteInstance" => with("Paste as an instance above {name}", &[("name", &layer_name)]),
        "layer.remove" => match ids(params).len() {
            0 | 1 => with("Remove {name}", &[("name", &layer_name)]),
            count => {
                let names: Vec<String> = ids(params).into_iter().take(3).map(|layer| named(Some(layer))).collect();
                let more = if count > 3 { trf(" and {count} more", &[("count", &(count - 3))]) } else { String::new() };
                with("Remove {names}{more}", &[("names", &names.join(", ")), ("more", &more)])
            }
        },
        "layer.move" => {
            let target = id(params, "above").and_then(|target| project.layers.get(&target)).map(|target| target.name.clone());
            match (target, flag("inside").unwrap_or(false), params.get("delta").and_then(Value::as_i64)) {
                (Some(target), true, _) => with("Move {name} into {target}", &[("name", &layer_name), ("target", &target)]),
                (Some(target), false, _) => with("Move {name} above {target}", &[("name", &layer_name), ("target", &target)]),
                (None, _, Some(delta)) if delta > 0 => with("Move {name} up {count}", &[("name", &layer_name), ("count", &delta)]),
                (None, _, Some(delta)) => with("Move {name} down {count}", &[("name", &layer_name), ("count", &(-delta))]),
                (None, _, None) => match params.get("index").and_then(Value::as_u64) {
                    Some(0) => with("Move {name} to the bottom", &[("name", &layer_name)]),
                    Some(index) => with("Move {name} to place {index} from the bottom", &[("name", &layer_name), ("index", &(index + 1))]),
                    None => with("Move {name}", &[("name", &layer_name)]),
                },
            }
        }
        "layer.instance" => with("Instance {name} into {set}", &[("name", &layer_name), ("set", &set_name(ts))]),
        "layer.instantiateAll" if flag("copy") == Some(true) => with("Copy {name} to every texture set", &[("name", &layer_name)]),
        "layer.instantiateAll" => with("Instance {name} into every texture set", &[("name", &layer_name)]),
        "layer.pickAt" => Some(tr("Pick the layer under the pointer").to_owned()),
        "layer.set" => match (params.get("heightMask"), params.get("geometryMask")) {
            (Some(height), _) => match height.get("enabled").and_then(Value::as_bool) {
                Some(true) => with("Height mask on for {name}", &[("name", &layer_name)]),
                Some(false) => with("Height mask off for {name}", &[("name", &layer_name)]),
                None => with("Height mask of {name}", &[("name", &layer_name)]),
            },
            (None, Some(Value::Null)) => with("Show {name} on all parts", &[("name", &layer_name)]),
            (None, Some(parts)) => {
                let parts: Vec<&str> = parts.as_array().map(|parts| parts.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
                with("Geometry mask of {name}: {parts}", &[("name", &layer_name), ("parts", &parts.join(", "))])
            }
            _ => None,
        },
        "layer.fill.set" => {
            let channel = channel_label("channel").unwrap_or_else(|| tr("base color").to_owned());
            let value = text("color")
                .map(str::to_owned)
                .or_else(|| params.get("value").map(shown))
                .or_else(|| text("procedural").map(words))
                .or_else(|| text("image").map(str::to_owned))
                .or_else(|| flag("enabled").map(|on| if on { tr("on").to_owned() } else { tr("off").to_owned() }))
                .unwrap_or_default();
            with("{name} {channel} {value}", &[("name", &layer_name), ("channel", &channel), ("value", &value)])
        }
        "layer.fill.material" => {
            let material = text("material").map_or_else(|| tr("none").to_owned(), words);
            with("{name} fill material: {material}", &[("name", &layer_name), ("material", &material)])
        }
        "layer.fill.projection" => match text("projection") {
            Some(projection) => {
                let kind =
                    ProjectionKind::ALL.into_iter().find(|kind| kind.id() == projection).map_or_else(|| words(projection), |kind| tr(kind.label()).to_owned());
                with("{name}: {projection}", &[("name", &layer_name), ("projection", &kind)])
            }
            None => with("{name} projection settings", &[("name", &layer_name)]),
        },
        "layer.fill.resetProjection" => with("Reset the fill settings of {name}", &[("name", &layer_name)]),
        "layer.fill.copyChannel" => {
            let (from, to) = (channel_label("from").unwrap_or_default(), channel_label("to").unwrap_or_default());
            with("Copy {from} settings to {to} on {name}", &[("from", &from), ("to", &to), ("name", &layer_name)])
        }
        "folder.contents.set" => match (number("scale"), number("rotation")) {
            (Some(scale), _) => with("{name} scale x{value}", &[("name", &layer_name), ("value", &shown(&json!(scale)))]),
            (None, Some(rotation)) => with("{name} rotation {value} deg", &[("name", &layer_name), ("value", &shown(&json!(rotation)))]),
            _ => None,
        },
        "folder.randomizeSeeds" => with("Randomize the seeds in {name}", &[("name", &layer_name)]),
        "folder.contents.reset" => with("Reset the scale and rotation of {name}", &[("name", &layer_name)]),
        "mask.add.white" => with("Add a white mask to {name}", &[("name", &layer_name)]),
        "mask.add.black" => with("Add a black mask to {name}", &[("name", &layer_name)]),
        "mask.add.colorSelection" => with("Add a color selection mask to {name}", &[("name", &layer_name)]),
        "mask.add.heightCombination" => with("Add a height combination mask to {name}", &[("name", &layer_name)]),
        "mask.toggle" => {
            let owner = layer.map(|layer| project.mask_owner(layer));
            let on = flag("enabled")
                .unwrap_or_else(|| !owner.and_then(|owner| project.layers.get(&owner)).and_then(|owner| owner.mask.as_ref()).is_some_and(|mask| mask.enabled));
            if on { with("Turn on the mask of {name}", &[("name", &layer_name)]) } else { with("Turn off the mask of {name}", &[("name", &layer_name)]) }
        }
        "mask.invert" => with("Invert the mask of {name}", &[("name", &layer_name)]),
        "mask.invertBackground" => with("Invert the mask background of {name}", &[("name", &layer_name)]),
        "mask.clear" => with("Clear the mask of {name}", &[("name", &layer_name)]),
        "mask.remove" => with("Remove the mask of {name}", &[("name", &layer_name)]),
        "mask.copy" => with("Copy the mask of {name}", &[("name", &layer_name)]),
        "mask.paste" => with("Paste the mask onto {name}", &[("name", &layer_name)]),
        "mask.smart.apply" => {
            let mask = text("name").map(|name| {
                texturecraft_engine::smart_masks::SMART_MASKS
                    .iter()
                    .find(|mask| mask.id == name || mask.label.eq_ignore_ascii_case(name))
                    .map_or_else(|| words(name), |mask| tr(mask.label).to_owned())
            });
            mask.and_then(|mask| with("Smart mask {mask} on {name}", &[("mask", &mask), ("name", &layer_name)]))
        }
        "effect.set" => effect_label(params, &effect_name),
        "effect.remove" => with("Remove {name}", &[("name", &effect_name)]),
        "effect.copy" => with("Copy {name}", &[("name", &effect_name)]),
        "effect.cut" => with("Cut {name}", &[("name", &effect_name)]),
        "effect.duplicate" => with("Duplicate {name}", &[("name", &effect_name)]),
        "effect.paste" => with("Paste the copied effect onto {name}", &[("name", &layer_name)]),
        "effect.moveUp" => with("Move {name} up", &[("name", &effect_name)]),
        "effect.moveDown" => with("Move {name} down", &[("name", &effect_name)]),
        "effect.move" => match params.get("index").and_then(Value::as_u64) {
            Some(0) => with("Move {name} to the bottom", &[("name", &effect_name)]),
            _ => with("Move {name}", &[("name", &effect_name)]),
        },
        "effect.filter.restoreDefaults" => with("Restore the defaults of {name}", &[("name", &effect_name)]),
        "effect.blending.copy" => with("Copy the blending of {name}", &[("name", &effect_name)]),
        "effect.blending.paste" => with("Paste blending onto {name}", &[("name", &effect_name)]),
        "effect.blending.modeToEveryChannel" | "effect.blending.opacityToEveryChannel" | "effect.blending.bothToEveryChannel" => {
            let channel = channel_label("channel").unwrap_or_else(|| tr("base color").to_owned());
            let what = match command {
                "effect.blending.modeToEveryChannel" => tr("blend mode"),
                "effect.blending.opacityToEveryChannel" => tr("opacity"),
                _ => tr("blend mode and opacity"),
            };
            with("{name}: {channel} {what} on every channel", &[("name", &effect_name), ("channel", &channel), ("what", &what)])
        }
        "effect.colorSelection.pick" => with("Pick an ID color for {name} on the model", &[("name", &effect_name)]),
        "effect.generator.pickPoint" => with("Pick the point of {name} on the model", &[("name", &effect_name)]),
        "textureSet.select" => with("Texture set: {name}", &[("name", &set_name(ts))]),
        "textureSet.visible" => {
            let visible = flag("visible").unwrap_or_else(|| !app.session.doc.project.texture_sets.get(ts).is_some_and(|set| set.visible));
            if visible { with("Show {name}", &[("name", &set_name(ts))]) } else { with("Hide {name}", &[("name", &set_name(ts))]) }
        }
        "textureSet.visibility" => match text("mode") {
            Some("solo") => with("Show only {name}", &[("name", &set_name(ts))]),
            Some("showAll") => Some(tr("Show all texture sets").to_owned()),
            Some("hideAll") => Some(tr("Hide all texture sets").to_owned()),
            Some("invert") => Some(tr("Swap shown and hidden texture sets").to_owned()),
            _ => None,
        },
        "textureSet.rename" if flag("reset") == Some(true) => with("Reset the name of {name}", &[("name", &set_name(ts))]),
        "textureSet.rename" => text("name").and_then(|name| with("Rename {old} to {name}", &[("old", &set_name(ts)), ("name", &name)])),
        "textureSet.settings" => match text("description") {
            Some("") => with("Clear the description of {name}", &[("name", &set_name(ts))]),
            Some(description) => with("Description of {name}: {text}", &[("name", &set_name(ts)), ("text", &description)]),
            None => with("Settings of {name}", &[("name", &set_name(ts))]),
        },
        "viewport.view" => text("mode").and_then(|mode| {
            let shown = match mode {
                "normalHeightMesh" => tr(texturecraft_engine::NORMAL_HEIGHT_MESH_LABEL).to_owned(),
                _ => Channel::parse(mode).map_or_else(|| words(mode), |channel| tr(channel.label()).to_owned()),
            };
            with("View: {mode}", &[("mode", &shown)])
        }),
        "viewport.quickMask" => {
            let on = flag("enabled").unwrap_or(!app.session.quick_mask.enabled);
            Some((if on { tr("Turn on the quick mask") } else { tr("Turn off the quick mask") }).to_owned())
        }
        "viewport.quickMask.edit" => {
            let on = flag("editing").unwrap_or(!app.session.quick_mask.editing);
            Some((if on { tr("Start editing the quick mask") } else { tr("Stop editing the quick mask") }).to_owned())
        }
        "view.solo" => match params.get("layer") {
            Some(Value::Null) => Some(tr("End the solo").to_owned()),
            _ => with("Solo {name}", &[("name", &layer_name)]),
        },
        "camera.view" => text("view").map(|view| trf("{side} view", &[("side", &words(view))])),
        "camera.rename" => text("name").and_then(|name| with("Rename the camera to {name}", &[("name", &name)])),
        "camera.select" if params.get("index").is_none() => with("Camera: {name}", &[("name", &tr(texturecraft_engine::camera_cmds::DEFAULT_CAMERA))]),
        "camera.select" | "camera.remove" => {
            let index = number("index").map_or(0, |index| index as i64);
            let name = project.cameras.get(index as usize).map(|camera| camera.name.clone());
            match (command, name) {
                ("camera.select", Some(name)) => with("Camera: {name}", &[("name", &name)]),
                (_, Some(name)) => with("Remove the camera {name}", &[("name", &name)]),
                _ => None,
            }
        }
        "tool.select" => text("tool").and_then(Tool::parse).and_then(|tool| with("Tool: {tool}", &[("tool", &tr(tool.label()))])),
        "tool.fillMode" => fill_mode_button(text("mode")).map(|mode| tr(mode).to_owned()),
        "tool.fillSelection" => match text("hitTest") {
            Some("intersection") => Some(tr("Box fills the polygons it touches").to_owned()),
            Some("containedCenter") => Some(tr("Box fills the polygons whose center it holds").to_owned()),
            _ => None,
        },
        "tool.brush" => {
            // Every number it sets
            let parts: Vec<String> = params
                .as_object()
                .map(|object| {
                    object
                        .iter()
                        .filter(|(_, value)| value.is_number() || value.is_boolean())
                        .map(|(key, value)| format!("{} {}", plain(key), shown(value)))
                        .collect()
                })
                .unwrap_or_default();
            (!parts.is_empty()).then(|| trf("Brush {settings}", &[("settings", &parts.join(", "))]))
        }
        "tool.material" => {
            let channel = channel_label("channel").unwrap_or_else(|| tr("base color").to_owned());
            match (text("color"), params.get("value"), flag("solo"), flag("enabled")) {
                (_, _, Some(true), _) => with("Paint {channel} only", &[("channel", &channel)]),
                (_, _, _, Some(false)) => with("Brush: {channel} off", &[("channel", &channel)]),
                (Some(color), _, _, _) => with("Brush {channel} {color}", &[("channel", &channel), ("color", &color)]),
                (None, Some(value), _, _) => with("Brush {channel} {value}", &[("channel", &channel), ("value", &shown(value))]),
                _ => with("Brush {channel} on", &[("channel", &channel)]),
            }
        }
        "brush.preset.apply" => {
            text("preset").map(|preset| trf("Brush preset: {name}", &[("name", &preset_label(params).map_or_else(|| words(preset), str::to_owned))]))
        }
        "swatch.add" => text("color").map(|color| trf("Add swatch {color}", &[("color", &color)])),
        "swatch.remove" => number("index").and_then(|index| with("Remove swatch {number}", &[("number", &((index as i64) + 1))])),
        "tool.cloneSource" if flag("clear") == Some(true) => Some(tr("Clear the clone source").to_owned()),
        "tool.cloneSource" => Some(tr("Set the clone source here").to_owned()),
        "tool.click" => Some(
            match app.session.tool.tool {
                Tool::ColorPicker => tr("Pick color"),
                Tool::GeometryMask => tr("Show or hide the part under the pointer"),
                Tool::PolygonFill if params.get("x0").is_some() => tr("Box fill"),
                Tool::PolygonFill => tr("Fill here"),
                _ => tr("Paint a dab here"),
            }
            .to_owned(),
        ),
        "tool.stroke" => Some(
            match app.session.tool.tool {
                Tool::Eraser => tr("Erase stroke"),
                Tool::Clone => tr("Clone stroke"),
                Tool::Smudge => tr("Smudge stroke"),
                _ => tr("Paint stroke"),
            }
            .to_owned(),
        ),
        "tool.path" => match params.get("points").and_then(Value::as_array) {
            Some(points) => with("Path through {count} points", &[("count", &points.len())]),
            None if params.get("corners").is_some() => Some(tr("Path corners").to_owned()),
            None => None,
        },
        "camera.orbit" => number("dx").and_then(|turn| with("Orbit {turn} deg", &[("turn", &(turn.round() as i64))])),
        // A smart material is named by the material it adds
        "material.apply" => text("material")
            .and_then(texturecraft_engine::materials::find)
            .and_then(|material| with("Add smart material: {name}", &[("name", &tr(material.label))])),
        // What a toolbar button adds, and the layer it adds it to or its name
        _ if toolbar(command).is_some() && command != "layer.remove" => {
            let to = text("name").map_or(layer_name, str::to_owned);
            spec.as_ref().filter(|_| !to.is_empty()).map(|spec| format!("{spec}: {to}"))
        }
        _ => None,
    };
    said.or(spec)
}

/// A caption from a template and its values
fn with(template: &str, args: &[(&str, &dyn std::fmt::Display)]) -> Option<String> {
    Some(trf(template, args))
}

/// An effect's change in words: hidden or shown, renamed, or its settings and values
fn effect_label(params: &Value, name: &str) -> Option<String> {
    if let Some(visible) = params.get("visible").and_then(Value::as_bool) {
        return Some(if visible { trf("Show {name}", &[("name", &name)]) } else { trf("Hide {name}", &[("name", &name)]) });
    }
    if let Some(new) = params.get("name").and_then(Value::as_str) {
        return Some(trf("Rename {old} to {name}", &[("old", &name), ("name", &new)]));
    }
    let settings: Vec<String> = params
        .as_object()?
        .iter()
        .filter(|(key, _)| !matches!(key.as_str(), "effect" | "merge" | "channel"))
        .map(|(key, value)| {
            let setting = aliases(key).first().map_or_else(|| plain(key), |alias| tr(alias).to_owned());
            let value = match (key.as_str(), value.as_f64()) {
                ("opacity", Some(opacity)) if opacity <= 1.0 => format!("{}%", (opacity * 100.0).round() as i64),
                _ => shown(value),
            };
            format!("{setting} {value}")
        })
        .take(3)
        .collect();
    (!settings.is_empty()).then(|| trf("{name}: {settings}", &[("name", &name), ("settings", &settings.join(", "))]))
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
        Value::String(text) => words(text),
        _ => "...".to_owned(),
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
