//! The channel strip: one toggle per channel of the texture set, a click turning one on or off and an Alt-click
//! soloing it

use craft::theme::Variant;
use craft::ui::buttons::{ActiveLook, ToggleButton};
use craft::ui::contract::{Bind, FieldLayout, Props as _, Show as _, ShowContainer as _, SideLabel, Sizing};
use craft::ui::form::Field;
use craft::ui::runtime::env::Label;
use egui::Ui;
use texturecraft_engine::core::Channel;

use crate::i18n::n_;

/// The pill a click activated this pass
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PillPick {
    /// Its place in the strip's names
    pub index: usize,
    /// Alt was held: the host keeps that channel on alone
    pub solo: bool,
}

/// A caption over the strip, with the note its info mark shows
#[derive(Clone, Debug)]
pub(crate) struct PillCaption {
    /// The caption's text
    pub text: Label,
    /// The info mark's note
    pub note: Option<Label>,
}

/// One filling toggle per entry of `names`, each on as `on` says (off past its end), across the panel's full width.
/// `label` only names the strip; a `caption` shows over it instead, with its note. Each pill shows `hint` on hover.
/// The pill activated this pass, with Alt as its solo flag; the host runs the command.
pub(crate) fn channel_pills(
    ui: &mut Ui,
    label: impl Into<Label>,
    names: &[Label],
    on: &[bool],
    caption: Option<PillCaption>,
    hint: Option<Label>,
) -> Option<PillPick> {
    channel_pills_with_faces(ui, label, names, None, on, caption, hint)
}

/// Optionally paints a shorter face for each pill while retaining its full accessible name.
pub(crate) fn channel_pills_with_faces(
    ui: &mut Ui,
    label: impl Into<Label>,
    names: &[Label],
    painted_names: Option<&[Label]>,
    on: &[bool],
    caption: Option<PillCaption>,
    hint: Option<Label>,
) -> Option<PillPick> {
    let field = match caption {
        Some(PillCaption { text, note }) => {
            let field = Field::new(text).layout(FieldLayout::Above);
            match note {
                Some(note) => field.side(SideLabel::new().info(note)),
                None => field,
            }
        }
        None => Field::new(label).layout(FieldLayout::Inside),
    };
    let shown = field.show(ui, |ui, _| {
        let mut picked = None;
        if let Some(faces) = painted_names {
            return filling_pills(ui, names, faces, on, hint.as_ref());
        }
        ui.horizontal_wrapped(|ui| {
            for (index, name) in names.iter().enumerate() {
                let state = on.get(index).copied().unwrap_or(false);
                let mut pill = ToggleButton::new(name.clone(), Bind::given(state)).variant(Variant::GHOST).sizing(Sizing::Content);
                if let Some(painted_name) = painted_names.and_then(|names| names.get(index)) {
                    pill = pill.painted(painted_name.clone()).active_look(ActiveLook::Solid);
                }
                if let Some(hint) = &hint {
                    pill = pill.tooltip(hint.clone());
                }
                let pill = pill.show(ui);
                if pill.clicks > 0 {
                    picked = Some(PillPick { index, solo: pill.mods.alt });
                }
            }
        });
        picked
    });
    shown.inner.flatten()
}

/// Pills of one width across the whole room, the ones that are on in the accent's tint with a bold name
fn filling_pills(ui: &mut Ui, names: &[Label], faces: &[Label], on: &[bool], hint: Option<&Label>) -> Option<PillPick> {
    const HEIGHT: f32 = 22.0;
    const GAP: f32 = 4.0;
    let count = names.len().max(1) as f32;
    let (_, room) = ui.allocate_space(egui::vec2(ui.available_width(), HEIGHT));
    let width = (room.width() - (count - 1.0) * GAP) / count;
    let colors = craft::ui::runtime::env::Env::of(ui).tokens.color.clone();
    let ink = craft::ui::style::rgba_color;
    let mut picked = None;
    for (index, name) in names.iter().enumerate() {
        let state = on.get(index).copied().unwrap_or(false);
        let at = egui::Rect::from_min_size(room.min + egui::vec2(index as f32 * (width + GAP), 0.0), egui::vec2(width, HEIGHT));
        let (fill, edge) = if state {
            (ink(craft::theme::over(colors.accent.indicator.faded(0.4), colors.surface.panel)), ink(colors.accent.indicator))
        } else {
            (ink(colors.surface.sunken), ink(colors.line.control_edge))
        };
        let mut pill = ToggleButton::new(name.clone(), Bind::given(state)).variant(Variant::GHOST).painted("").active_look(ActiveLook::Bare);
        if let Some(hint) = hint {
            pill = pill.tooltip(hint.clone());
        }
        let pill = pill.show_at(ui, at);
        if pill.clicks > 0 {
            picked = Some(PillPick { index, solo: pill.mods.alt });
        }
        ui.painter().rect(at, 11.0, fill, egui::Stroke::new(1.0, edge), egui::StrokeKind::Inside);
        let face = faces.get(index).unwrap_or(name).as_str().to_owned();
        let font = if state { egui::FontId::new(11.0, egui::FontFamily::Name("semibold".into())) } else { egui::FontId::proportional(11.0) };
        ui.painter().text(at.center(), egui::Align2::CENTER_CENTER, face, font, ink(if state { colors.text.normal } else { colors.text.muted }));
    }
    picked
}

/// A channel's full, localized name on its pill
pub(crate) fn pill_name(channel: Channel) -> &'static str {
    match channel {
        Channel::BaseColor => n_("Base color"),
        Channel::Metallic => n_("Metallic"),
        Channel::Roughness => n_("Roughness"),
        Channel::Normal => n_("Normal"),
        Channel::Height => n_("Height"),
        Channel::Opacity => n_("Opacity"),
        other => other.label(),
    }
}

/// A compact, localized face for tool material pills; the full `pill_name` remains their accessible name.
pub(crate) fn tool_pill_name(channel: Channel) -> &'static str {
    match channel {
        Channel::BaseColor => n_("Color"),
        Channel::Metallic => n_("Metal"),
        Channel::Roughness => n_("Rough"),
        other => pill_name(other),
    }
}

#[cfg(test)]
mod tests {
    use super::{pill_name, tool_pill_name};
    use texturecraft_engine::core::Channel;

    #[test]
    fn pills_keep_the_full_material_channel_names() {
        assert_eq!(pill_name(Channel::BaseColor), "Base color");
        assert_eq!(pill_name(Channel::Metallic), "Metallic");
        assert_eq!(pill_name(Channel::Roughness), "Roughness");
        assert_eq!(pill_name(Channel::Normal), "Normal");
        assert_eq!(pill_name(Channel::Height), "Height");
        assert_eq!(pill_name(Channel::Opacity), "Opacity");
    }

    #[test]
    fn tool_pills_use_compact_faces_for_default_material_channels() {
        assert_eq!(tool_pill_name(Channel::BaseColor), "Color");
        assert_eq!(tool_pill_name(Channel::Metallic), "Metal");
        assert_eq!(tool_pill_name(Channel::Roughness), "Rough");
        assert_eq!(tool_pill_name(Channel::Normal), "Normal");
        assert_eq!(tool_pill_name(Channel::Height), "Height");
        assert_eq!(tool_pill_name(Channel::Opacity), "Opacity");
    }
}
