//! What only the equipped tool has, above the sections every brush tool shares: the quick mask note and the Clone,
//! Smudge and Path sections

use craft::ui::buttons::Button;
use craft::ui::choice::{Checkbox, Segmented};
use craft::ui::contract::{Bind, Entry, Props as _, Show as _, ShowContainer as _};
use craft::ui::display::{Shade, Text};
use craft::ui::form::{Field, FieldDecimals, SliderField};
use craft::ui::layout_components::Row;
use craft::ui::sections::{HeaderStrength, Section};
use craft::ui::style::TypeRole;
use egui::Ui;
use serde_json::json;
use texturecraft_engine::brush_ranges::PERCENT;
use texturecraft_engine::{CloneFrom, Tool};

use crate::TextureCraftApp;
use crate::i18n::{tr, trf};

/// The quick mask note, then the section of what only the equipped tool has (Clone, Smudge or Path)
pub(crate) fn tool_header(app: &mut TextureCraftApp, ui: &mut Ui) {
    if app.session.quick_mask.editing {
        Text::new(tr("Editing the quick mask: strokes paint where painting is allowed. Press U to finish.")).shade(Shade::Muted).show(ui);
    }

    let (title, body): (&'static str, fn(&mut TextureCraftApp, &mut Ui)) = match app.session.tool.tool {
        Tool::Clone => (tr("Clone"), clone_section),
        Tool::Smudge => (tr("Smudge"), smudge_section),
        Tool::Path => (tr("Path"), path_section),
        _ => return,
    };
    // The Section strength carries the rule that sets the block off from the page's sections below
    Section::fixed(title).strength(HeaderStrength::Section).show(ui, |ui, _| body(app, ui));
}

/// Where the Clone tool copies from, whether its offset is kept, and its source point
fn clone_section(app: &mut TextureCraftApp, ui: &mut Ui) {
    let entries = [
        Entry::new(CloneFrom::Composite, tr("All layers")).description(tr("Copy what the texture set shows")),
        Entry::new(CloneFrom::Layer, tr("Current layer")).description(tr("Copy the selected layer alone (its empty parts copy nothing)")),
    ];
    let current = app.session.tool.clone_from;
    let picked =
        Field::new(tr("Copy from")).show(ui, |ui, _| Segmented::new(tr("Copy from"), Bind::given(current), &entries).show(ui).value().copied()).inner.flatten();
    if let Some(mode) = picked.filter(|mode| *mode != current) {
        let id = match mode {
            CloneFrom::Composite => "composite",
            CloneFrom::Layer => "layer",
        };
        app.run("tool.brush", json!({"cloneSource": id}));
    }

    let aligned_now = app.session.tool.clone_aligned;
    let aligned = Checkbox::new(Bind::given(aligned_now))
        .label(tr("Aligned"))
        .tooltip(tr("On: the offset from the first stroke is kept. Off: every stroke starts at the source point."))
        .show(ui);
    if let Some(aligned) = aligned.value().copied() {
        app.run("tool.brush", json!({"cloneAligned": aligned}));
    }

    let aligned = app.session.tool.clone_aligned;
    let Some(source) = &app.session.tool.clone_source else {
        Text::new(tr("Source: none")).tooltip(tr("Hold V and click the mesh to set the source, then paint elsewhere to copy it.")).show(ui);
        return;
    };

    let hint = if !aligned {
        tr("Not aligned: every stroke starts at the source. V + click sets a new source.")
    } else if source.offset.is_some() {
        tr("Aligned: the offset set by the first stroke is kept. V + click sets a new source.")
    } else {
        tr("The first stroke sets the offset from the source.")
    };
    let place = trf("Source  U {u}  V {v}", &[("u", &format!("{:.3}", source.uv[0])), ("v", &format!("{:.3}", source.uv[1]))]);
    let cleared = Row::new()
        .show(ui, |ui, _| {
            Text::new(place.clone()).tooltip(hint).show(ui);
            Button::new(tr("Clear")).show(ui).clicked()
        })
        .inner
        .unwrap_or(false);
    if cleared {
        app.run("tool.cloneSource", json!({"clear": true}));
    }
}

/// How strongly the Smudge tool drags, and the channels it drags
fn smudge_section(app: &mut TextureCraftApp, ui: &mut Ui) {
    let strength_percent = f64::from(app.session.tool.smudge_strength * PERCENT);
    let strength = SliderField::new(tr("Strength"), Bind::given(strength_percent), 0.0..=f64::from(PERCENT))
        .field_decimals(FieldDecimals::Fixed(0))
        .tooltip(tr("Drags the layer stack's values along the stroke into the selected layer."))
        .show(ui);
    if let Some(percent) = strength.value() {
        app.run("tool.brush", json!({"smudgeStrength": percent}));
    }

    let caption = crate::channel_pills::PillCaption {
        text: tr("Channels dragged").into(),
        note: Some(
            tr("These are the brush's material channels, the same ones Paint writes and the Material tab shows. A channel the selected layer does not have is skipped.")
                .into(),
        ),
    };
    crate::tool_channel_pills::show(app, ui, tr("Channels"), Some(caption));
}

/// The path's controls and how to draw it
fn path_section(app: &mut TextureCraftApp, ui: &mut Ui) {
    Row::new().show(ui, |ui, _| crate::toolbar::path_controls(app, ui));
    let points = app.session.tool.path.points.len();
    let hint = trf(
        "{n} control points. Click the mesh (or the 2D view) to add points and drag them to adjust; click the first point to close the path. Enter paints it with the brush (a closed, filled path fills its inside), Esc cancels.",
        &[("n", &points)],
    );
    Text::new(hint).role(TypeRole::Caption).shade(Shade::Muted).show(ui);
}
