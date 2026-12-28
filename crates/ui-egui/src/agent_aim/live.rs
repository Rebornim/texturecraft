//! An agent's command done through the window itself, as a person does it: the pointer goes to each control and the
//! window gets a real click, drag or key there, so the window's own handlers make the change.
//!
//! Before the first step the command is run once on the session and taken back ([`Session::trial`]): that is the
//! result the agent asked for. Once the last step is done the window must have come to it: the same layer stack and
//! parameters, the same layers painted, the same selection, tool, view and camera. Pixel values are not compared (a
//! hand-drawn stroke lays its dabs a little differently from a scripted one), so the check stays light however large
//! the textures are. When a command has no way through the window ([`routes`]), or the way went wrong, the command runs
//! as it is and the outcome log says so (`NOROUTE`, `MISMATCH`): the agent always gets the result it asked for.

use craft_automation::pointer::{self, Keys, Stop, now_at};
use craft_behavior::PointerButton;
use craft_keymap::{Key, Mods};
use craft_ui::runtime::windows::{Released, WindowHost};
use egui::{Context, Pos2, Rect, Vec2, ViewportId};
use serde_json::{Value, json};
use texturecraft_engine::core::LayerId;
use texturecraft_engine::trial_run::Trial;

use super::{Part, find, landed, laid, row_part, slider, slider_at, spot, uv_view};
use crate::TextureCraftApp;
use crate::control::ControlRequest;

mod routes;
mod shared;

pub(crate) use shared::{Shared, enter, gate, handled, refuse, resume};

/// Where a step works
#[derive(Clone, Debug, PartialEq)]
pub(super) enum At {
    /// A control the window notes by its own id as it draws it (`drawn_spot`)
    Spot(String),
    /// A part of a layer's or effect's row in the Layers panel
    Row(LayerId, Part),
    /// A control by its name in the access tree
    Named(String),
    /// An item of what the step before opened: the spot `menu <name>`, else the control of that name nearest it
    Item(String),
    /// The slider of this label, where its track holds this value
    Slider(String, f32),
    /// A point of a layer's row, this far down it (a folder's row away from its middle)
    RowAt(LayerId, f32),
    /// Just under a layer's row, in the list's empty room
    Under(LayerId),
    /// A point of the 3D view, in the view's own pixels
    View(egui::Vec2),
    /// A point of the 2D view, in texture coordinates
    Uv(f32, f32),
    /// Where the pointer already is
    Here,
}

/// What a step does there
#[derive(Clone, Debug)]
pub(super) enum Do {
    Click(Mods),
    Double,
    /// A right click, for the place's own menu
    Context,
    Type(String),
    /// A key, with the keys it shows beside the pointer
    Key(Key, Mods, String),
    /// Pressed here with these keys held, dragged to the other place, let go
    Drag(Mods, Box<At>),
    /// Pressed here, dragged through each place in turn, let go: a brush stroke
    Trace(Vec<At>),
    /// A click with a key held down, shown beside the pointer (`R` to pick a layer, `V` for the clone source)
    HoldClick(Key, String),
    /// The pointer rests on the place without a click: what it shows is already so
    Look,
    /// Esc while a menu the way opened still shows
    Shut,
}

#[derive(Clone, Debug)]
pub(super) struct Step {
    at: At,
    act: Do,
    done: bool,
    /// Where it was last found on screen, kept once it is done
    rect: Option<Rect>,
    /// Where a drag ends, kept once it is pressed
    to: Option<Rect>,
    /// Where a stroke goes, kept once it is pressed
    path: Vec<Pos2>,
}

impl Step {
    pub(super) fn new(at: At, act: Do) -> Self {
        Self { at, act, done: false, rect: None, to: None, path: Vec::new() }
    }

    pub(super) fn click(at: At) -> Self {
        Self::new(at, Do::Click(Mods::default()))
    }

    pub(super) fn key(key: Key, mods: Mods, shown: &str) -> Self {
        Self::new(At::Here, Do::Key(key, mods, shown.to_owned()))
    }

    pub(super) fn context(at: At) -> Self {
        Self::new(at, Do::Context)
    }

    pub(super) fn drag(from: At, to: At) -> Self {
        Self::new(from, Do::Drag(Mods::default(), Box::new(to)))
    }
}

/// What the command does, run once and taken back before the window does it
struct Expected {
    before: Trial,
    /// The session as the trial run left it, for the command's own values
    after: Trial,
    view: Value,
    reply: Value,
}

/// The command being done through the window
pub(crate) struct Live {
    id: usize,
    command: String,
    params: Value,
    steps: Vec<Step>,
    expected: Option<Expected>,
    /// Why it runs as it is, when it has no way through the window
    noroute: Option<String>,
    /// Why it runs at once, without its show: its clicks would break what the person is doing
    hushed: Option<String>,
    hover_until: f64,
    resting: Option<usize>,
    shown_until: f64,
    clicked_at: Option<(Pos2, f64)>,
    searching: u16,
    held_on: Option<(usize, f64)>,
    typed: usize,
    pressed: bool,
    quiet: u8,
    moved_to: Option<Pos2>,
    /// The key held for a click with a key, until it is let go
    holding: Option<Key>,
    hold: bool,
    request: Option<ControlRequest>,
    finished_at: Option<f64>,
    failed: Option<String>,
    rung: Option<usize>,
    shut: u8,
    next_char: f64,
    ringing: Option<(usize, Pos2, f64)>,
    key_shown: Option<(usize, f64)>,
    sought: Option<(usize, f64)>,
    last_at: Option<(Pos2, f64)>,
    arrived: Option<(usize, f64)>,
    drawn: bool,
    stall: Option<(usize, Option<Pos2>, f64)>,
    stalled: Option<(usize, f64)>,
    timings: Vec<Timing>,
    began: f64,
    dwell: u8,
    /// The history's depth when the command came, to tell its change from none
    revision: shared::Depth,
    /// A value is set by a click on a slider's track, a little off what was asked
    dragged: bool,
}

impl Live {
    /// The pointer has done its part and the window's result is being checked: the next request waits.
    pub(crate) fn answering(&self) -> bool {
        self.request.is_some()
    }
}

/// One command's outcome, for the recording's count
#[derive(Clone, Debug)]
pub struct Outcome {
    pub command: String,
    /// `ROUTED`, `NOROUTE`, `MISMATCH`, `QUIET`, `REFUSED`, `STOPPED` or `RESUMED`
    pub outcome: &'static str,
    pub why: String,
}

/// A pick's time under the pointer before its click (`HOLD`), or the longest the pointer stood in a way with nothing
/// given to the window (`WAIT`), in seconds of input time
#[derive(Clone, Debug)]
pub struct Timing {
    pub command: String,
    pub step: String,
    pub what: &'static str,
    pub seconds: f64,
    /// The pick was still drawn when it was clicked
    pub drawn: bool,
}

/// Where the command being done through the window is, for a recording's log
pub(crate) fn trace(app: &TextureCraftApp, ctx: &Context) -> String {
    let idle = WindowHost::of(ctx).injected_idle();
    let Some(live) = app.agent_live.as_ref() else { return format!("idle={idle} no command") };
    let next = live.steps.iter().position(|step| !step.done);
    let step = next.and_then(|i| live.steps.get(i));
    format!(
        "idle={idle} {} step {next:?} of {} {:?} {:?} at {:?} pressed={} answering={} noroute={:?} failed={:?}",
        live.command,
        live.steps.len(),
        step.map(|step| &step.at),
        step.map(|step| &step.act),
        step.and_then(|step| step.rect),
        live.pressed,
        live.request.is_some(),
        live.noroute,
        live.failed,
    )
}

/// Starts, steps and ends the command being done through the window: once a frame, before the pointer is told where
/// to go
pub(crate) fn drive(app: &mut TextureCraftApp, ctx: &Context) {
    if let Some(mut live) = app.agent_live.take() {
        fade_ring(app, ctx, &mut live);
        watch(app, ctx, &mut live);
        app.agent_timings.append(&mut live.timings);
        app.agent_live = Some(live);
    }
    if app.agent_live.as_ref().is_some_and(|live| live.request.is_some()) {
        return;
    }
    let acting = pointer::acting(ctx);
    let fresh = acting.as_ref().is_some_and(|(id, ..)| app.agent_live.as_ref().is_none_or(|live| live.id != *id));
    if fresh && let Some((id, command, params)) = acting {
        WindowHost::of(ctx).keep_access_tree();
        let refused = shared::refusal(app, &command, &params);
        let mut live = start(app, ctx, id, command, params);
        if let Some(why) = refused {
            live.noroute = Some(why);
        }
        if live.noroute.is_none()
            && let Some(why) = shared::clash(app, ctx)
        {
            live.hushed = Some(why);
            pointer::quiet(ctx);
        } else if live.noroute.is_none() {
            craft_ui::runtime::overlay::close_popups(ctx);
        }
        app.agent_live = Some(Box::new(live));
    }
    let Some(mut live) = app.agent_live.take() else { return };
    if std::mem::take(&mut live.hold) {
        pointer::pause(ctx);
    }
    if live.noroute.is_none() && live.hushed.is_none() && step(app, ctx, &mut live) {
        live.stall = None;
    }
    app.agent_live = Some(live);
}

/// A click's ring shows only while what it clicked does
fn fade_ring(app: &TextureCraftApp, ctx: &Context, live: &mut Live) {
    let Some((i, at, when)) = live.ringing else { return };
    let shown = ctx.input(|input| input.time) - when;
    if shown > RING_SHOWN || live.pressed {
        live.ringing = None;
        return;
    }
    if shown < RING_LEAST && !in_popup(ctx, at) {
        return;
    }
    let Some(step) = live.steps.get(i) else { return };
    let before = i.checked_sub(1).and_then(|b| live.steps[b].rect);
    if place(app, ctx, &step.at, before).is_some_and(|rect| rect.expand(12.0).contains(at)) {
        return;
    }
    live.ringing = None;
    pointer::unring(ctx);
}

const RING_SHOWN: f64 = 0.7;
const RING_LEAST: f64 = 0.35;

/// The way through the window for a command, and what it should come to
fn start(app: &mut TextureCraftApp, ctx: &Context, id: usize, command: String, params: Value) -> Live {
    let mut live = Live {
        id,
        command,
        params,
        steps: Vec::new(),
        expected: None,
        noroute: None,
        hushed: None,
        hover_until: 0.0,
        resting: None,
        shown_until: 0.0,
        clicked_at: None,
        searching: 0,
        held_on: None,
        typed: 0,
        pressed: false,
        quiet: 0,
        moved_to: None,
        holding: None,
        hold: false,
        request: None,
        finished_at: None,
        failed: None,
        rung: None,
        shut: 0,
        next_char: 0.0,
        ringing: None,
        key_shown: None,
        sought: None,
        last_at: None,
        arrived: None,
        drawn: false,
        stall: None,
        stalled: None,
        timings: Vec::new(),
        began: ctx.input(|input| input.time),
        dwell: 0,
        revision: app.session.history_depth(),
        dragged: false,
    };
    if reads(&live.command) {
        live.noroute = Some("it only reads".to_owned());
        return live;
    }
    if !routes::known(&live.command) {
        live.noroute = Some("no way through the window for this command".to_owned());
        return live;
    }
    let expected = match dry_run(app, &live.command, &live.params) {
        Ok(expected) => expected,
        Err(error) => {
            live.noroute = Some(format!("the command fails: {error}"));
            return live;
        }
    };
    // The way is planned on the session as it is, knowing what the command makes
    let made = routes::Made { after: &expected.after.doc().project, reply: &expected.reply };
    match routes::steps(app, &live.command, &live.params, &made) {
        Ok(steps) if !steps.is_empty() => live.steps = steps,
        Ok(_) => live.noroute = Some("no way through the window for these values".to_owned()),
        Err(why) => live.noroute = Some(why),
    }
    live.dragged = live.steps.iter().any(|step| matches!(step.at, At::Slider(..)) || matches!(step.act, Do::Drag(mods, _) if mods.alt));
    live.expected = Some(expected);
    live
}

/// Runs the command on the session and takes it back: the result the window must come to, and its answer
fn dry_run(app: &mut TextureCraftApp, command: &str, params: &Value) -> Result<Expected, String> {
    let before = app.session.trial();
    let reply = texturecraft_engine::execute(&mut app.session, command, params).map_err(|e| e.to_string());
    let after = app.session.trial();
    let view = app.session.trial_view(before.doc());
    app.session.take_back(before.clone()).map_err(|e| e.to_string())?;
    let reply = reply?;
    Ok(Expected { before, after, view, reply })
}

/// Where step `at` is on screen now: a control's box, or a point. `before` is where the step before it was.
fn place(app: &TextureCraftApp, ctx: &Context, at: &At, before: Option<Rect>) -> Option<Rect> {
    let point = |at: Pos2| Rect::from_center_size(at, Vec2::ZERO);
    match at {
        At::Spot(name) => spot(ctx, name),
        At::Row(id, part) => row_part(ctx, *id, *part),
        At::RowAt(id, down) => row_part(ctx, *id, Part::Row).map(|row| point(egui::pos2(row.center().x, row.top() + row.height() * down))),
        At::Under(id) => row_part(ctx, *id, Part::Row).map(|row| point(row.center() + egui::vec2(0.0, row.height() * 0.8))),
        At::Named(name) => find(ctx, name, None),
        At::Item(name) => spot(ctx, &format!("menu {name}")).or_else(|| find(ctx, name, before)),
        At::Slider(label, value) => slider(ctx, label).map(|slider| point(slider_at(&slider, *value))),
        At::View(at) => {
            let view = app.viewport_rect;
            let pixels = egui::vec2(app.session.viewport.x, app.session.viewport.y).max(Vec2::splat(1.0));
            let on = view.min + *at * (view.size() / pixels);
            view.contains(on).then(|| point(on))
        }
        At::Uv(u, v) => uv_view(ctx).map(|map| point(map.to_screen(*u, *v))),
        At::Here => None,
    }
}

/// Whether a step's place is in the 3D or 2D view, where the pointer never lights anything
fn in_view(at: &At) -> bool {
    matches!(at, At::View(_) | At::Uv(..))
}

/// The pointer's stops for the steps that have a place
pub(crate) fn stops(app: &TextureCraftApp, ctx: &Context) -> Vec<Stop> {
    let Some(live) = app.agent_live.as_ref().filter(|live| live.noroute.is_none() && live.hushed.is_none() && live.request.is_none()) else {
        return Vec::new();
    };
    let mut before = None;
    let mut out = Vec::new();
    for step in &live.steps {
        let found = if step.done || live.pressed { step.rect } else { place(app, ctx, &step.at, before.or(step.rect)) };
        let stop = match (&step.act, found) {
            (_, None) if matches!(step.at, At::Here) => None,
            (Do::Drag(_, to), Some(rect)) => {
                let end = if step.done || live.pressed { step.to } else { place(app, ctx, to, Some(rect)) };
                if end.is_some_and(|end| end.center().distance(rect.center()) < 1.0) {
                    continue;
                }
                Some(end.map_or_else(|| Stop::Missing(name_of(to)), |end| Stop::Drag(vec![rect.center(), end.center()])))
            }
            (Do::Trace(rest), Some(rect)) => {
                let path = if step.done || live.pressed {
                    step.path.clone()
                } else {
                    std::iter::once(rect.center()).chain(rest.iter().filter_map(|at| place(app, ctx, at, None).map(|r| r.center()))).collect()
                };
                Some(Stop::Trace(path))
            }
            (Do::Type(_) | Do::Look | Do::Key(..), Some(rect)) => Some(Stop::Hop(rect.center())),
            (Do::Key(..), None) => None,
            (_, Some(rect)) if in_view(&step.at) => Some(Stop::Click(rect.center())),
            (_, Some(rect)) if rect.area() > 0.0 => Some(Stop::Press(rect)),
            (_, Some(rect)) => Some(Stop::Click(rect.center())),
            (_, None) => Some(Stop::Later(name_of(&step.at))),
        };
        before = found.or(step.rect).or(before);
        out.extend(stop);
    }
    out
}

fn name_of(at: &At) -> String {
    match at {
        At::Spot(name) | At::Named(name) | At::Item(name) => name.clone(),
        At::Slider(label, _) => label.clone(),
        other => format!("{other:?}"),
    }
}

/// The keys the step being worked shows beside the pointer
pub(crate) fn keys(app: &TextureCraftApp) -> Option<Keys> {
    let live = app.agent_live.as_ref()?;
    let only_keys = live.steps.iter().all(|step| matches!(step.act, Do::Key(..) | Do::Shut));
    let i = live.steps.iter().position(|step| !step.done);
    let step = match i {
        Some(i) => &live.steps[i],
        None if only_keys => live.steps.last()?,
        None => return None,
    };
    let held = |mods: &Mods| {
        let mut keys = Vec::new();
        if mods.cmd || mods.ctrl {
            keys.push("Ctrl");
        }
        if mods.alt {
            keys.push("Alt");
        }
        if mods.shift {
            keys.push("Shift");
        }
        (!keys.is_empty()).then(|| Keys::brief(keys.join("+")))
    };
    let on = i.is_some() && (live.resting == i || live.pressed || live.arrived.is_some_and(|(step, _)| Some(step) == i));
    match &step.act {
        Do::Key(_, _, shown) => Some(Keys::brief(shown.clone())),
        Do::Shut => Some(Keys::brief("Esc")),
        Do::HoldClick(_, shown) if on => Some(Keys::brief(shown.clone())),
        Do::Click(mods) | Do::Drag(mods, _) if on => held(mods),
        _ => None,
    }
}

/// Frames the window gets after a click or a key before the next step
const QUIET: u8 = 3;
/// How long the pointer rests on a menu item before it clicks it, in seconds
const HOVER: f64 = 0.5;
const DOUBLE_CLICK: f64 = 0.45;
/// How long the pointer rests on another pick before it clicks it
const PICK: f64 = 0.45;
const KEY_LEAD: f64 = 0.2;
const RING_LEAD: f64 = 0.25;
const REPEAT: f64 = 0.25;
/// The least time a step is looked for before the way is given up, in seconds
const SEEK: f64 = 3.0;
const TYPE_PACE: f64 = 0.03;
const SHOWN: f64 = 0.4;
/// Frames the pointer rests on a drag's start once pressed
const PRESS: u8 = 6;
const STEADY: f64 = 0.3;
const HELD_AT_MOST: f64 = 3.0;
const SETTLE: f64 = 0.8;
/// How often a list is scrolled towards a row it does not show, in frames
const SCROLL_EVERY: u16 = 4;
/// How far one scroll goes, in points
const SCROLL_STEP: f32 = 90.0;

/// How many of the pointer's stops the steps up to step `i` make, as [`stops`] gives them
fn stop_after(live: &Live, i: usize) -> usize {
    live.steps
        .iter()
        .take(i + 1)
        .map(|step| {
            let none = step.rect.is_none() && (matches!(step.at, At::Here) || matches!(step.act, Do::Key(..) | Do::Shut));
            usize::from(!none)
        })
        .sum()
}

/// Holds the pointer's show while the window has not taken step `i`
fn hold_for(ctx: &Context, live: &mut Live, i: usize, still: bool) {
    let clicks = matches!(live.steps[i].act, Do::Click(_) | Do::Double | Do::Context | Do::Look | Do::HoldClick(..));
    let stop = pointer::stop_now(ctx);
    let own = clicks && stop.is_some_and(|now| now + 1 == stop_after(live, i)) && live.steps[i].rect.is_some_and(|rect| on_it(ctx, rect, still).is_some());
    let ahead = stop.is_some_and(|now| now >= stop_after(live, i));
    if own || ahead {
        let now = ctx.input(|input| input.time);
        let since = match live.held_on {
            Some((step, since)) if step == i => since,
            _ => {
                live.held_on = Some((i, now));
                now
            }
        };
        if now - since < HELD_AT_MOST {
            pointer::pause(ctx);
        }
    }
}

/// Does the next step when the pointer is on it; true when it gave the window input
fn step(app: &TextureCraftApp, ctx: &Context, live: &mut Live) -> bool {
    let mut before = None;
    let pressed = live.pressed;
    for step in &mut live.steps {
        if !step.done && !pressed {
            let found = place(app, ctx, &step.at, before.or(step.rect));
            if found.is_some() {
                step.rect = found;
            }
            match &step.act {
                Do::Drag(_, to) => {
                    if let Some(end) = place(app, ctx, to, step.rect) {
                        step.to = Some(end);
                    }
                }
                Do::Trace(rest) => {
                    if let Some(first) = step.rect {
                        let path: Vec<Pos2> = std::iter::once(first.center()).chain(rest.iter().filter_map(|at| place(app, ctx, at, None).map(|r| r.center()))).collect();
                        if path.len() == rest.len() + 1 {
                            step.path = path;
                        }
                    }
                }
                _ => {}
            }
        }
        before = step.rect.or(before);
    }
    let Some(i) = live.steps.iter().position(|step| !step.done) else { return false };
    let still = steady(ctx, live);
    hold_for(ctx, live, i, still);
    if live.quiet > 0 {
        live.quiet -= 1;
        return false;
    }
    if ctx.input(|input| input.time) < live.shown_until {
        pointer::pause(ctx);
        ctx.request_repaint();
        return false;
    }
    let host = WindowHost::of(ctx);
    let (act, rect) = (live.steps[i].act.clone(), live.steps[i].rect);
    if let Some(waits) = search(ctx, &host, live, i) {
        return waits;
    }
    if rect.is_some() {
        live.searching = 0;
    }
    let rests = rests(ctx, live, i);
    if rests && let Some(at) = rect.and_then(|rect| on_it(ctx, rect, still)) {
        if live.resting != Some(i) {
            host.inject_move(ViewportId::ROOT, at, Mods::default(), 0.0);
            live.resting = Some(i);
            let rest = if matches!(live.steps[i].at, At::Item(_)) { HOVER } else { PICK };
            live.hover_until = ctx.input(|i| i.time) + rest;
            pointer::pause(ctx);
            return true;
        }
        let now = ctx.input(|i| i.time);
        if now < live.hover_until {
            if matches!(act, Do::Click(_)) && live.rung != Some(i) && now >= live.hover_until - RING_LEAD {
                pointer::clicked(ctx, at);
                live.rung = Some(i);
            }
            pointer::pause(ctx);
            ctx.request_repaint();
            return false;
        }
    }
    if let Some(why) = lost_field(ctx, live, i) {
        give_up(live, why);
        return false;
    }
    if matches!(act, Do::Click(_) | Do::Double | Do::Drag(..) | Do::Trace(_))
        && let (Some((spot, when)), Some(rect)) = (live.clicked_at, rect)
        && spot.distance(rect.center()) < 8.0
        && ctx.input(|i| i.time) < when + DOUBLE_CLICK
    {
        pointer::pause(ctx);
        ctx.request_repaint();
        return false;
    }
    let given = match act {
        Do::Click(mods) => rect.and_then(|rect| on_it(ctx, rect, still)).map(|at| {
            host.inject_click(ViewportId::ROOT, at, PointerButton::Primary, 1, mods, false);
            if live.rung != Some(i) {
                pointer::clicked(ctx, at);
            }
            if rests {
                picked(ctx, live, i);
            }
            clicked(ctx, live, i, at);
        }),
        Do::HoldClick(key, _) => rect.and_then(|rect| on_it(ctx, rect, still)).map(|at| {
            if live.holding.is_none() {
                host.inject_hold(ViewportId::ROOT, key);
                live.holding = Some(key);
                live.quiet = QUIET;
                pointer::pause(ctx);
                return;
            }
            host.inject_click(ViewportId::ROOT, at, PointerButton::Primary, 1, Mods::default(), false);
            host.inject_let_go(ViewportId::ROOT, key);
            live.holding = None;
            pointer::clicked(ctx, at);
            picked(ctx, live, i);
            clicked(ctx, live, i, at);
        }),
        Do::Context => rect.and_then(|rect| on_it(ctx, rect, still)).map(|at| {
            host.inject_click(ViewportId::ROOT, at, PointerButton::Secondary, 1, Mods::default(), false);
            pointer::right_clicked(ctx, at);
            live.steps[i].done = true;
            live.hold = true;
            live.quiet = QUIET;
        }),
        Do::Double => rect.and_then(|rect| on_it(ctx, rect, still)).map(|at| {
            host.inject_click(ViewportId::ROOT, at, PointerButton::Primary, 2, Mods::default(), false);
            pointer::clicked_times(ctx, at, 2);
            live.clicked_at = Some((at, ctx.input(|i| i.time)));
            live.steps[i].done = true;
            live.hold = true;
            live.quiet = QUIET;
        }),
        Do::Drag(mods, _) => match (rect, live.steps[i].to) {
            (Some(from), Some(to)) => drag(&host, ctx, live, i, &[from.center(), to.center()], mods, false),
            _ => None,
        },
        Do::Trace(_) => {
            let path = live.steps[i].path.clone();
            if path.len() >= 2 { drag(&host, ctx, live, i, &path, Mods::default(), false) } else { None }
        }
        Do::Type(text) => (live.typed > 0 || rect.is_none_or(|rect| landed(ctx, rect.center()))).then(|| {
            type_next(ctx, &host, live, i, &text);
            pointer::pause(ctx);
        }),
        Do::Key(..) if rect.is_some_and(|rect| !landed(ctx, rect.center())) => None,
        Do::Key(..) if i == 0 && key_lead(ctx, live, i) => None,
        Do::Key(key, mods, _) => {
            host.inject_key(ViewportId::ROOT, key, mods, false);
            live.steps[i].done = true;
            live.hold = true;
            live.quiet = QUIET;
            if live.steps.get(i + 1).is_some_and(|next| matches!(next.act, Do::Key(again, ..) if again == key)) {
                live.shown_until = ctx.input(|input| input.time) + REPEAT;
            }
            Some(())
        }
        Do::Look => rect.and_then(|rect| on_it(ctx, rect, still)).map(|_| {
            picked(ctx, live, i);
            live.steps[i].done = true;
        }),
        Do::Shut => shut(ctx, &host, live, i).then_some(()),
    };
    given.is_some()
}

/// A click given at `at`: its ring shows while what it clicked does, and the window takes it before the next step
fn clicked(ctx: &Context, live: &mut Live, i: usize, at: Pos2) {
    let now = ctx.input(|i| i.time);
    live.ringing = Some((i, at, now));
    live.clicked_at = Some((at, now));
    live.steps[i].done = true;
    live.hold = true;
    live.quiet = QUIET;
}

/// A drag along `path`: pressed where the pointer lands on its start, moved with the pointer, let go at its end
fn drag(host: &WindowHost, ctx: &Context, live: &mut Live, i: usize, path: &[Pos2], mods: Mods, ending: bool) -> Option<()> {
    let (Some(from), Some(to)) = (path.first().copied(), path.last().copied()) else { return None };
    let at = now_at(ctx).0;
    if !live.pressed && path.len() == 2 && from.distance(to) < 1.0 {
        live.steps[i].done = true;
        return Some(());
    }
    if !live.pressed {
        if let Some((spot, when)) = live.clicked_at
            && spot.distance(from) < 8.0
            && ctx.input(|i| i.time) < when + DOUBLE_CLICK
        {
            pointer::pause(ctx);
            ctx.request_repaint();
            return None;
        }
        let on_the_way = at.is_some_and(|at| landed(ctx, from) || (path.len() == 2 && along(from, to, at)));
        on_the_way.then(|| {
            host.inject_click(ViewportId::ROOT, from, PointerButton::Primary, 1, mods, true);
            pointer::clicked(ctx, from);
            live.pressed = true;
            live.moved_to = Some(from);
            live.dwell = PRESS;
            pointer::pause(ctx);
        })?;
        return Some(());
    }
    if live.dwell > 0 && !ending {
        live.dwell -= 1;
        pointer::pause(ctx);
        return None;
    }
    let at = at.unwrap_or(to);
    let past = pointer::stop_now(ctx).is_some_and(|now| now >= stop_after(live, i));
    let moved = !past && live.moved_to.is_none_or(|last| last.distance(at) > 0.5);
    if moved {
        host.inject_move(ViewportId::ROOT, at, mods, 0.0);
        live.moved_to = Some(at);
    }
    if landed(ctx, to) || ending || past {
        if live.moved_to.is_none_or(|last| last.distance(to) > 0.5) {
            host.inject_move(ViewportId::ROOT, to, mods, 0.0);
        }
        host.inject_release(ViewportId::ROOT, Some(to), Released::Button(PointerButton::Primary));
        live.pressed = false;
        live.steps[i].done = true;
        live.hold = true;
        live.quiet = QUIET;
        live.clicked_at = Some((to, ctx.input(|i| i.time)));
        return Some(());
    }
    moved.then_some(())
}

fn along(from: Pos2, to: Pos2, at: Pos2) -> bool {
    let line = to - from;
    let length = line.length();
    if length < 1.0 {
        return false;
    }
    let ahead = (at - from).dot(line) / length;
    let off = ((at - from) - line * (ahead / length)).length();
    ahead > 0.0 && ahead <= length && off < 2.0
}

/// Where the pointer clicks `rect`: its centre once the pointer landed there, or where the pointer stands on it
fn on_it(ctx: &Context, rect: Rect, steady: bool) -> Option<Pos2> {
    if landed(ctx, rect.center()) {
        return Some(rect.center());
    }
    now_at(ctx).0.filter(|now| steady && rect.shrink(2.0).contains(*now))
}

fn steady(ctx: &Context, live: &mut Live) -> bool {
    let now = ctx.input(|input| input.time);
    match (now_at(ctx).0, live.last_at) {
        (Some(at), Some((was, since))) if at == was => now - since >= STEADY,
        (at, _) => {
            live.last_at = at.map(|at| (at, now));
            false
        }
    }
}

/// Measures the way as it goes, once a frame
fn watch(app: &TextureCraftApp, ctx: &Context, live: &mut Live) {
    if live.noroute.is_some() || live.hushed.is_some() {
        return;
    }
    let Some(i) = live.steps.iter().position(|step| !step.done) else { return };
    let now = ctx.input(|input| input.time);
    let at = now_at(ctx).0;
    let before = live.steps[..i].iter().rev().find_map(|step| step.rect);
    let found = place(app, ctx, &live.steps[i].at, before.or(live.steps[i].rect));
    live.drawn = found.is_some();
    let on = at.zip(found.or(live.steps[i].rect)).is_some_and(|(at, rect)| rect.expand(2.0).contains(at));
    match live.arrived {
        Some((step, _)) if step == i && on => {}
        _ => live.arrived = on.then_some((i, now)),
    }
    match live.stall {
        Some((step, was, since)) if step == i && was == at => {
            let waited = now - since;
            if live.stalled.is_none_or(|(_, most)| waited > most) {
                live.stalled = Some((i, waited));
            }
        }
        _ => live.stall = Some((i, at, now)),
    }
}

/// A pick clicked: how long it stood under the pointer, and whether it still showed
fn picked(ctx: &Context, live: &mut Live, i: usize) {
    let now = ctx.input(|input| input.time);
    let seconds = live.arrived.filter(|(step, _)| *step == i).map_or(0.0, |(_, since)| now - since);
    let step = name_of(&live.steps[i].at);
    live.timings.push(Timing { command: live.command.clone(), step, what: "HOLD", seconds, drawn: live.drawn });
}

/// Whether step `i`'s click rests on its place, lit, before it clicks: a menu's item, a click with a key held, the
/// way's last click
fn rests(ctx: &Context, live: &Live, i: usize) -> bool {
    let open = craft_ui::runtime::overlay::any_open(ctx, craft_ui::runtime::overlay::OpenFilter::Keys);
    let last = live.steps.iter().skip(i + 1).all(|step| step.done);
    let leads_on = live.steps.get(i + 1).is_some_and(|next| matches!(next.act, Do::Type(_) | Do::Key(..)) || matches!(next.at, At::Item(_)));
    let held = matches!(live.steps[i].act, Do::Click(mods) if mods.shift || mods.cmd || mods.ctrl || mods.alt);
    let view = in_view(&live.steps[i].at);
    matches!(live.steps[i].act, Do::Look | Do::HoldClick(..))
        || held
        || matches!(live.steps[i].act, Do::Click(_)) && !view && (matches!(live.steps[i].at, At::Item(_)) || last || (open && !leads_on))
}

fn key_lead(ctx: &Context, live: &mut Live, i: usize) -> bool {
    let now = ctx.input(|input| input.time);
    if live.key_shown.is_none_or(|(step, _)| step != i) {
        live.key_shown = Some((i, now));
    }
    let waiting = live.key_shown.is_some_and(|(_, since)| now - since < KEY_LEAD);
    if waiting {
        pointer::pause(ctx);
        ctx.request_repaint();
    }
    waiting
}

/// Esc while a menu still shows, a few presses at most; done once none shows
fn shut(ctx: &Context, host: &WindowHost, live: &mut Live, i: usize) -> bool {
    if live.quiet > 0 {
        live.quiet -= 1;
        ctx.request_repaint();
        return false;
    }
    if !host.injected_idle() {
        ctx.request_repaint();
        return false;
    }
    let open = craft_ui::runtime::overlay::any_open(ctx, craft_ui::runtime::overlay::OpenFilter::Keys);
    if !open || live.shut >= 4 {
        live.shut = 0;
        live.steps[i].done = true;
        return false;
    }
    host.inject_key(ViewportId::ROOT, Key::Escape, Mods::default(), false);
    live.shut += 1;
    live.hold = true;
    live.quiet = QUIET * 2;
    live.shown_until = ctx.input(|input| input.time) + REPEAT;
    true
}

/// Types the next character of a step's text, at a person's pace
fn type_next(ctx: &Context, host: &WindowHost, live: &mut Live, i: usize, text: &str) {
    let now = ctx.input(|input| input.time);
    if now < live.next_char {
        ctx.request_repaint();
        return;
    }
    live.next_char = now + TYPE_PACE;
    if let Some(c) = text.chars().nth(live.typed) {
        host.inject_text(ViewportId::ROOT, &c.to_string());
    }
    live.typed += 1;
    if live.typed >= text.chars().count() {
        live.typed = 0;
        live.steps[i].done = true;
        if live.steps.get(i + 1).is_some() {
            live.shown_until = ctx.input(|input| input.time) + SHOWN;
        }
    }
}

/// A place the step before brings on screen and that does not show yet: the show waits for it a while, and a row the
/// Layers list lays out out of view is scrolled to with the wheel. `None` once it shows.
fn search(ctx: &Context, host: &WindowHost, live: &mut Live, i: usize) -> Option<bool> {
    let step = &live.steps[i];
    let typed = matches!(step.act, Do::Type(_) | Do::Key(..)) || matches!(step.at, At::Here);
    let now = ctx.input(|input| input.time);
    if live.sought.is_none_or(|(step, _)| step != i) {
        live.sought = Some((i, now));
    }
    let waited = live.sought.is_some_and(|(_, since)| now - since >= SEEK);
    if typed || step.rect.is_some() || (i > 0 && !live.steps[i - 1].done) || (waited && live.searching >= 90) {
        return None;
    }
    live.searching += 1;
    // A row out of the list's view: the wheel over the list brings it, a step at a time
    if let At::Row(id, part) = step.at
        && live.searching.is_multiple_of(SCROLL_EVERY)
        && let Some(list) = spot(ctx, "layers_list")
        && let Some(row) = laid(ctx, id, part).or_else(|| laid(ctx, id, Part::Row))
    {
        let up = row.center().y < list.center().y;
        host.inject_wheel(ViewportId::ROOT, list.center(), Vec2::new(0.0, if up { SCROLL_STEP } else { -SCROLL_STEP }), egui::MouseWheelUnit::Point, Mods::default());
    }
    pointer::pause(ctx);
    Some(true)
}

/// Whether a menu, list or dialog opened over the window shows at `at`
fn in_popup(ctx: &Context, at: Pos2) -> bool {
    ctx.layer_id_at(at).is_some_and(|layer| layer.order != egui::Order::Background)
}

fn give_up(live: &mut Live, why: String) {
    live.failed = Some(why);
    live.typed = 0;
    live.steps.iter_mut().for_each(|step| step.done = true);
}

/// Why step `i`, text or a key for the field a step before clicked, must not be given: no field has the keyboard
fn lost_field(ctx: &Context, live: &Live, i: usize) -> Option<String> {
    let step = live.steps.get(i)?;
    let typing = matches!(step.act, Do::Type(_)) || matches!(step.act, Do::Key(Key::A, mods, _) if mods.cmd);
    let ends = matches!(step.act, Do::Key(Key::Enter, ..)) && matches!(live.steps.get(i.wrapping_sub(1)).map(|b| &b.act), Some(Do::Type(_)));
    if !(typing || ends) || !matches!(step.at, At::Here) {
        return None;
    }
    (!ctx.egui_wants_keyboard_input()).then(|| "no text field has the keyboard".to_owned())
}

/// A step left once the pointer's show is over: typed, pressed or let go where the pointer stands
fn rest(ctx: &Context, host: &WindowHost, live: &mut Live, i: usize) -> bool {
    if let Some(why) = lost_field(ctx, live, i) {
        give_up(live, why);
        return false;
    }
    match live.steps[i].act.clone() {
        Do::Type(text) => type_next(ctx, host, live, i, &text),
        Do::Key(key, mods, _) => {
            host.inject_key(ViewportId::ROOT, key, mods, false);
            live.steps[i].done = true;
        }
        Do::Drag(mods, _) if live.pressed => {
            let path = [live.steps[i].rect.unwrap_or(Rect::NOTHING).center(), live.steps[i].to.unwrap_or(Rect::NOTHING).center()];
            let _ = drag(host, ctx, live, i, &path, mods, true);
        }
        Do::Trace(_) if live.pressed => {
            let path = live.steps[i].path.clone();
            let _ = drag(host, ctx, live, i, &path, Mods::default(), true);
        }
        Do::Click(mods) => match live.steps[i].rect.and_then(|rect| on_it(ctx, rect, true)) {
            Some(at) => {
                picked(ctx, live, i);
                host.inject_click(ViewportId::ROOT, at, PointerButton::Primary, 1, mods, false);
                pointer::clicked(ctx, at);
                live.steps[i].done = true;
            }
            None => live.failed = Some(format!("the pointer never got to {}", name_of(&live.steps[i].at))),
        },
        Do::Shut => {
            shut(ctx, host, live, i);
        }
        Do::Look => live.steps[i].done = true,
        _ => live.failed = Some(format!("the pointer never got to {}", name_of(&live.steps[i].at))),
    }
    if live.failed.is_some() {
        live.steps.iter_mut().for_each(|step| step.done = true);
    }
    live.failed.is_none()
}

/// Takes a request the pointer has done its part of: a command done through the window is answered once the window's
/// result is checked ([`finish`]); any other request comes back to be run as it is.
pub(crate) fn claim(app: &mut TextureCraftApp, request: ControlRequest) -> Option<ControlRequest> {
    let Some((command, params)) = agent_command(&request) else { return Some(request) };
    if command == pointer::RESUME {
        return Some(request);
    }
    let ours = app.agent_live.as_ref().is_some_and(|live| live.request.is_none() && live.command == command && live.params == params);
    if !ours {
        if !reads(&command) {
            note(app, &command, "NOROUTE", &format!("not acted out ({params})"));
        }
        return Some(request);
    }
    let mut live = app.agent_live.take()?;
    if reads(&command) {
        return Some(request);
    }
    if let Some(why) = live.hushed.take() {
        note(app, &command, "QUIET", &why);
        return Some(request);
    }
    if let Some(why) = live.noroute.take() {
        note(app, &command, "NOROUTE", &format!("{why} ({params})"));
        return Some(request);
    }
    live.request = Some(request);
    app.agent_live = Some(live);
    None
}

/// Whether a command only reads, as the pointer leaves it alone
fn reads(command: &str) -> bool {
    let last = command.rsplit('.').next().unwrap_or(command);
    ["inspect", "list", "get", "find", "describe", "info", "read", "query", "measure", "state", "history", "histogram", "layersAt", "parts"]
        .iter()
        .any(|word| last.starts_with(word))
}

/// The command and its values of an agent's request that runs one
pub(super) fn agent_command(request: &ControlRequest) -> Option<(String, Value)> {
    if !matches!(request.method.as_str(), "command.run" | "ui.menu.invoke") {
        return None;
    }
    let p = &request.params;
    let command = p.get("id").and_then(Value::as_str)?;
    Some((command.to_owned(), p.get("params").cloned().unwrap_or(Value::Null)))
}

pub(super) fn note(app: &mut TextureCraftApp, command: &str, outcome: &'static str, why: &str) {
    log::info!("agent pointer {outcome} {command}: {why}");
    app.agent_outcomes.push(Outcome { command: command.to_owned(), outcome, why: why.to_owned() });
}

/// Finishes a command whose request the pointer handed over: the steps that need no more pointer, then the check, then
/// the answer
pub(crate) fn finish(app: &mut TextureCraftApp, ctx: &Context) {
    let Some(mut live) = app.agent_live.take_if(|live| live.request.is_some()) else { return };
    let host = WindowHost::of(ctx);
    if !host.injected_idle() {
        app.agent_live = Some(live);
        return;
    }
    if let Some(i) = live.steps.iter().position(|step| !step.done) {
        if rest(ctx, &host, &mut live, i) {
            live.stall = None;
        }
        app.agent_timings.append(&mut live.timings);
        app.agent_live = Some(live);
        ctx.request_repaint();
        return;
    }
    let now = ctx.input(|input| input.time);
    let since = *live.finished_at.get_or_insert(now);
    let came = live.failed.is_none() && comes_to(app, &live);
    if !came && live.failed.is_none() && now - since < SETTLE {
        ctx.request_repaint();
        app.agent_live = Some(live);
        return;
    }
    if let Some((i, seconds)) = live.stalled.take() {
        let step = name_of(&live.steps[i].at);
        app.agent_timings.push(Timing { command: live.command.clone(), step, what: "WAIT", seconds, drawn: true });
    }
    app.agent_timings.append(&mut live.timings);
    let reply = if came { routed(app, &live) } else { fall_back(app, ctx, &mut live) };
    if let Some(request) = live.request.take() {
        let reply = shared::told(app, &live.command, live.revision, reply);
        let _ = request.reply.send(reply);
    }
    ctx.request_repaint();
}

/// Whether the window's session is now what the command should make it
fn comes_to(app: &TextureCraftApp, live: &Live) -> bool {
    let Some(expected) = &live.expected else { return false };
    if app.camera_glide.is_some() {
        return false;
    }
    let tolerance = if live.dragged { LOOSE } else { TIGHT };
    near(&compared(&live.command, app.session.trial_view(expected.before.doc())), &compared(&live.command, expected.view.clone()), tolerance)
}

/// How far a number may be from the command's, as a share of it: typed values, and values a click on a track set
const TIGHT: f64 = 0.02;
const LOOSE: f64 = 0.06;

/// The parts of the session the check compares: the selection only for commands that select. A way through a row's
/// menu selects that row first, as a person's click does; the command's own result must still be the same.
fn compared(command: &str, mut view: Value) -> Value {
    let selects = command.starts_with("layer.select") || command.starts_with("textureSet.select") || command.starts_with("layer.add") || command.starts_with("effect.add") || command.starts_with("mask.add");
    if !selects && let Some(object) = view.as_object_mut() {
        for key in ["selected", "together", "target", "activeSet"] {
            object.remove(key);
        }
    }
    view
}

/// The same values, but for numbers a drag puts a hair off the command's
fn near(a: &Value, b: &Value, tolerance: f64) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) if x.is_f64() || y.is_f64() => {
            x.as_f64().zip(y.as_f64()).is_some_and(|(x, y)| (x - y).abs() <= tolerance * y.abs().max(1.0))
        }
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(x, y)| near(x, y, tolerance)),
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(key, x)| STAMPS.contains(&key.as_str()) || y.get(key).is_some_and(|y| near(x, y, tolerance)))
        }
        _ => a == b,
    }
}

/// Values the window's own way may give differently: how many undo steps it took
const STAMPS: [&str; 1] = ["undo"];

/// Where the window's session first differs from the command's, for the log
fn difference(app: &TextureCraftApp, live: &Live) -> String {
    let Some(expected) = &live.expected else { return "no trial run".to_owned() };
    let now = compared(&live.command, app.session.trial_view(expected.before.doc()));
    first_difference(&now, &compared(&live.command, expected.view.clone()), String::new())
}

fn first_difference(a: &Value, b: &Value, path: String) -> String {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            let keys = x.keys().chain(y.keys().filter(|key| !x.contains_key(*key)));
            for key in keys {
                let (p, q) = (x.get(key).unwrap_or(&Value::Null), y.get(key).unwrap_or(&Value::Null));
                if !STAMPS.contains(&key.as_str()) && !near(p, q, TIGHT) {
                    return first_difference(p, q, format!("{path}.{key}"));
                }
            }
            path
        }
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => x
            .iter()
            .zip(y)
            .enumerate()
            .find(|(_, (p, q))| !near(p, q, TIGHT))
            .map_or(path.clone(), |(i, (p, q))| first_difference(p, q, format!("{path}[{i}]"))),
        _ => {
            let short = |value: &Value| value.to_string().chars().take(80).collect::<String>();
            format!("{path}: {} for {}", short(a), short(b))
        }
    }
}

/// The window did it: the command's own values replace a drag's hair-off ones, and the agent gets the command's answer
fn routed(app: &mut TextureCraftApp, live: &Live) -> Value {
    note(app, &live.command, "ROUTED", "done through the window");
    let Some(expected) = &live.expected else { return json!({"ok": true, "result": Value::Null}) };
    if let Err(error) = app.session.settle_to(&expected.after) {
        log::warn!("agent pointer: the command's own values did not settle: {error}");
    }
    json!({"ok": true, "result": expected.reply})
}

/// The way went wrong: what it did is taken back, what it opened is closed, and the command runs as it is
fn fall_back(app: &mut TextureCraftApp, ctx: &Context, live: &mut Live) -> Value {
    let why = live.failed.clone().unwrap_or_else(|| format!("the window came to another result: {}", difference(app, live)));
    note(app, &live.command, "MISMATCH", &format!("{why} ({})", live.params));
    craft_ui::runtime::overlay::close_popups(ctx);
    let host = WindowHost::of(ctx);
    if live.pressed {
        host.inject_release(ViewportId::ROOT, None, Released::All);
        live.pressed = false;
    }
    if let Some(key) = live.holding.take() {
        host.inject_let_go(ViewportId::ROOT, key);
    }
    if let Some(expected) = live.expected.take()
        && let Err(error) = app.session.take_back(expected.before)
    {
        log::warn!("agent pointer: the window's way was not taken back: {error}");
    }
    app.camera_glide = None;
    let (command, params) = (live.command.clone(), live.params.clone());
    match texturecraft_engine::execute(&mut app.session, &command, &params) {
        Ok(value) => json!({"ok": true, "result": value}),
        Err(error) => json!({"ok": false, "error": error.to_string()}),
    }
}
