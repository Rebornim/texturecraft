//! How the basic controls of Properties, Display Settings, Shader Settings, the symmetry settings and the Channels
//! dialog look, as they did before TextureCraft moved onto the shared components: a slider's value is plain text after
//! its track, and a check box or radio button shows its state by its tick alone. The shared components keep their
//! defaults for other apps; TextureCraft picks these looks for the scopes that had them.

use craft::ui::choice::ChoiceLook;
use craft::ui::runtime::env::with_env;
use craft::ui::text::NumberLook;
use egui::Ui;

/// `body` with every number field and slider value as plain text at the end of its row, with no box until it takes
/// the focus, its unit set against the number ("45°")
pub(crate) fn plain_values<R>(ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
    with_env(
        ui,
        |overrides| {
            overrides.values.set(NumberLook::PlainStrong).set(craft::ui::pickers::SelectDress::StrongButton);
        },
        body,
    )
}

/// `body` with its check boxes and radio buttons drawn as ticks in a plain well, with no accent fill. A switch in
/// `body` would lose its accent too, so a scope with switches stays out of it
pub(crate) fn ticks<R>(ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
    with_env(
        ui,
        |overrides| {
            overrides.values.set(ChoiceLook::Outline);
        },
        body,
    )
}

/// [`plain_values`] and [`ticks`] together: a panel of sliders and check boxes with no switch
pub(crate) fn plain_panel<R>(ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
    with_env(
        ui,
        |overrides| {
            overrides.text_size = Some(craft::theme::TextSize::Medium);
            overrides.values.set(craft::ui::buttons::PushButtonLook::Filled).set(NumberLook::PlainFlush).set(ChoiceLook::Button).set(craft::ui::controls::disclosure::DropdownArrow::Triangle);
        },
        body,
    )
}

/// The soft fill of a channel's card: the page surface, without an edge
pub(crate) fn card_fill(ui: &Ui) -> egui::Color32 {
    let fill = craft::ui::runtime::env::Env::of(ui).tokens.color.surface.page;
    craft::ui::style::rgba_color(fill)
}

/// `body` set in from the start edge under its heading, as the rows of a settings group were; `guide` draws a thin line
/// down its start side
pub(crate) fn indented<R>(ui: &mut Ui, guide: bool, body: impl FnOnce(&mut Ui) -> R) -> R {
    indented_to(ui, guide, f32::INFINITY, body)
}

/// [`indented`], its rows at most `most` wide
pub(crate) fn indented_to<R>(ui: &mut Ui, guide: bool, most: f32, body: impl FnOnce(&mut Ui) -> R) -> R {
    const INDENT: f32 = 12.0;
    const GUIDE_AT: f32 = 5.0;
    if guide {
        ui.add_space(3.0);
    }
    let room = ui.available_rect_before_wrap();
    let mut inner = room.with_min_x(room.min.x + INDENT);
    inner.max.x = inner.max.x.min(inner.min.x + most);
    let shown = ui.scope_builder(egui::UiBuilder::new().max_rect(inner), body);
    if guide {
        let line = craft::ui::runtime::env::Env::of(ui).tokens.color.line.divider;
        let y = shown.response.rect.y_range();
        ui.painter().vline(room.min.x + GUIDE_AT, y, egui::Stroke::new(1.0, craft::ui::style::rgba_color(line)));
    }
    shown.inner
}

/// `body` with `air` more at its start and end edges, as the settings popups had
pub(crate) fn inset<R>(ui: &mut Ui, air: f32, body: impl FnOnce(&mut Ui) -> R) -> R {
    let room = ui.available_rect_before_wrap();
    let inner = egui::Rect::from_min_max(egui::pos2(room.min.x + air, room.min.y), egui::pos2(room.max.x - air, room.max.y));
    ui.scope_builder(egui::UiBuilder::new().max_rect(inner), body).inner
}

/// A plain label with `control` after it on one centre line, filling the rest of the row; dim while not `enabled`
pub(crate) fn beside<R>(ui: &mut Ui, label: &str, enabled: bool, control: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    use craft::ui::contract::{Props as _, Show as _};
    const HEIGHT: f32 = 24.0;
    const TEXT: f32 = 17.0;
    const GAP: f32 = 6.0;
    let (_, room) = ui.allocate_space(egui::vec2(ui.available_width(), HEIGHT));
    let line = egui::Rect::from_center_size(room.center(), egui::vec2(room.width(), TEXT));
    let shown = ui.scope_builder(egui::UiBuilder::new().max_rect(line).id_salt((label, "label")), |ui| {
        craft::ui::display::Text::new(label.to_owned()).enabled(enabled).show(ui);
    });
    let rest = room.with_min_x(shown.response.rect.right().min(room.center().x) + GAP);
    Some(ui.scope_builder(egui::UiBuilder::new().max_rect(rest).id_salt((label, "control")), control).inner)
}

/// A section header's reset button in the dim ink it had while there is nothing to reset; `width` is the room it takes
/// in the header, its icon may reach past it
pub(crate) fn reset(ui: &mut Ui, label: &'static str, changed: bool, width: f32) -> bool {
    use craft::ui::contract::{Props as _, Show as _};
    let (_, room) = ui.allocate_space(egui::vec2(width, 20.0));
    let at = egui::Rect::from_center_size(room.center(), egui::Vec2::splat(24.0));
    ui.scope(|ui| {
        if !changed {
            ui.set_opacity(0.47);
        }
        craft::ui::buttons::IconButton::new(craft::behavior::IconId::new(crate::app_icons::HISTORY)).label(label).tooltip(label).enabled(changed).show_at(ui, at).clicked()
    })
    .inner
}

/// The rule between two sections of a settings popup, with the air it had above it
pub(crate) fn section_rule(ui: &mut Ui) {
    let (_, room) = ui.allocate_space(egui::vec2(341.0_f32.min(ui.available_width()), 16.0));
    let line = craft::ui::runtime::env::Env::of(ui).tokens.color.line.divider;
    ui.painter().hline(room.x_range(), room.bottom(), egui::Stroke::new(1.0, craft::ui::style::rgba_color(line)));
}

/// The rows of a group of the symmetry settings: set in, with a guide line and the air they had under their heading
pub(crate) fn group_rows<R>(ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
    ui.add_space(3.0);
    let room = ui.available_rect_before_wrap();
    let inner = room.with_min_x(room.min.x + 3.0);
    ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| indented(ui, true, body)).inner
}

/// The rule under a settings popup's title, past the rows' start as it was
pub(crate) fn title_rule(ui: &mut Ui) {
    let (_, room) = ui.allocate_space(egui::vec2(ui.available_width(), 1.0));
    let line = craft::ui::runtime::env::Env::of(ui).tokens.color.line.divider;
    let from = room.left() - 8.0;
    ui.painter().hline(from..=from + 357.0, room.center().y, egui::Stroke::new(1.0, craft::ui::style::rgba_color(line)));
}
