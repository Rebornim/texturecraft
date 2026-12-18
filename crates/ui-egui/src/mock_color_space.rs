//! Throwaway: the rows the color space, mapping and group-menu commits add, drawn with the controls of before the UI libs port

use egui::{Id, Ui};
use texturecraft_engine::core::{Channel, ChannelKind, Fill};
use texturecraft_engine::texel::ColorSpace;

use crate::TextureCraftApp;
use crate::i18n::{tr, trf};
use crate::property_sheet::PropertySheet;

/// How an image is read
#[derive(Clone, Copy, Debug, PartialEq)]
enum Space {
    Automatic,
    Raw,
    Named(ColorSpace),
}

pub(crate) fn flag(ui: &Ui, name: &'static str) -> bool {
    ui.data(|data| data.get_temp::<bool>(Id::new(name))).unwrap_or(false)
}

/// A color space list; Automatic names what it resolves to
pub(crate) fn space_row(sheet: &mut PropertySheet<'_>, label: &str, kind: ChannelKind, srgb: bool, salt: &str) {
    let color = kind == ChannelKind::Color;
    let resolved = match (color, srgb) {
        (true, true) => "sRGB",
        (true, false) => "Linear Rec.709",
        _ => tr("Raw"),
    };
    let spaces: &[ColorSpace] = if color { &ColorSpace::ALL } else { &[ColorSpace::Srgb] };
    let options: Vec<Space> = [Space::Automatic, Space::Raw].into_iter().chain(spaces.iter().map(|space| Space::Named(*space))).collect();
    let name = |space: Space| match space {
        Space::Automatic => trf("Automatic ({space})", &[("space", &resolved)]),
        Space::Raw => tr("Raw").to_owned(),
        Space::Named(space) => space.name().to_owned(),
    };
    let id = Id::new(("mock-space", salt));
    let current = sheet.ui.data(|data| data.get_temp::<Space>(id)).unwrap_or(Space::Automatic);
    if let (Some(picked), _) = sheet.dropdown(label, current, &options, name, None) {
        sheet.ui.data_mut(|data| data.insert_temp(id, picked));
    }
}

/// The color space of every output of a linked material
pub(crate) fn output_spaces(app: &TextureCraftApp, sheet: &mut PropertySheet<'_>, fill: &Fill) {
    if !sheet.band(tr("Color spaces"), false, None, None).open {
        return;
    }
    for (output, image) in fill.link_outputs() {
        let kind = Channel::ALL.iter().find(|channel| channel.id() == output.as_str()).map_or(ChannelKind::Scalar, |channel| channel.kind());
        if kind == ChannelKind::NormalMap {
            let _ = sheet.dropdown(&output, 0_usize, &[0, 1], |index| tr(["OpenGL", "DirectX"][index]).to_owned(), None);
            continue;
        }
        let srgb = app.session.images.get(&image).is_some_and(|image| image.srgb);
        space_row(sheet, &output, kind, srgb, &output);
    }
}

/// The last "all groups" pick: how many there were, and whether it opened
fn all_groups() -> Id {
    Id::new("mock-all-groups")
}

/// Whether the group `id` is open: its own last click, unless every group was opened or closed after it
pub(crate) fn group_open(ui: &Ui, id: Id, default_open: bool) -> bool {
    ui.data(|data| {
        let all = data.get_temp::<(u32, bool)>(all_groups());
        match (data.get_temp::<(u32, bool)>(id), all) {
            (Some((at, open)), Some((latest, _))) if at >= latest => open,
            (Some((_, open)), None) => open,
            (_, Some((_, open))) => open,
            (None, None) => default_open,
        }
    })
}

pub(crate) fn set_group_open(ui: &Ui, id: Id, open: bool) {
    ui.data_mut(|data| {
        let at = data.get_temp::<(u32, bool)>(all_groups()).map_or(0, |(at, _)| at);
        data.insert_temp(id, (at, open));
    });
}

/// The menu rows that open and close every group of the panel
pub(crate) fn group_rows(ui: &mut Ui) {
    for (label, open) in [(tr("Open all groups"), true), (tr("Close all groups"), false)] {
        if ui.button(label).clicked() {
            ui.data_mut(|data| {
                let at = data.get_temp::<(u32, bool)>(all_groups()).map_or(0, |(at, _)| at);
                data.insert_temp(all_groups(), (at + 1, open));
            });
            ui.close();
        }
    }
}
