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
            overrides.values.set(NumberLook::PlainFlush).set(ChoiceLook::Button).set(craft::ui::controls::disclosure::DropdownArrow::Triangle);
        },
        body,
    )
}

/// The soft fill of a channel's card: the page surface, without an edge
pub(crate) fn card_fill(ui: &Ui) -> egui::Color32 {
    let fill = craft::ui::runtime::env::Env::of(ui).tokens.color.surface.page;
    craft::ui::style::rgba_color(fill)
}
