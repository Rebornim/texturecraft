//! How a fill's images are read: the Color space row under an image (a normal map's Normal format), and the Color spaces group of a linked material's outputs

use craft::ui::choice::Segmented;
use craft::ui::contract::{Bind, Entry, Props as _, Show as _, ShowContainer as _};
use craft::ui::form::{Field, FieldGroup};
use craft::ui::pickers::Select;
use craft::ui::sections::Section;
use egui::Ui;
use serde_json::{Value, json};
use texturecraft_engine::core::{ChannelKind, Fill, ImageColorSpace, LayerId, NormalFormat, Source};

use crate::TextureCraftApp;
use crate::dock::with;
use crate::i18n::{tr, trf};
use crate::property_groups::GroupSection as _;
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
            app.run("layer.fill.set", set(json!({"normalFormat": normal_format_id(directx)})));
        }
        return;
    }

    let srgb = source.images().first().copied().and_then(|name| app.session.images.get(name)).map(|image| image.srgb);
    if let Some(picked) = space_row(ui, tr("Color space"), slot_of.name(), slot_of.kind(), srgb, *color_space) {
        app.run("layer.fill.set", set(json!({"colorSpace": picked.id()})));
    }
}

/// The Color spaces group of a linked material: one row per output, which every channel reading the output follows
pub(crate) fn output_rows(app: &mut TextureCraftApp, ui: &mut Ui, fill: &Fill, layer: LayerId) {
    let Some(link) = &fill.link else { return };
    let outputs = fill.link_outputs();
    if outputs.is_empty() {
        return;
    }

    let picked = Section::new(tr("Color spaces")).show_group(ui, "color_spaces", false, |ui, _| {
        let mut picked = None;
        FieldGroup::new(tr("Color spaces")).show(ui, |ui, _| {
            for (output, image) in &outputs {
                let kind = fill.output_kind(output);
                let edit = if kind == ChannelKind::NormalMap {
                    normal_output_row(ui, fill, output).map(|format| json!({"normalFormat": format}))
                } else {
                    let srgb = app.session.images.get(image).map(|image| image.srgb);
                    space_row(ui, output, output, kind, srgb, link.color_space_of(output)).map(|space| json!({"colorSpace": space.id()}))
                };
                if let Some(edit) = edit {
                    picked = Some((output.clone(), edit));
                }
            }
        });
        picked
    });
    if let Some((output, edit)) = picked.inner.flatten() {
        app.run("material.link.colorSpace", with(&json!({"layer": layer.0, "output": output}), edit));
    }
}

/// The Normal format list of normal output `output`, off while no channel reads it; the other format picked this pass
fn normal_output_row(ui: &mut Ui, fill: &Fill, output: &str) -> Option<&'static str> {
    let reader = fill.output_readers(output).into_iter().find(|channel| channel.kind() == ChannelKind::NormalMap);
    let directx = reader.is_some_and(|channel| matches!(fill.source(channel), Source::Image { normal_format: NormalFormat::DirectX, .. }));
    let formats = [Entry::new(false, tr("OpenGL")), Entry::new(true, tr("DirectX"))];
    let picked = Field::new(output.to_owned())
        .id_salt(("normal_format", output))
        .enabled(reader.is_some())
        .show(ui, |ui, _| Select::new(output.to_owned(), Bind::given(directx), &formats).show(ui).events.committed().copied())
        .inner
        .flatten();
    picked.filter(|picked| *picked != directx).map(normal_format_id)
}

/// The command value of a normal format
fn normal_format_id(directx: bool) -> &'static str {
    if directx { "directX" } else { "openGl" }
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
