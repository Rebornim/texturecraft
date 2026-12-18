//! Throwaway: the rows the color space, mapping and group-menu commits add, over stub state

use craft::ui::contract::{Bind, Entry, Props as _, Show as _, ShowContainer as _};
use craft::ui::form::{Field, FieldGroup};
use craft::ui::menu::MenuItem;
use craft::ui::pickers::Select;
use craft::ui::sections::Section;
use egui::Ui;
use texturecraft_engine::core::{Channel, ChannelKind, Fill};
use texturecraft_engine::texel::ColorSpace;

use crate::TextureCraftApp;
use crate::i18n::{tr, trf};

/// How an image is read
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Space {
    Automatic,
    Raw,
    Named(ColorSpace),
}

pub(crate) fn flag(ui: &Ui, name: &'static str) -> bool {
    ui.data(|data| data.get_temp::<bool>(egui::Id::new(name))).unwrap_or(false)
}

/// An image's own settings: rows under its slot, or folded in Attributes
pub(crate) fn image_settings<R>(ui: &mut Ui, mut rows: impl FnMut(&mut Ui) -> R) -> Option<R> {
    if flag(ui, "mock-folded") {
        return Section::new(tr("Attributes")).initially_open(false).menu(|ui, _| group_rows(ui)).show(ui, |ui, _| rows(ui)).inner;
    }
    Some(rows(ui))
}

/// A color space list; Automatic names what it resolves to
pub(crate) fn space_row(ui: &mut Ui, label: &str, kind: ChannelKind, srgb: bool, salt: &str) {
    let color = kind == ChannelKind::Color;
    let resolved = match (color, srgb) {
        (true, true) => "sRGB",
        (true, false) => "Linear Rec.709",
        _ => tr("Raw"),
    };
    let mut entries = vec![Entry::new(Space::Automatic, trf("Automatic ({space})", &[("space", &resolved)])), Entry::new(Space::Raw, tr("Raw"))];
    let spaces: &[ColorSpace] = if color { &ColorSpace::ALL } else { &[ColorSpace::Srgb] };
    entries.extend(spaces.iter().map(|space| Entry::new(Space::Named(*space), space.name())));
    let id = egui::Id::new(("mock-space", salt));
    let current = ui.data(|data| data.get_temp::<Space>(id)).unwrap_or(Space::Automatic);
    let mut picked = None;
    Field::new(label.to_owned()).id_salt(("field", id)).show(ui, |ui, _| {
        picked = Select::new(label.to_owned(), Bind::given(current), &entries).id_salt(id).show(ui).events.committed().copied();
    });
    if let Some(picked) = picked {
        ui.data_mut(|data| data.insert_temp(id, picked));
    }
}

/// The color space of every output of a linked material
pub(crate) fn output_spaces(app: &TextureCraftApp, ui: &mut Ui, fill: &Fill) {
    let outputs = fill.link_outputs();
    let _ = Section::new(tr("Color spaces")).initially_open(false).menu(|ui, _| group_rows(ui)).show(ui, |ui, _| {
        FieldGroup::new(tr("Color spaces")).show(ui, |ui, _| {
            for (output, image) in &outputs {
                let kind = Channel::ALL.iter().find(|channel| channel.id() == output.as_str()).map_or(ChannelKind::Scalar, |channel| channel.kind());
                if kind == ChannelKind::NormalMap {
                    let formats = [Entry::new(false, tr("OpenGL")), Entry::new(true, tr("DirectX"))];
                    Field::new(output.clone()).show(ui, |ui, _| {
                        let _ = Select::new(output.clone(), Bind::given(false), &formats).id_salt(("mock-normal", output)).show(ui);
                    });
                    continue;
                }
                let srgb = app.session.images.get(image).is_some_and(|image| image.srgb);
                space_row(ui, output, kind, srgb, output);
            }
        });
    });
}

/// The menu rows that fold every group of the panel
pub(crate) fn group_rows(ui: &mut Ui) {
    let _ = MenuItem::new(tr("Open all groups")).show(ui);
    let _ = MenuItem::new(tr("Close all groups")).show(ui);
}
