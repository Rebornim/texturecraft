//! The channel strip: one toggle per channel of the texture set, a click turning one on or off and an Alt-click
//! soloing it

use craft::theme::Variant;
use craft::ui::buttons::ToggleButton;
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
/// The pill activated this pass, with Alt as its solo flag; the host runs the command
pub(crate) fn channel_pills(
    ui: &mut Ui,
    label: impl Into<Label>,
    names: &[Label],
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
        ui.horizontal_wrapped(|ui| {
            for (index, name) in names.iter().enumerate() {
                let state = on.get(index).copied().unwrap_or(false);
                let mut pill = ToggleButton::new(name.clone(), Bind::given(state)).variant(Variant::GHOST).sizing(Sizing::Content);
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

#[cfg(test)]
mod tests {
    use super::pill_name;
    use texturecraft_engine::core::Channel;

    #[test]
    fn pills_keep_the_full_material_channel_names() {
        assert_eq!(pill_name(Channel::BaseColor), "Base color");
        assert_eq!(pill_name(Channel::Metallic), "Metallic");
        assert_eq!(pill_name(Channel::Roughness), "Roughness");
        assert_eq!(pill_name(Channel::Height), "Height");
    }
}
