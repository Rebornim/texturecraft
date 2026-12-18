//! How a fill's images are read: the Color space row under an image, or a normal map's Normal format

use craft::ui::choice::Segmented;
use craft::ui::contract::{Bind, Entry, Props as _, Show as _, ShowContainer as _};
use craft::ui::form::Field;
use craft::ui::pickers::Select;
use egui::Ui;
use serde_json::{Value, json};
use texturecraft_engine::core::{ChannelKind, ImageColorSpace, NormalFormat, Source};

use crate::TextureCraftApp;
use crate::i18n::{tr, trf};
use crate::source_slot::SourceSlot;

/// The row under a slot's image: how its values are read. A filter's image input is read as stored and has none
pub(crate) fn image_row(app: &mut TextureCraftApp, ui: &mut Ui, source: &Source, slot_of: SourceSlot, set: &impl Fn(Value) -> Value) {
    let (Source::Image { normal_format, color_space, .. } | Source::ImageTiles { normal_format, color_space, .. }) = source else { return };
    if matches!(slot_of, SourceSlot::Input(_)) {
        return;
    }

    if slot_of.kind() == ChannelKind::NormalMap {
        let directx = *normal_format == NormalFormat::DirectX;
        let formats = [Entry::new(false, tr("OpenGL")), Entry::new(true, tr("DirectX"))];
        let picked = Field::new(tr("Normal format"))
            .show(ui, |ui, _| Segmented::new(tr("Normal format"), Bind::given(directx), &formats).show(ui).events.committed().copied())
            .inner
            .flatten();
        if let Some(directx) = picked.filter(|picked| *picked != directx) {
            app.run("layer.fill.set", set(json!({"normalFormat": if directx { "directX" } else { "openGl" }})));
        }
        return;
    }

    let srgb = source.images().first().copied().and_then(|name| app.session.images.get(name)).map(|image| image.srgb);
    if let Some(picked) = space_row(ui, tr("Color space"), slot_of.name(), slot_of.kind(), srgb, *color_space) {
        app.run("layer.fill.set", set(json!({"colorSpace": picked.id()})));
    }
}

/// A list of the color spaces a channel of `kind` offers, in the field `label`; `srgb` is whether the image's file says sRGB (None: not loaded). The other space picked this pass
fn space_row(ui: &mut Ui, label: &str, salt: &str, kind: ChannelKind, srgb: Option<bool>, current: ImageColorSpace) -> Option<ImageColorSpace> {
    let entries: Vec<Entry<ImageColorSpace>> = ImageColorSpace::choices(kind).iter().map(|space| Entry::new(*space, space_name(*space, kind, srgb))).collect();
    let picked = Field::new(label.to_owned())
        .id_salt(("color_space", salt))
        .show(ui, |ui, _| Select::new(label.to_owned(), Bind::given(current), &entries).show(ui).events.committed().copied())
        .inner
        .flatten();
    picked.filter(|picked| *picked != current)
}

/// The name of `space` in a list; Automatic says what it gives the image
fn space_name(space: ImageColorSpace, kind: ChannelKind, srgb: Option<bool>) -> String {
    match space {
        ImageColorSpace::Auto => {
            let Some(srgb) = srgb else { return tr("Automatic").to_owned() };
            let gives = match (kind, srgb) {
                (ChannelKind::Color, true) => ImageColorSpace::Srgb,
                (ChannelKind::Color, false) => ImageColorSpace::LinearRec709,
                _ => ImageColorSpace::Raw,
            };
            trf("Automatic ({space})", &[("space", &space_name(gives, kind, None))])
        }
        ImageColorSpace::Raw => tr("Raw").to_owned(),
        named => named.id().to_owned(),
    }
}
