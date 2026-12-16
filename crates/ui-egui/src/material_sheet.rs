//! The Material section of a brush tool's Properties: the channel strip, then one card per channel that is on with the value the brush paints there

use serde_json::json;
use texturecraft_engine::Tool;
use texturecraft_engine::core::{Channel, ChannelKind, NormalFormat, Procedural, Source};

use crate::TextureCraftApp;
use crate::fill_material_panel::{balance_and_seed, pill_name, scale_and_contrast, shown_color, source_choice, source_line, source_tabs, take_color_pick};
use crate::i18n::tr;
use crate::property_sheet::PropertySheet;
use crate::resource_picker;
use crate::slot_thumbnail::{paint_thumbnail, thumbnail};
use crate::source_choice::SourceChoice;
use crate::source_slot::SourceSlot;
use crate::theme::Tokens;
use crate::tool_extras;

/// The channel strip (the fill layer's pills), then a card per channel that is on; the eraser only picks channels
pub(crate) fn material_section(app: &mut TextureCraftApp, sheet: &mut PropertySheet<'_>) {
    let channels = app.session.doc.project.texture_set(app.session.ts()).map(|texture_set| texture_set.channel_list()).unwrap_or_default();
    let names: Vec<&str> = channels.iter().map(|channel| tr(pill_name(*channel))).collect();
    let enabled: Vec<bool> = channels.iter().map(|channel| app.session.tool.enabled.contains(channel)).collect();
    if let Some((index, solo)) = sheet.channel_pills(&names, &enabled)
        && let Some(channel) = channels.get(index)
    {
        let enable = solo || !enabled.get(index).copied().unwrap_or(false);
        app.run("tool.material", json!({"channel": channel.id(), "enabled": enable, "solo": solo}));
    }
    if app.session.tool.tool == Tool::Eraser {
        return;
    }

    let shown: Vec<Channel> = channels.into_iter().filter(|channel| app.session.tool.enabled.contains(channel)).collect();
    for channel in shown {
        channel_card(app, sheet, channel);
    }
}

/// One channel's card: its swatch, name and source (the row picks a picture or procedural instead of the value), the ⟲ back to the channel's default, then its colour bar or gray ramp (a normal paints flat and has none)
fn channel_card(app: &mut TextureCraftApp, sheet: &mut PropertySheet<'_>, channel: Channel) {
    let slot_of = SourceSlot::Channel(channel);
    let ctx = sheet.ui.ctx().clone();
    if let Some(source) = tool_extras::get(&ctx).sources.get(&channel).cloned() {
        source_card(app, sheet, channel, source);
        return;
    }
    let kind = channel.kind();
    let default = channel.default_value();
    let value = if kind == ChannelKind::NormalMap { default } else { app.session.tool.values.get(&channel).copied().unwrap_or(default) };

    let tokens = Tokens::get(sheet.ui.ctx());
    let picture = thumbnail(app, &sheet.ui.ctx().clone(), &Source::Uniform(value));
    let thumb = |painter: &egui::Painter, rect: egui::Rect| paint_thumbnail(painter, rect, &picture, &tokens);
    let line = if kind == ChannelKind::NormalMap { tr("Flat") } else { tr("Uniform") };
    let slot = sheet.slot_pickable(&thumb, slot_of.name(), line, value != default);
    if slot.reset {
        app.run("tool.material", json!({"channel": channel.id(), "value": default}));
    }
    source_picker(app, sheet, channel, &slot.pick, &Source::Uniform(value));

    match kind {
        ChannelKind::Color => {
            let pick = sheet.color_bar(slot_of.name(), value, app.picking_color, &app.session.doc.project.swatches);
            if let Some(color) = take_color_pick(app, pick) {
                app.run("tool.material", json!({"channel": channel.id(), "color": color}));
            }
        }
        ChannelKind::Scalar | ChannelKind::Signed => {
            let mut gray = value[0];
            let edit = sheet.ramp(slot_of.name(), &mut gray, slot_of.range());
            if edit.invert {
                let inverted = if kind == ChannelKind::Signed { -gray } else { 1.0 - gray };
                app.run("tool.material", json!({"channel": channel.id(), "value": inverted}));
            } else if edit.changed.is_some() {
                app.run("tool.material", json!({"channel": channel.id(), "value": gray}));
            }
        }
        ChannelKind::NormalMap => {}
    }
    sheet.close_card();
}

/// A channel painting a picture or procedural: its slot (× back to the value), then a procedural's Scale and Contrast and its folded Attributes
fn source_card(app: &mut TextureCraftApp, sheet: &mut PropertySheet<'_>, channel: Channel, source: Source) {
    let ctx = sheet.ui.ctx().clone();
    let tokens = Tokens::get(&ctx);
    let picture = thumbnail(app, &ctx, &source);
    let line = source_line(app, &source);
    let thumb = |painter: &egui::Painter, rect: egui::Rect| paint_thumbnail(painter, rect, &picture, &tokens);
    let procedural = matches!(source, Source::Procedural { .. });
    let slot = sheet.slot(&thumb, SourceSlot::Channel(channel).name(), &line, None, true, procedural);
    source_picker(app, sheet, channel, &slot.pick, &source);
    if slot.clear {
        tool_extras::edit(&ctx, |extras| {
            extras.sources.remove(&channel);
        });
    }

    if let Source::Procedural { pattern, low, high, ramp } = source {
        let mut edited = pattern.clone();
        let mut changed = scale_and_contrast(sheet, &mut edited).is_some();
        if sheet.fold(tr("Attributes"), None, false) {
            changed |= balance_and_seed(sheet, &mut edited).is_some();
            changed |= sheet.toggle(tr("Invert"), &mut edited.invert);
        }
        if slot.reset {
            edited = Procedural::new(pattern.kind);
            changed = true;
        }
        if changed {
            tool_extras::edit(&ctx, |extras| {
                extras.sources.insert(channel, Source::Procedural { pattern: edited, low, high, ramp });
            });
        }
    }
    sheet.close_card();
}

/// The fill layers' source picker on a channel's slot row: a picture or procedural replaces the channel's value, Uniform goes back to it
fn source_picker(app: &mut TextureCraftApp, sheet: &mut PropertySheet<'_>, channel: Channel, pick: &egui::Response, source: &Source) {
    let ctx = sheet.ui.ctx().clone();
    let popup = sheet.ui.make_persistent_id(("brush_channel_source", channel.id()));
    if pick.clicked() {
        resource_picker::toggle(&ctx, popup);
    }
    let current = source_choice(&app.session, source);
    let reveal = current != SourceChoice::Uniform;
    let uniform = match source {
        Source::Uniform(value) => *value,
        _ => channel.default_value(),
    };
    let tabs = || source_tabs(&app.session, &[], shown_color(uniform), false);
    let Some(choice) = resource_picker::show(pick, popup, &mut app.thumbs, Some(&current), reveal, tabs) else { return };
    let picked = match choice {
        SourceChoice::Procedural(kind) => Some(Source::Procedural { pattern: Procedural::new(kind), low: [0.0; 3], high: [1.0; 3], ramp: Vec::new() }),
        SourceChoice::Image(name) => Some(Source::Image { name, normal_format: NormalFormat::default() }),
        SourceChoice::Import => {
            crate::menus::invoke(app, &ctx, "resource.import");
            return;
        }
        SourceChoice::Uniform | SourceChoice::Alpha(_) | SourceChoice::Anchor(_) => None,
    };
    tool_extras::edit(&ctx, |extras| match picked {
        Some(source) => {
            extras.sources.insert(channel, source);
        }
        None => {
            extras.sources.remove(&channel);
        }
    });
}
