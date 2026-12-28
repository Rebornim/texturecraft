//! Where the agent pointer works in TextureCraft's window. An agent's command is done through the window itself
//! ([`live`]): the pointer goes to each control the person would use and the window gets a real click, drag or key
//! there. The panels note where they draw the controls the ways go to ([`drawn`], [`drawn_spot`], [`drawn_slider`]);
//! nothing here draws over the 3D or 2D view.

use craft_automation::pointer::{Stop, Work, aim, forget, note, noted, now_at};
use craft_ui::runtime::windows::WindowHost;
use egui::{Context, Id, Pos2, Rect, ViewportId, pos2};
use texturecraft_engine::core::LayerId;

use crate::TextureCraftApp;

#[cfg(not(target_arch = "wasm32"))]
pub mod live;

/// Tells the agent pointer where the command it shows works now: the steps of its way through the window. A command
/// with no way leaves the pointer where it is.
pub(crate) fn point(app: &TextureCraftApp, ctx: &Context) {
    aim(ctx, |_, _, ran| {
        let accent = crate::theme::Tokens::get(ctx).viewport_accent;
        let mut work = Work { accent: Some(accent), canvas: Some(app.viewport_rect), ..Work::default() };
        if ran {
            return Some(work);
        }
        work.whole = true;
        work.rings = true;
        #[cfg(not(target_arch = "wasm32"))]
        {
            work.stops = live::stops(app, ctx);
            work.keys = live::keys(app);
        }
        if work.stops.is_empty() {
            work.stops = vec![Stop::Stay];
        }
        Some(work)
    });
}

/// A part of a row in the Layers panel
#[derive(Clone, Copy, Debug, PartialEq)]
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
    note(ui.ctx(), laid_key(id, part), rect);
    if shown.is_positive() && shown.height() > rect.height() * 0.8 {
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

/// Notes how the 2D view lays out the texture set this frame, so a stroke in UV space goes where it paints
pub(crate) fn drawn_uv_view(ctx: &Context, map: crate::uv_view_map::UvViewMap) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|data| data.insert_temp(Id::new("agent pointer uv view"), (map, pass)));
}

fn uv_view(ctx: &Context) -> Option<crate::uv_view_map::UvViewMap> {
    let (map, pass) = ctx.data(|data| data.get_temp::<(crate::uv_view_map::UvViewMap, u64)>(Id::new("agent pointer uv view")))?;
    (ctx.cumulative_pass_nr().saturating_sub(pass) <= 2).then_some(map)
}

/// A submenu's button, egui's own, which opens as it is hovered; noted where it is drawn
pub(crate) fn submenu(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    let response = ui.menu_button(label, add).response;
    drawn_spot(ui, &format!("menu {label}"), response.rect);
}

/// A place the window drew on this pass or the one before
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

/// Notes where a number's typed value is, by its label
pub(crate) fn drawn_value(ui: &egui::Ui, label: &str, rect: Rect) {
    drawn_spot(ui, &format!("value {}", plain(label)), rect);
}

fn slider_key(label: &str) -> Id {
    Id::new(("agent pointer slider", plain(label)))
}

/// The slider `label` drawn now
fn slider(ctx: &Context, label: &str) -> Option<Slider> {
    let now = ctx.cumulative_pass_nr();
    ctx.data(|data| data.get_temp::<Slider>(slider_key(label))).filter(|slider| now.saturating_sub(slider.pass) <= 2)
}

/// Where on the slider's track `value` is
fn slider_at(slider: &Slider, value: f32) -> Pos2 {
    let (lo, hi) = (*slider.range.start(), *slider.range.end());
    let t = if hi > lo { ((value - lo) / (hi - lo)).clamp(0.0, 1.0) } else { 0.0 };
    pos2(slider.track.start() + (slider.track.end() - slider.track.start()) * t, slider.y)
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

/// Whether the pointer stands on `at` now
fn landed(ctx: &Context, at: Pos2) -> bool {
    now_at(ctx).0.is_some_and(|now| now.distance(at) < 1.5)
}

/// `Duplicate layer(s) (Ctrl+D)` as `duplicate layer(s)`
fn squash(name: &str) -> String {
    let name = name.split(" (Ctrl").next().unwrap_or(name);
    name.replace("...", "…").split_whitespace().collect::<Vec<_>>().join(" ").trim_end_matches(['.', ':']).trim().to_lowercase()
}

/// Where the window drew the control named `name`, as the access tree has it: the one named so exactly, else one whose
/// name starts with it (a menu item followed by its shortcut). `near`: in what an opener opened, the one nearest it.
fn find(ctx: &Context, name: &str, near: Option<Rect>) -> Option<Rect> {
    let want = squash(name);
    if want.is_empty() {
        return None;
    }
    let host = WindowHost::of(ctx);
    let tree = host.access_tree_view(ViewportId::ROOT)?;
    let screen = ctx.content_rect();
    let mut found: Vec<(Rect, bool)> = tree
        .keys()
        .into_iter()
        .filter_map(|key| {
            let named = squash(tree.name_of(key)?);
            let exact = named == want;
            (exact || named.starts_with(&format!("{want} "))).then_some((key, exact))
        })
        .filter_map(|(key, exact)| Some((tree.bounds_of(key)?, exact)))
        .filter(|(rect, _)| rect.is_finite() && rect.is_positive() && screen.contains(rect.center()))
        .collect();
    let distance = |rect: &Rect| near.map_or(0.0, |opener| (rect.center().distance(opener.center()) / 120.0).floor());
    found.sort_by(|a, b| b.1.cmp(&a.1).then(distance(&a.0).total_cmp(&distance(&b.0))).then(a.0.area().total_cmp(&b.0.area())));
    found.first().map(|(rect, _)| *rect)
}
