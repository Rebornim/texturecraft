//! The window the person shares with the agent. The person's own input is sorted before the window takes it
//! ([`pointer::gate`]): refused while the agent clicks, or the whole time it works when the person locked their input,
//! Esc always taken. A command whose clicks would break what the person is doing runs at once, without its show, on
//! the agent's own selection, and the person keeps theirs. Esc stops the agent: the command it was doing is taken back
//! and every further one refused until it resumes. The agent's undo takes back only its own changes.

use std::collections::BTreeMap;

use craft_automation::pointer::{self, Gate};
use craft_ui::runtime::overlay::{self, OpenFilter};
use craft_ui::runtime::windows::{Released, WindowHost};
use egui::{Context, Event, ViewportId};
use serde_json::{Value, json};
use texturecraft_engine::StackTarget;
use texturecraft_engine::core::LayerId;

use super::{agent_command, note, reads};
use crate::TextureCraftApp;
use crate::control::ControlRequest;

/// How long after their last key the person counts as typing
const TYPING: f64 = 4.0;
/// How soon after the person's press a menu that opens counts as theirs
const CHOSE: f64 = 0.6;
/// How many of the agent's changes are kept for its own undo
const MINE: usize = 100;

/// The history's depth to undo and to redo, as a change of the agent's left it
pub(crate) type Depth = (usize, usize);

/// What is selected: the texture set, each set's layer, and the part of the layer's stack
#[derive(Clone, Debug, PartialEq)]
struct Selection {
    set: usize,
    layers: BTreeMap<usize, LayerId>,
    target: StackTarget,
}

impl Selection {
    fn of(app: &TextureCraftApp) -> Self {
        Self { set: app.session.active_set, layers: app.session.selected.clone(), target: app.session.target }
    }

    /// Puts this selection in, as far as its layers are still there
    fn put(&self, app: &mut TextureCraftApp) {
        let project = &app.session.doc.project;
        if self.set >= project.texture_sets.len() || self.layers.values().any(|id| !project.layers.contains_key(id)) {
            return;
        }
        app.session.active_set = self.set;
        app.session.selected = self.layers.clone();
        app.session.target = self.target;
    }
}

/// What the window knows of the person beside the agent
#[derive(Default)]
pub(crate) struct Shared {
    /// The person's input as the last frame's gate saw it
    person: Gate,
    /// When the person last pressed a button or a key the window took
    pressed: Option<f64>,
    /// A menu or dialog is open, and the person opened it
    popup: Option<bool>,
    /// The person's selection, kept across a command done on the agent's
    kept: Option<Selection>,
    /// The agent's own selection, as its last command left it
    agent: Option<Selection>,
    /// The agent's changes still in the window's history, oldest first: each command and the history's depth after it
    mine: Vec<(String, Depth)>,
    /// The agent's changes its own undo took back, for its redo: the command and the history's depth after the undo
    unmade: Vec<(String, Depth)>,
}

/// Sorts the person's own input of the frame, before any injected input joins it: once a frame, from the raw input hook
pub(crate) fn gate(app: &mut TextureCraftApp, ctx: &Context, raw: &mut egui::RawInput) {
    let now = ctx.input(|i| i.time);
    pointer::set_locked(ctx, app.ui.agent_lock);
    let routing = app.agent_live.as_ref().is_some_and(|live| live.noroute.is_none() && live.hushed.is_none());
    let gate = pointer::gate(ctx, raw, routing);
    if gate.refused > 0 {
        let command = app.agent_live.as_ref().map_or_else(|| "-".to_owned(), |live| live.command.clone());
        let why = if routing || pointer::acting(ctx).is_some() { "the agent was clicking" } else { "the person's input is locked while the agent works" };
        note(app, &command, "REFUSED", &format!("{} of the person's inputs: {why}", gate.refused));
    }
    let shared = &mut app.agent_shared;
    if raw.events.iter().any(|event| matches!(event, Event::PointerButton { pressed: true, .. } | Event::Key { pressed: true, .. })) {
        shared.pressed = Some(now);
    }
    let open = overlay::any_open(ctx, OpenFilter::Keys);
    shared.popup = match (open, shared.popup) {
        (false, _) => None,
        (true, Some(theirs)) => Some(theirs),
        (true, None) => Some(!routing && shared.pressed.is_some_and(|at| now - at < CHOSE)),
    };
    shared.person = gate;
    if gate.stopped {
        stop(app, ctx);
    }
}

/// Why the command must run without its show, if it must: its clicks would break what the person is doing
pub(super) fn clash(app: &TextureCraftApp, ctx: &Context) -> Option<String> {
    let shared = &app.agent_shared;
    if shared.person.held {
        return Some("the person's mouse button is held".to_owned());
    }
    if moved(app) {
        return Some("the person changed the selection".to_owned());
    }
    if ctx.egui_wants_keyboard_input() && shared.person.typed.is_some_and(|since| since < TYPING) {
        return Some("the person is typing in a text field".to_owned());
    }
    (shared.popup == Some(true)).then(|| "the person has a menu open".to_owned())
}

/// The person pressed Esc: the command being done is taken back (what its clicks opened closes, what they changed goes
/// back) and nothing of it is applied
fn stop(app: &mut TextureCraftApp, ctx: &Context) {
    let Some(mut live) = app.agent_live.take() else {
        note(app, "-", "STOPPED", "the person pressed Esc between commands");
        return;
    };
    let host = WindowHost::of(ctx);
    let begun = live.steps.iter().any(|step| step.done) || live.pressed;
    host.cancel_injected();
    if live.pressed {
        host.inject_release(ViewportId::ROOT, None, Released::All);
    }
    if let Some(key) = live.holding.take() {
        host.inject_let_go(ViewportId::ROOT, key);
    }
    if begun {
        overlay::close_popups(ctx);
        if let Some(expected) = live.expected.take()
            && let Err(error) = app.session.take_back(expected.before)
        {
            log::warn!("agent pointer: the stopped command was not taken back: {error}");
        }
    }
    note(app, &live.command, "STOPPED", "the person pressed Esc: the command was taken back");
    if let Some(request) = live.request.take() {
        let _ = request.reply.send(json!({"ok": false, "error": pointer::STOPPED}));
    }
}

/// A request the agent may not make now, as the person stopped it, is answered with the stop; any other comes back
pub(crate) fn refuse(app: &mut TextureCraftApp, ctx: &Context, request: ControlRequest) -> Option<ControlRequest> {
    if !pointer::stopped(ctx) || request.method == pointer::RESUME {
        return Some(request);
    }
    let command = agent_command(&request);
    let changes = match &command {
        Some((command, _)) => command != pointer::RESUME && !reads(command),
        None => matches!(request.method.as_str(), "command.batch" | "ui.set"),
    };
    if !changes {
        return Some(request);
    }
    let named = command.map_or_else(|| request.method.clone(), |(command, _)| command);
    note(app, &named, "STOPPED", "refused: the person stopped the agent");
    let _ = request.reply.send(json!({"ok": false, "error": pointer::STOPPED}));
    None
}

/// `agent.resume`: the person said in the chat the agent may go on
pub(crate) fn resume(app: &mut TextureCraftApp, ctx: &Context) -> Value {
    let was = pointer::resume(ctx);
    note(app, pointer::RESUME, "RESUMED", if was { "the agent goes on" } else { "it was not stopped" });
    json!({"ok": true, "result": {"resumed": was}})
}

/// The window's selection is not the agent's own: the person selected something else since the agent's last command
fn moved(app: &TextureCraftApp) -> bool {
    app.agent_shared.agent.as_ref().is_some_and(|own| *own != Selection::of(app))
}

/// Before the agent's command runs as it is (not through the window): once the person selected something else since
/// its last command, the agent's own selection is put in for it (the person's comes back once it is answered), and the
/// command is refused if it would undo what is not the agent's
pub(crate) fn enter(app: &mut TextureCraftApp, request: &ControlRequest) -> Result<(), String> {
    let Some((command, params)) = agent_command(request) else { return Ok(()) };
    if command == pointer::RESUME {
        return Ok(());
    }
    if moved(app) {
        if app.agent_shared.kept.is_none() {
            app.agent_shared.kept = Some(Selection::of(app));
        }
        if let Some(own) = app.agent_shared.agent.clone() {
            own.put(app);
        }
    }
    let refused = refusal(app, &command, &params);
    if refused.is_some() {
        put_back(app);
    }
    refused.map_or(Ok(()), Err)
}

/// Why the agent's command is refused, if it is: it would undo or redo a change that is not the agent's
pub(super) fn refusal(app: &TextureCraftApp, command: &str, _params: &Value) -> Option<String> {
    let shared = &app.agent_shared;
    let now = app.session.history_depth();
    match command {
        "edit.undo" => {
            let yours = shared.mine.last().is_some_and(|(_, after)| after.0 == now.0);
            (!yours).then(|| {
                "edit.undo refused: the latest change in the window's history is not yours (the person changed the project after your \
                 last change, or you have no change left to take back). Nothing was undone."
                    .to_owned()
            })
        }
        "edit.redo" => {
            let yours = shared.unmade.last().is_some_and(|(_, after)| after.1 == now.1);
            (!yours).then(|| "edit.redo refused: the next redo in the window's history is not a change of yours. Nothing was redone.".to_owned())
        }
        _ => None,
    }
}

/// The person's selection back after a command the agent did on its own
fn put_back(app: &mut TextureCraftApp) {
    if let Some(kept) = app.agent_shared.kept.take() {
        kept.put(app);
    }
}

/// The agent's command was answered after it ran as it is: the agent's selection is kept as its own, the person's
/// comes back, and the change is kept for the agent's own undo
pub(crate) fn handled(app: &mut TextureCraftApp, request: &ControlRequest, before: Depth, reply: Value) -> Value {
    let Some((command, _)) = agent_command(request) else { return reply };
    let reply = told_since(app, &command, before, reply);
    put_back(app);
    reply
}

/// The answer of a command done through the window
pub(super) fn told(app: &mut TextureCraftApp, command: &str, before: Depth, reply: Value) -> Value {
    told_since(app, command, before, reply)
}

fn told_since(app: &mut TextureCraftApp, command: &str, before: Depth, reply: Value) -> Value {
    let failed = reply.get("ok").and_then(Value::as_bool) == Some(false);
    let after = app.session.history_depth();
    let own = Selection::of(app);
    let shared = &mut app.agent_shared;
    shared.agent = Some(own);
    if after != before && !failed {
        match command {
            "edit.undo" => {
                if let Some((command, _)) = shared.mine.pop() {
                    shared.unmade.push((command, after));
                }
            }
            "edit.redo" => {
                if let Some((command, _)) = shared.unmade.pop() {
                    shared.mine.push((command, after));
                }
            }
            _ => {
                shared.mine.push((command.to_owned(), after));
                shared.unmade.clear();
                if shared.mine.len() > MINE {
                    shared.mine.remove(0);
                }
            }
        }
    }
    reply
}
