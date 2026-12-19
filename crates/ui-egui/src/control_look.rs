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
    const INDENT: f32 = 12.0;
    const GUIDE_AT: f32 = 5.0;
    let room = ui.available_rect_before_wrap();
    let inner = room.with_min_x(room.min.x + INDENT);
    let shown = ui.scope_builder(egui::UiBuilder::new().max_rect(inner), body);
    if guide {
        let line = craft::ui::runtime::env::Env::of(ui).tokens.color.line.border;
        let y = shown.response.rect.y_range();
        ui.painter().vline(room.min.x + GUIDE_AT, y, egui::Stroke::new(1.0, craft::ui::style::rgba_color(line)));
    }
    shown.inner
}

/// A plain label with `control` after it, filling the rest of the row
pub(crate) fn beside<R>(ui: &mut Ui, label: &str, control: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    use craft::ui::contract::{Show as _, ShowContainer as _};
    let mut out = None;
    let mut control = Some(control);
    let _ = craft::ui::layout_components::Row::new().fill_width().least_height(craft::ui::contract::LeastHeight::Points(24.0)).show(ui, |ui, _| {
        craft::ui::display::Text::new(label.to_owned()).show(ui);
        if let Some(control) = control.take() {
            out = Some(control(ui));
        }
    });
    out
}
