//! How the basic controls of Properties, Display Settings, Shader Settings, the symmetry settings and the Channels
//! dialog look, as they did before TextureCraft moved onto the shared components: a slider's value is plain text after
//! its track, and a check box or radio button shows its state by its tick alone. The shared components keep their
//! defaults for other apps; TextureCraft picks these looks for the scopes that had them.

use craft::theme::TextSize;
use craft::ui::buttons::{ActiveLook, IconButton};
use craft::ui::choice::ChoiceLook;
use craft::ui::contract::{CaptionInk, InspectorLabelColumn, Props as _, Show as _};
use craft::ui::controls::disclosure::DisclosureLook;
use craft::ui::form::{SliderValueRoom, StackedSliderLook};
use craft::ui::runtime::env::with_env;
use craft::ui::style::GlyphRole;
use craft::ui::text::{InlineInk, NumberLook};
use egui::Ui;

use crate::app_icons::RESTORE_DEFAULTS;

/// How strong a reset button shows while there is nothing to reset, beside any other disabled button
const IDLE_RESET: f32 = 0.43;

/// `body` with every number field and slider value as plain text at the end of its row, with no box until it takes
/// the focus, its unit set against the number ("45°")
pub(crate) fn plain_values<R>(ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
    with_env(
        ui,
        |overrides| {
            overrides.values.set(NumberLook::PlainStrong).set(DisclosureLook::Chevron).set(ActiveLook::Tint).set(InlineInk::Normal).set(CaptionInk::Normal);
        },
        body,
    )
}

/// `body` with small outlined check boxes that never fill with the accent; a switch in it would lose its accent too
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
            overrides.text_size = Some(TextSize::Medium);
            overrides
                .values
                .set(NumberLook::PlainFlush)
                .set(StackedSliderLook::Close)
                .set(ChoiceLook::Button)
                .set(DisclosureLook::Chevron)
                .set(ActiveLook::Tint)
                .set(CaptionInk::Normal);
        },
        body,
    )
}

/// `body` with a label column at least `least` points wide: its sliders start together and stay short for a fine drag
pub(crate) fn label_column<R>(ui: &mut Ui, least: f32, body: impl FnOnce(&mut Ui) -> R) -> R {
    with_env(
        ui,
        |overrides| {
            overrides.values.set(InspectorLabelColumn::at_least(least));
        },
        body,
    )
}

/// `body` with `room` points kept at the end of every slider's row for its value, so the tracks end together
pub(crate) fn value_room<R>(ui: &mut Ui, room: f32, body: impl FnOnce(&mut Ui) -> R) -> R {
    with_env(
        ui,
        |overrides| {
            overrides.values.set(SliderValueRoom::points(room));
        },
        body,
    )
}

/// `body` with the accent kept to a tint under its switched-on buttons, and the numbers on its rows in the rows' ink
pub(crate) fn quiet_accent<R>(ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
    with_env(
        ui,
        |overrides| {
            overrides.values.set(ActiveLook::Tint).set(InlineInk::Normal);
        },
        body,
    )
}

/// The button that puts a section back to its defaults, named `label`, dim until something is `changed`; true on a press
pub(crate) fn reset_button(ui: &mut Ui, label: &'static str, changed: bool) -> bool {
    ui.scope(|ui| {
        if !changed {
            ui.multiply_opacity(IDLE_RESET);
        }
        IconButton::new(RESTORE_DEFAULTS).label(label).tooltip(label).glyphs(GlyphRole::Tool).enabled(changed).show(ui).clicked()
    })
    .inner
}
