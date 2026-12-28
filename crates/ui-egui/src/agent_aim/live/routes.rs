//! The way through the window for each command: the controls a person clicks, drags or types into, in order. A
//! command or a value with no way here runs as it is (`NOROUTE`, with the reason).

use craft_keymap::{Key, Mods};
use serde_json::Value;
use texturecraft_engine::Tool;
use texturecraft_engine::core::{BlendMode, Channel, LayerId, LayerKind, Project};

use super::{At, Do, Step};
use crate::TextureCraftApp;
use crate::agent_aim::{Part, plain};
use crate::i18n::tr;

type Steps = Result<Vec<Step>, String>;

/// What the trial run says the command makes: the project after it, and its answer
pub(super) struct Made<'a> {
    pub(super) after: &'a Project,
    pub(super) reply: &'a Value,
}

/// The way for `command` with `params`, planned on the session as it is before it runs
pub(super) fn steps(app: &TextureCraftApp, command: &str, params: &Value, made: &Made<'_>) -> Steps {
    let area = command.split('.').next().unwrap_or(command);
    match area {
        "textureSet" => texture_set(app, command, params),
        "layer" if command.starts_with("layer.fill.") => fill(app, command, params),
        "layer" => layer(app, command, params, made),
        "folder" => folder(app, command, params),
        "mask" => mask(app, command, params),
        "effect" => effect(app, command, params, made),
        "material" => smart_material(command, params),
        "tool" | "brush" => tool(app, command, params),
        "viewport" | "view" => viewport(app, command, params),
        "camera" => camera(app, command, params),
        "swatch" => swatch(command, params),
        "edit" => edit(app, command, params),
        _ => Err(format!("no way through the window for {area} commands")),
    }
}

/// Whether a command may have a way through the window: only those are run on trial first. Commands that write or read
/// files never are.
pub(super) fn known(command: &str) -> bool {
    const AREAS: [&str; 10] = ["textureSet.", "layer.", "folder.", "mask.", "effect.", "tool.", "viewport.", "camera.", "swatch.", "view.solo"];
    const OWN: [&str; 4] = ["material.apply", "brush.preset.apply", "edit.undo", "edit.redo"];
    let files = ["save", "export", "load", "import", "store"].iter().any(|word| command.contains(word));
    !files && (OWN.contains(&command) || AREAS.iter().any(|area| command.starts_with(area)))
}

// ---- small pieces of a way

fn click(at: At) -> Step {
    Step::click(at)
}

fn spot(name: impl Into<String>) -> At {
    At::Spot(name.into())
}

fn named(label: &str) -> At {
    At::Named(tr(label).to_owned())
}

fn item(label: &str) -> At {
    At::Item(tr(label).to_owned())
}

fn row(id: LayerId) -> At {
    At::Row(id, Part::Row)
}

const CTRL: Mods = Mods { cmd: true, ctrl: false, alt: false, shift: false };
const SHIFT: Mods = Mods { cmd: false, ctrl: false, alt: false, shift: true };
const ALT: Mods = Mods { cmd: false, ctrl: false, alt: true, shift: false };
const ALT_SHIFT: Mods = Mods { cmd: false, ctrl: false, alt: true, shift: true };

/// What is in a text field the step before opened, replaced by `text` and confirmed
fn retype(text: &str) -> Vec<Step> {
    let mut steps = vec![Step::key(Key::A, CTRL, "Ctrl+A")];
    if text.is_empty() {
        steps.push(Step::key(Key::Backspace, Mods::default(), "Backspace"));
    } else {
        steps.push(Step::new(At::Here, Do::Type(text.to_owned())));
    }
    steps.push(Step::key(Key::Enter, Mods::default(), "Enter"));
    steps
}

/// The command's own shortcut, as the window takes it
fn keyed(app: &TextureCraftApp, id: &str) -> Option<Step> {
    let chord = app.bindings.chord(id)?;
    let shown = app.bindings.hint(id).map_or_else(|| id.to_owned(), |hint| hint.into_owned());
    Some(Step::key(chord.key, chord.mods, &shown))
}

/// A right-click on `on`, then each item of the menu it opens
fn menu(on: At, items: &[&str]) -> Vec<Step> {
    let mut steps = vec![Step::context(on)];
    steps.extend(items.iter().map(|label| click(item(label))));
    steps
}

/// A number typed into the value of the control labelled `label`
fn typed_value(label: &str, value: f64, decimals: usize) -> Vec<Step> {
    let mut steps = vec![click(spot(format!("value {}", plain(label))))];
    steps.extend(retype(&number(value, decimals)));
    steps
}

fn number(value: f64, decimals: usize) -> String {
    let text = format!("{value:.decimals$}");
    if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.').to_owned() } else { text }
}

/// Keys the way does not use: what it is done on, what the window keeps apart from the command
fn only(params: &Value, keys: &[&str]) -> Result<(), String> {
    let Some(object) = params.as_object() else { return Ok(()) };
    match object.keys().find(|key| !keys.contains(&key.as_str()) && key.as_str() != "merge") {
        Some(key) => Err(format!("no way through the window for its value `{key}`")),
        None => Ok(()),
    }
}

fn text<'a>(params: &'a Value, key: &str) -> Option<&'a str> {
    params.get(key).and_then(Value::as_str)
}

fn flag(params: &Value, key: &str) -> Option<bool> {
    params.get(key).and_then(Value::as_bool)
}

fn float(params: &Value, key: &str) -> Option<f64> {
    params.get(key).and_then(Value::as_f64)
}

fn id(params: &Value, key: &str) -> Option<LayerId> {
    params.get(key).and_then(Value::as_u64).map(LayerId)
}

fn ids(params: &Value) -> Vec<LayerId> {
    let list = |value: &Value| value.as_array().map(|list| list.iter().filter_map(Value::as_u64).map(LayerId).collect::<Vec<_>>());
    params
        .get("layers")
        .and_then(list)
        .or_else(|| params.get("layer").and_then(|value| value.as_u64().map(|id| vec![LayerId(id)]).or_else(|| list(value))))
        .unwrap_or_default()
}

/// The layer a command names, or the selected one
fn the_layer(app: &TextureCraftApp, params: &Value) -> Result<LayerId, String> {
    ids(params).first().copied().or(app.session.selected_layer()).ok_or_else(|| "no layer named or selected".to_owned())
}

fn ts_of(app: &TextureCraftApp, params: &Value) -> usize {
    params.get("ts").and_then(Value::as_u64).map_or(app.session.ts(), |ts| ts as usize)
}

/// A colour given as `#rrggbb`, or as linear `[r, g, b]`, as the hex field takes it
fn hex(value: &Value) -> Option<String> {
    if let Some(text) = value.as_str() {
        let digits = text.trim_start_matches('#');
        return (digits.len() == 6 && digits.chars().all(|c| c.is_ascii_hexdigit())).then(|| digits.to_uppercase());
    }
    let list = value.as_array()?;
    let encode = |linear: f64| {
        let linear = linear.clamp(0.0, 1.0);
        let srgb = if linear <= 0.003_130_8 { linear * 12.92 } else { 1.055 * linear.powf(1.0 / 2.4) - 0.055 };
        (srgb * 255.0).round() as u8
    };
    let channels: Vec<u8> = list.iter().filter_map(Value::as_f64).map(encode).collect();
    (channels.len() == 3).then(|| format!("{:02X}{:02X}{:02X}", channels[0], channels[1], channels[2]))
}

/// The colour bar of a channel: its picker opens, the hex code is typed, the picker closes
fn colour(label: &str, value: &Value) -> Result<Vec<Step>, String> {
    let code = hex(value).ok_or_else(|| format!("no way to type the colour {value}"))?;
    let mut steps = vec![click(spot(format!("color_bar {label}"))), click(named("Hex color"))];
    steps.extend(retype(&code));
    steps.push(Step::new(At::Here, Do::Shut));
    Ok(steps)
}

/// The siblings a layer sits among, bottom first
fn siblings(project: &Project, id: LayerId) -> Vec<LayerId> {
    let Some((ts, parent, _)) = project.locate(id) else { return Vec::new() };
    match parent.and_then(|parent| project.layers.get(&parent)) {
        Some(folder) => match &folder.kind {
            LayerKind::Group { children, .. } => children.clone(),
            _ => Vec::new(),
        },
        None => project.texture_sets.get(ts).map(|set| set.stack.clone()).unwrap_or_default(),
    }
}

/// Folders above a layer that are closed: its row is not in the list until they open
fn closed(project: &Project, id: LayerId) -> Option<LayerId> {
    let (_, parent, _) = project.locate(id)?;
    let folder = project.layers.get(&parent?)?;
    match folder.kind {
        LayerKind::Group { collapsed: true, .. } => Some(folder.id),
        _ => closed(project, folder.id),
    }
}

/// The steps that bring a layer's row into the Layers list: its texture set picked
fn bring(app: &TextureCraftApp, id: LayerId) -> Steps {
    let project = &app.session.doc.project;
    let (ts, ..) = project.locate(id).ok_or_else(|| format!("no layer {}", id.0))?;
    if let Some(folder) = closed(project, id) {
        return Err(format!("its row is in the closed folder {}", folder.0));
    }
    Ok(if ts == app.session.ts() { Vec::new() } else { vec![click(spot(format!("texture_set_{ts}")))] })
}

/// The row's layer selected, unless it is the only one selected
fn select_row(app: &TextureCraftApp, id: LayerId) -> Steps {
    let mut steps = bring(app, id)?;
    let selected = app.session.selected_layers();
    if selected != [id] || !matches!(app.session.target, texturecraft_engine::StackTarget::Content) {
        steps.push(click(row(id)));
    }
    Ok(steps)
}

/// The layers selected as a click on the first and a Ctrl+click on each other would
fn select_rows(app: &TextureCraftApp, layers: &[LayerId]) -> Steps {
    let Some(first) = layers.first() else { return Ok(Vec::new()) };
    let mut steps = bring(app, *first)?;
    let mut selected = app.session.selected_layers();
    selected.sort_by_key(|id| id.0);
    let mut wanted = layers.to_vec();
    wanted.sort_by_key(|id| id.0);
    if selected == wanted {
        return Ok(steps);
    }
    steps.push(click(row(*first)));
    for id in &layers[1..] {
        if bring(app, *id)?.is_empty() {
            steps.push(Step::new(row(*id), Do::Click(CTRL)));
        } else {
            return Err("its layers are in more than one texture set".to_owned());
        }
    }
    Ok(steps)
}

// ---- texture sets

fn texture_set(app: &TextureCraftApp, command: &str, params: &Value) -> Steps {
    let ts = ts_of(app, params);
    let set = app.session.doc.project.texture_sets.get(ts).ok_or_else(|| format!("no texture set {ts}"))?;
    let row = || spot(format!("texture_set_{ts}"));
    match command {
        "textureSet.select" => Ok(vec![click(row())]),
        "textureSet.visible" => {
            only(params, &["ts", "visible"])?;
            Ok(vec![if flag(params, "visible") == Some(set.visible) {
                Step::new(spot(format!("texture_set_eye_{ts}")), Do::Look)
            } else {
                click(spot(format!("texture_set_eye_{ts}")))
            }])
        }
        "textureSet.visibility" => match text(params, "mode") {
            Some("solo") => {
                let mut steps = if ts == app.session.ts() { Vec::new() } else { vec![click(row())] };
                steps.push(click(named("Show only the selected texture set")));
                Ok(steps)
            }
            Some(mode) => {
                let label = match mode {
                    "hideAll" => "Hide All",
                    "invert" => "Invert Show/Hide",
                    _ => "Show All",
                };
                Ok(vec![click(spot(format!("menu button {}", tr("Show or hide texture sets")))), click(spot(format!("menu {}", tr(label))))])
            }
            None => Err("no mode".to_owned()),
        },
        "textureSet.rename" if flag(params, "reset") == Some(true) => Ok(menu(row(), &["Reset Name to Original"])),
        "textureSet.rename" => {
            let name = text(params, "name").ok_or("no name")?;
            let mut steps = vec![Step::new(row(), Do::Double)];
            steps.extend(retype(name));
            Ok(steps)
        }
        "textureSet.settings" => {
            only(params, &["ts", "description"])?;
            let description = text(params, "description").ok_or("no description")?;
            let mut steps = menu(row(), &["Edit Description"]);
            steps.extend(retype(description));
            Ok(steps)
        }
        _ => Err("no way through the window for this texture set command".to_owned()),
    }
}

// ---- layers

/// The toolbar button a command's layer is added with
fn add_button(command: &str) -> Option<&'static str> {
    Some(match command {
        "layer.add.paint" => "Add paint layer",
        "layer.add.fill" => "Add fill layer",
        "layer.add.group" => "Add folder",
        _ => return None,
    })
}

/// The item of a layer row's right-click menu that runs a command
fn row_item(app: &TextureCraftApp, command: &str, params: &Value, layer: LayerId) -> Option<&'static str> {
    let project = &app.session.doc.project;
    Some(match command {
        "layer.copy" => "Copy layer(s)",
        "layer.cut" => "Cut layer(s)",
        "layer.paste" => "Paste layer(s)",
        "layer.pasteInstance" => "Paste layer as instance",
        "layer.duplicate" => "Duplicate layer(s)",
        "layer.group" => "Group layer(s)",
        "layer.instantiateAll" if flag(params, "copy") == Some(true) => "Copy to all texture sets",
        "layer.instantiateAll" => "Instantiate across texture sets",
        "layer.flatten" if project.layers.get(&layer).is_some_and(|layer| layer.is_group()) => "Flatten folder",
        "layer.flatten" => "Flatten layer",
        "layer.flattenInstances" => "Flatten all instances",
        "layer.remove" => "Remove layer(s)",
        _ => return None,
    })
}

fn layer(app: &TextureCraftApp, command: &str, params: &Value, made: &Made<'_>) -> Steps {
    let project = &app.session.doc.project;
    if let Some(button) = add_button(command) {
        only(params, &["name", "color", "roughness", "metallic"])?;
        let new = made.reply.get("layer").and_then(Value::as_u64).map(LayerId).ok_or("the trial run made no layer")?;
        let mut steps = vec![click(named(button))];
        if let Some(name) = text(params, "name") {
            steps.push(Step::new(At::Row(new, Part::Name), Do::Double));
            steps.extend(retype(name));
        }
        if let Some(color) = params.get("color") {
            steps.extend(colour(tr(Channel::BaseColor.label()), color)?);
        }
        for (key, channel) in [("roughness", Channel::Roughness), ("metallic", Channel::Metallic)] {
            if let Some(value) = float(params, key) {
                steps.extend(typed_value(tr(channel.label()), value, 3));
            }
        }
        return Ok(steps);
    }
    let layers = ids(params);
    match command {
        "layer.select" => {
            if flag(params, "all") == Some(true) {
                let any = project.texture_sets.get(app.session.ts()).and_then(|set| set.stack.last().copied()).ok_or("no layers")?;
                return Ok(vec![Step::new(row(any), Do::Look), Step::key(Key::A, CTRL, "Ctrl+A")]);
            }
            if layers.len() > 1 {
                return select_rows(app, &layers);
            }
            let layer = *layers.first().ok_or("no layer")?;
            let mut steps = bring(app, layer)?;
            if flag(params, "toggle") == Some(true) {
                steps.push(Step::new(row(layer), Do::Click(CTRL)));
            } else if flag(params, "range") == Some(true) {
                steps.push(Step::new(row(layer), Do::Click(SHIFT)));
            } else {
                let part = match text(params, "target") {
                    Some("mask") => Part::Mask,
                    Some("content") => Part::Thumb,
                    Some(_) => return Err("an effect is selected on its own row".to_owned()),
                    None => Part::Row,
                };
                steps.push(click(At::Row(layer, part)));
            }
            Ok(steps)
        }
        "layer.visible" => {
            only(params, &["layer", "layers", "visible"])?;
            let layers = if layers.is_empty() { app.session.selected_layers() } else { layers };
            let leader = layers.first().and_then(|id| project.layers.get(id)).ok_or("no layer")?;
            let visible = flag(params, "visible").unwrap_or(!leader.visible);
            let mut steps = Vec::new();
            for id in &layers {
                let shown = project.layers.get(id).ok_or("no layer")?.visible;
                steps.extend(bring(app, *id)?);
                if shown != visible {
                    steps.push(click(At::Row(*id, Part::Eye)));
                }
            }
            if steps.is_empty() {
                steps.push(Step::new(At::Row(leader.id, Part::Eye), Do::Look));
            }
            Ok(steps)
        }
        "layer.rename" => {
            let layer = the_layer(app, params)?;
            let name = text(params, "name").ok_or("no name")?;
            let mut steps = bring(app, layer)?;
            steps.push(Step::new(At::Row(layer, Part::Name), Do::Double));
            steps.extend(retype(name));
            Ok(steps)
        }
        "layer.colorTag" => {
            let layer = the_layer(app, params)?;
            let chip = params.get("tag").and_then(Value::as_u64).map_or_else(|| "layer_tag_none".to_owned(), |tag| format!("layer_tag_{tag}"));
            let mut steps = bring(app, layer)?;
            steps.push(Step::context(row(layer)));
            steps.push(click(spot(chip)));
            Ok(steps)
        }
        "layer.move" => move_layer(app, params, made),
        "layer.blend" => blend(app, params),
        "layer.set" => layer_set(app, params),
        "layer.pickAt" => {
            only(params, &["x", "y", "viewport"])?;
            Ok(vec![Step::new(view_point(app, params)?, Do::HoldClick(Key::R, "R".to_owned()))])
        }
        "layer.paste" | "layer.pasteInstance" => {
            only(params, &[])?;
            let on = app.session.selected_layer().ok_or("pasting goes above the selected layer, and none is")?;
            let item = row_item(app, command, params, on).ok_or("no item")?;
            let mut steps = bring(app, on)?;
            steps.extend(menu(row(on), &[item]));
            Ok(steps)
        }
        "layer.remove" if layers.len() <= 1 => {
            let layer = the_layer(app, params)?;
            let mut steps = select_row(app, layer)?;
            steps.push(click(named("Remove layer")));
            Ok(steps)
        }
        "layer.remove" | "layer.duplicate" | "layer.group" if layers.len() > 1 => {
            only(params, &["layer", "layers"])?;
            let mut steps = select_rows(app, &layers)?;
            let item = row_item(app, command, params, layers[0]).ok_or("no item")?;
            steps.extend(menu(row(layers[0]), &[item]));
            Ok(steps)
        }
        _ => {
            let layer = the_layer(app, params)?;
            let item = row_item(app, command, params, layer).ok_or_else(|| format!("no way through the window for {command}"))?;
            only(params, &["layer", "layers", "copy"])?;
            let mut steps = bring(app, layer)?;
            steps.extend(menu(row(layer), &[item]));
            Ok(steps)
        }
    }
}

/// A drag of the row to where the command puts it: onto the row it ends up above, the middle of the folder it goes
/// into, or under the list's last row
fn move_layer(app: &TextureCraftApp, params: &Value, made: &Made<'_>) -> Steps {
    only(params, &["layer", "index", "above", "inside", "delta"])?;
    if params.get("layers").is_some() {
        return Err("several rows are dragged one at a time".to_owned());
    }
    let layer = the_layer(app, params)?;
    let mut steps = bring(app, layer)?;
    let after = made.after;
    let (ts, parent, _) = after.locate(layer).ok_or("the trial run lost the layer")?;
    if ts != app.session.ts() {
        return Err("a move to another texture set".to_owned());
    }
    let stack = siblings(after, layer);
    let at = stack.iter().position(|found| *found == layer).ok_or("the layer is not in its stack")?;
    let below = at.checked_sub(1).and_then(|below| stack.get(below)).copied();
    let to = match (below, parent) {
        // Dropped on a row, a layer goes above it; on a folder's row away from its middle too
        (Some(below), _) if after.layers.get(&below).is_some_and(|layer| layer.is_group()) => At::RowAt(below, 0.12),
        (Some(below), _) => row(below),
        // The only one in its folder, or the bottom of it: into the folder
        (None, Some(folder)) if stack.len() == 1 => row(folder),
        (None, Some(_)) => return Err("the bottom of a folder that holds other layers".to_owned()),
        (None, None) => {
            let bottom = app.session.doc.project.texture_sets.get(ts).and_then(|set| set.stack.first().copied()).ok_or("no layers")?;
            At::Under(bottom)
        }
    };
    if to == row(layer) {
        return Err("it stays where it is".to_owned());
    }
    steps.push(Step::drag(row(layer), to));
    Ok(steps)
}

/// One channel's blending, as the row's mode and opacity show it once the channel list shows that channel
fn blend(app: &TextureCraftApp, params: &Value) -> Steps {
    only(params, &["layer", "channel", "mode", "opacity", "blend"])?;
    let layer = the_layer(app, params)?;
    let channel = text(params, "channel").and_then(Channel::parse).ok_or("one channel's blending, or every channel's through Blending options")?;
    let mut steps = bring(app, layer)?;
    if app.ui.layer_material_view || app.ui.layer_channel != channel {
        steps.push(click(spot("layer_channel")));
        steps.push(click(spot(format!("channel {}", tr(channel.label())))));
    }
    if let Some(mode) = text(params, "mode").or(text(params, "blend")) {
        let mode = BlendMode::parse(mode).ok_or("no such blending mode")?;
        steps.push(click(At::Row(layer, Part::Mode)));
        steps.push(click(item(mode.label())));
    }
    if let Some(opacity) = float(params, "opacity") {
        steps.push(click(At::Row(layer, Part::Opacity)));
        steps.extend(retype(&number(opacity * 100.0, 0)));
    }
    Ok(steps)
}

/// The geometry mask from the row's menu, the mask's height settings in Properties once the mask is selected
fn layer_set(app: &TextureCraftApp, params: &Value) -> Steps {
    only(params, &["layer", "heightMask", "geometryMask"])?;
    let layer = the_layer(app, params)?;
    let project = &app.session.doc.project;
    let mut steps = bring(app, layer)?;
    if let Some(wanted) = params.get("geometryMask") {
        let ts = project.locate(layer).map_or(app.session.ts(), |(ts, ..)| ts);
        let parts = texturecraft_engine::set_cmds::parts(&app.session, ts);
        let shown = project.layers.get(&layer).and_then(|layer| layer.geometry_mask.clone()).unwrap_or_else(|| parts.clone());
        let item = match wanted.as_array() {
            None => tr("Show on all parts").to_owned(),
            Some(list) => {
                let wanted: Vec<&str> = list.iter().filter_map(Value::as_str).collect();
                let changes: Vec<&String> = parts.iter().filter(|part| shown.contains(part) != wanted.contains(&part.as_str())).collect();
                match changes.as_slice() {
                    [one] => (*one).clone(),
                    _ => return Err("more than one part's check changes".to_owned()),
                }
            }
        };
        steps.push(Step::context(row(layer)));
        steps.push(click(item("Geometry mask")));
        steps.push(click(At::Item(item)));
    }
    if let Some(height) = params.get("heightMask") {
        let on = project.content_layer(layer).is_some_and(|content| content.height_mask.enabled);
        let wanted = height.as_bool().or_else(|| flag(height, "enabled"));
        steps.push(click(At::Row(layer, Part::Mask)));
        if wanted.is_some_and(|wanted| wanted != on) {
            steps.push(click(spot("height_mask_toggle")));
        }
        if let Some(contrast) = float(height, "contrast") {
            steps.extend(typed_value("Contrast", contrast, 2));
        }
        if let Some(offset) = float(height, "offset") {
            steps.extend(typed_value("Height offset", offset, 2));
        }
    }
    Ok(steps)
}

// ---- fills and folders

fn fill(app: &TextureCraftApp, command: &str, params: &Value) -> Steps {
    let project = &app.session.doc.project;
    let owner = match id(params, "effect") {
        Some(effect) => project.effect(effect).map(|(owner, _)| owner).ok_or("no such effect")?,
        None => the_layer(app, params)?,
    };
    if params.get("effect").is_some() {
        return Err("a fill effect's settings".to_owned());
    }
    let mut steps = select_row(app, owner)?;
    match command {
        "layer.fill.set" => {
            only(params, &["layer", "channel", "color", "value"])?;
            let channel = text(params, "channel").and_then(Channel::parse).ok_or("no channel")?;
            let label = tr(channel.label());
            if let Some(color) = params.get("color") {
                steps.extend(colour(label, color)?);
            } else if let Some(value) = float(params, "value") {
                steps.extend(typed_value(label, value, 3));
            } else {
                return Err("no colour or value".to_owned());
            }
        }
        "layer.fill.material" => {
            only(params, &["layer", "material"])?;
            let material = text(params, "material").and_then(texturecraft_engine::materials::find).ok_or("no material, or back to the defaults")?;
            steps.push(click(spot(format!("segment {}", tr("Material")))));
            steps.push(click(spot("material_card")));
            steps.push(click(spot(format!("tile {}", tr(material.label)))));
        }
        "layer.fill.projection" => {
            only(params, &["layer", "projection"])?;
            let wanted = text(params, "projection").ok_or("no projection")?;
            let kind = crate::projection_kind::ProjectionKind::ALL.into_iter().find(|kind| kind.id() == wanted).ok_or("no such projection")?;
            let dropdown = format!("dropdown {}", tr("Projection"));
            steps.push(click(spot(dropdown)));
            steps.push(click(spot(format!("option {}", tr(kind.label())))));
        }
        "layer.fill.resetProjection" => {
            only(params, &["layer"])?;
            steps.push(click(spot(format!("reset {}", tr("Fill")))));
        }
        "layer.fill.resetFrame" => {
            only(params, &["layer"])?;
            steps.push(click(named("Reset frame")));
        }
        "layer.fill.copyChannel" => {
            only(params, &["layer", "from", "to"])?;
            let channel = |key: &str| text(params, key).and_then(Channel::parse);
            let (from, to) = channel("from").zip(channel("to")).ok_or("no channels")?;
            steps.extend(menu(spot(format!("slot {}", from.id())), &["Copy settings to", to.label()]));
        }
        _ => return Err(format!("no way through the window for {command}")),
    }
    Ok(steps)
}

fn folder(app: &TextureCraftApp, command: &str, params: &Value) -> Steps {
    let folder = the_layer(app, params)?;
    let mut steps = select_row(app, folder)?;
    match command {
        "folder.contents.set" => {
            only(params, &["layer", "scale", "rotation"])?;
            if let Some(scale) = float(params, "scale") {
                steps.extend(typed_value("Scale", scale, 2));
            }
            if let Some(rotation) = float(params, "rotation") {
                steps.extend(typed_value("Rotation", rotation, 1));
            }
        }
        "folder.contents.reset" => steps.push(click(spot(format!("reset {}", tr("Contents"))))),
        "folder.randomizeSeeds" => steps.push(click(named("Randomize seeds"))),
        _ => return Err(format!("no way through the window for {command}")),
    }
    Ok(steps)
}

// ---- masks

/// The Add mask menu's item for a command
fn mask_item(command: &str) -> Option<&'static str> {
    Some(match command {
        "mask.add.white" => "White",
        "mask.add.black" => "Black",
        "mask.add.colorSelection" => "Color selection",
        "mask.add.heightCombination" => "Height combination",
        _ => return None,
    })
}

fn mask(app: &TextureCraftApp, command: &str, params: &Value) -> Steps {
    let layer = the_layer(app, params)?;
    let project = &app.session.doc.project;
    if let Some(short) = mask_item(command) {
        only(params, &["layer"])?;
        let mut steps = select_row(app, layer)?;
        steps.push(click(spot(format!("menu button {}", tr("Add mask")))));
        steps.push(click(spot(format!("menu {}", tr(short)))));
        return Ok(steps);
    }
    let label = match command {
        "mask.invert" => "Invert mask",
        "mask.invertBackground" => "Invert mask background",
        "mask.clear" => "Clear mask",
        "mask.remove" => "Remove mask",
        "mask.copy" => "Copy mask",
        "mask.paste" => "Paste mask",
        "mask.toggle" => {
            only(params, &["layer", "enabled"])?;
            let on = project.layers.get(&project.mask_owner(layer)).and_then(|owner| owner.mask.as_ref()).is_some_and(|mask| mask.enabled);
            if flag(params, "enabled") == Some(on) {
                return Ok(vec![Step::new(At::Row(layer, Part::Mask), Do::Look)]);
            }
            "Toggle mask"
        }
        "mask.smart.apply" => {
            only(params, &["layer", "name"])?;
            let smart = text(params, "name").and_then(texturecraft_engine::smart_masks::find).ok_or("no such smart mask")?;
            let mut steps = select_row(app, layer)?;
            steps.push(click(spot(format!("shelf tab {}", tr("Smart masks")))));
            steps.push(click(spot(format!("shelf {}", smart.label))));
            return Ok(steps);
        }
        _ => return Err(format!("no way through the window for {command}")),
    };
    only(params, &["layer", "enabled"])?;
    let mut steps = bring(app, layer)?;
    steps.extend(menu(row(layer), &[label]));
    Ok(steps)
}

// ---- effects

/// The Add effect menu's item for a command
fn effect_item(command: &str) -> Option<&'static str> {
    Some(match command {
        "effect.add.generator" => "Generator",
        "effect.add.paint" => "Paint",
        "effect.add.fill" => "Fill",
        "effect.add.levels" => "Levels",
        "effect.add.compare" => "Compare mask",
        "effect.add.filter" => "Filter",
        "effect.add.colorSelection" => "Color selection",
        "effect.add.anchor" => "Anchor point",
        _ => return None,
    })
}

/// The steps that show an effect's own row: its layer's effects opened from the thumbnail they hang off
fn effect_row(app: &TextureCraftApp, effect: LayerId) -> Steps {
    let project = &app.session.doc.project;
    let (owner, _) = project.effect(effect).ok_or("no such effect")?;
    let mut steps = bring(app, owner)?;
    let in_mask = !project.layers.get(&owner).is_some_and(|layer| layer.content_effects.iter().any(|found| found.id == effect));
    if app.layer_panel.expanded_effects != Some((owner, in_mask)) {
        steps.push(click(At::Row(owner, if in_mask { Part::Mask } else { Part::Thumb })));
    }
    Ok(steps)
}

fn effect(app: &TextureCraftApp, command: &str, params: &Value, made: &Made<'_>) -> Steps {
    let project = &app.session.doc.project;
    if let Some(short) = effect_item(command) {
        only(params, &["layer", "target", "name", "generator", "filter"])?;
        let layer = the_layer(app, params)?;
        let new = made.reply.get("effect").and_then(Value::as_u64).map(LayerId).ok_or("the trial run made no effect")?;
        let mut steps = bring(app, layer)?;
        let mask = text(params, "target") == Some("mask") || matches!(command, "effect.add.generator" | "effect.add.compare" | "effect.add.colorSelection");
        let has_mask = project.layers.get(&layer).is_some_and(|layer| layer.mask.is_some());
        steps.push(click(At::Row(layer, if mask && has_mask { Part::Mask } else { Part::Thumb })));
        steps.push(click(spot(format!("menu button {}", tr("Add effect")))));
        steps.push(click(spot(format!("menu {}", tr(short)))));
        if params.get("generator").is_some() {
            let label = made_kind(made.after, new).ok_or("no generator label")?;
            steps.push(click(spot("generator_card")));
            steps.push(click(At::Named(label)));
        }
        if let Some(filter) = text(params, "filter") {
            let def = texturecraft_engine::filter_lib::find(filter).ok_or("no such filter")?;
            steps.push(click(named(def.label)));
        }
        if let Some(name) = text(params, "name") {
            steps.push(Step::new(At::Row(new, Part::Name), Do::Double));
            steps.extend(retype(name));
        }
        return Ok(steps);
    }
    if command == "effect.paste" {
        only(params, &[])?;
        let on = app.session.selected_layer().ok_or("no layer selected")?;
        let mut steps = bring(app, on)?;
        steps.extend(menu(row(on), &["Paste effect"]));
        return Ok(steps);
    }
    let effect = id(params, "effect")
        .or(match app.session.target {
            texturecraft_engine::StackTarget::Effect(effect) => Some(effect),
            _ => None,
        })
        .ok_or("no effect named or selected")?;
    let (owner, found) = project.effect(effect).ok_or("no such effect")?;
    let mut steps = effect_row(app, effect)?;
    let at = |part: Part| At::Row(effect, part);
    let has = |key: &str| params.get(key).is_some();
    match command {
        "effect.set" if has("visible") => {
            only(params, &["effect", "visible"])?;
            if flag(params, "visible") == Some(found.visible) {
                steps.push(Step::new(at(Part::Eye), Do::Look));
            } else {
                steps.push(click(at(Part::Eye)));
            }
        }
        "effect.set" if has("name") => {
            only(params, &["effect", "name"])?;
            steps.push(Step::new(at(Part::Name), Do::Double));
            steps.extend(retype(text(params, "name").unwrap_or_default()));
        }
        "effect.set" if has("opacity") && !has("channel") && params.as_object().is_some_and(|o| o.len() == 2) => {
            steps.push(click(at(Part::Opacity)));
            steps.extend(retype(&number(float(params, "opacity").unwrap_or(1.0) * 100.0, 0)));
        }
        "effect.set" => {
            steps.push(click(at(Part::Row)));
            let object = params.as_object().ok_or("no values")?;
            for (key, value) in object {
                if matches!(key.as_str(), "effect" | "merge") {
                    continue;
                }
                let value = value.as_f64().ok_or_else(|| format!("no way through the window for its value `{key}`"))?;
                steps.extend(typed_value(slider_label(key), value, 3));
            }
        }
        "effect.remove" => steps.push(click(at(Part::Remove))),
        "effect.move" | "effect.moveUp" | "effect.moveDown" => {
            let stack: Vec<LayerId> = {
                let layer = project.layers.get(&owner).ok_or("no owner")?;
                let in_content = layer.content_effects.iter().any(|e| e.id == effect);
                let list = if in_content { &layer.content_effects } else { &layer.mask.as_ref().ok_or("no mask")?.effects };
                list.iter().map(|e| e.id).collect()
            };
            let from = stack.iter().position(|e| *e == effect).ok_or("not in its stack")?;
            let to = match command {
                "effect.moveUp" => from + 1,
                "effect.moveDown" => from.checked_sub(1).ok_or("already at the bottom")?,
                _ => params.get("index").and_then(Value::as_u64).ok_or("no index")? as usize,
            };
            let target = *stack.get(to.min(stack.len().saturating_sub(1))).ok_or("no place")?;
            if target == effect {
                return Err("it stays where it is".to_owned());
            }
            steps.push(Step::drag(at(Part::Row), At::Row(target, Part::Row)));
        }
        "effect.copy" => steps.extend(menu(at(Part::Row), &["Copy effect"])),
        "effect.cut" => steps.extend(menu(at(Part::Row), &["Cut effect"])),
        "effect.duplicate" => steps.extend(menu(at(Part::Row), &["Duplicate effect"])),
        "effect.blending.copy" => steps.extend(menu(at(Part::Row), &["Blending options", "Copy channel blending"])),
        "effect.blending.paste" => steps.extend(menu(at(Part::Row), &["Blending options", "Paste channel blending"])),
        "effect.blending.modeToEveryChannel" => steps.extend(menu(at(Part::Row), &["Blending options", "Use this blend mode on every channel"])),
        "effect.blending.opacityToEveryChannel" => steps.extend(menu(at(Part::Row), &["Blending options", "Use this opacity on every channel"])),
        "effect.blending.bothToEveryChannel" => steps.extend(menu(at(Part::Row), &["Blending options", "Use both on every channel"])),
        "effect.filter.restoreDefaults" => {
            steps.push(click(at(Part::Row)));
            steps.push(click(named("Restore defaults")));
        }
        "effect.generator.pickPoint" => {
            only(params, &["effect", "point", "x", "y", "viewport"])?;
            steps.push(click(at(Part::Row)));
            steps.push(click(named("Pick on mesh")));
            steps.push(click(view_point(app, params)?));
        }
        _ => return Err(format!("no way through the window for {command}")),
    }
    Ok(steps)
}

/// The label a generator's kind shows in its dropdown
fn made_kind(after: &Project, effect: LayerId) -> Option<String> {
    let (_, found) = after.effect(effect)?;
    match &found.kind {
        texturecraft_engine::core::EffectKind::Generator(generator) => Some(tr(generator.kind.label()).to_owned()),
        _ => None,
    }
}

/// The slider an `effect.set` key moves
fn slider_label(key: &str) -> &str {
    match key {
        "wearLevel" => "Dirt Coverage",
        "wearContrast" => "Dirt Definition",
        "grungeAmount" => "Pattern Influence",
        "grungeScale" => "Pattern Repeats",
        "edgesMasking" => "Keep Raised Edges Clean",
        "edgesSmoothness" => "Edge Falloff",
        "aoMasking" => "Keep Recesses Clean",
        "curvatureWeight" => "Convex Edge Influence",
        "triplanarContrast" => "Projection Blend Hardness",
        other => other,
    }
}

// ---- smart materials

fn smart_material(command: &str, params: &Value) -> Steps {
    if command != "material.apply" {
        return Err(format!("no way through the window for {command}"));
    }
    only(params, &["material"])?;
    let material = text(params, "material").and_then(texturecraft_engine::materials::find).ok_or("no such smart material")?;
    Ok(vec![click(spot(format!("menu button {}", tr("Add smart material")))), click(spot(format!("tile {}", tr(material.label))))])
}

// ---- tools

/// A point of the 3D view a command names, in the view's own pixels
fn view_point(app: &TextureCraftApp, params: &Value) -> Result<At, String> {
    let points = stroke(app, params);
    points.first().map(|point| At::View(*point)).ok_or_else(|| "no point".to_owned())
}

/// A command's points in the 3D view's own pixels
fn stroke(app: &TextureCraftApp, params: &Value) -> Vec<egui::Vec2> {
    let pair = |value: &Value| Some(egui::vec2(value.get(0)?.as_f64()? as f32, value.get(1)?.as_f64()? as f32));
    let view = egui::vec2(app.session.viewport.x, app.session.viewport.y);
    let given = params.get("viewport").and_then(pair).unwrap_or(view).max(egui::Vec2::splat(1.0));
    let scale = view / given;
    let single = || Some(vec![egui::vec2(float(params, "x")? as f32, float(params, "y")? as f32)]);
    let points: Option<Vec<egui::Vec2>> = params.get("points").and_then(Value::as_array).map(|points| points.iter().filter_map(pair).collect());
    points.or_else(single).unwrap_or_default().into_iter().map(|point| point * scale).collect()
}

/// A drag through every point: a brush stroke
fn trace(points: Vec<At>) -> Result<Step, String> {
    let mut points = points.into_iter();
    let first = points.next().ok_or("no points")?;
    let rest: Vec<At> = points.collect();
    if rest.is_empty() {
        return Ok(click(first));
    }
    Ok(Step::new(first, Do::Trace(rest)))
}

fn tool_button(app: &TextureCraftApp, tool: Tool) -> Vec<Step> {
    if app.session.tool.tool == tool { Vec::new() } else { vec![click(named(tool.label()))] }
}

fn tool(app: &TextureCraftApp, command: &str, params: &Value) -> Steps {
    let shortcut = |id: &str| keyed(app, id).ok_or_else(|| format!("{id} has no key"));
    let tool_of = |id: &str| Tool::parse(id);
    match command {
        "tool.select" => {
            let tool = text(params, "tool").and_then(tool_of).ok_or("no such tool")?;
            Ok(vec![click(named(tool.label()))])
        }
        "tool.paint" | "tool.eraser" | "tool.projection" | "tool.polygonFill" | "tool.smudge" | "tool.colorPicker" => Ok(vec![shortcut(command)?]),
        "tool.clone" | "tool.geometryMask" => {
            let tool = tool_of(command.trim_start_matches("tool.")).ok_or("no such tool")?;
            Ok(vec![click(named(tool.label()))])
        }
        "tool.clone.relative" | "tool.clone.absolute" => {
            let relative = command == "tool.clone.relative";
            let mut steps = tool_button(app, Tool::Clone);
            if app.session.tool.clone_aligned != relative || !steps.is_empty() {
                steps.push(click(named("Aligned")));
            }
            Ok(steps)
        }
        "tool.swapMaskValue" => Ok(vec![shortcut(command)?]),
        "tool.fillMode" => {
            let label = match text(params, "mode") {
                Some("triangle") => "Triangle fill",
                Some("polygon") => "Polygon fill",
                Some("mesh") => "Mesh fill",
                Some("uvIsland") => "UV island fill",
                _ => return Err("no such fill mode".to_owned()),
            };
            Ok(vec![click(named(label))])
        }
        "tool.fillSelection" => {
            only(params, &["hitTest"])?;
            let label = match text(params, "hitTest") {
                Some("intersection") => "Intersection: fill polygons the rectangle touches",
                Some("containedCenter") => "Contained center: fill polygons whose center is in the rectangle",
                _ => return Err("no hit test".to_owned()),
            };
            Ok(vec![click(named(label))])
        }
        "tool.brush" => {
            let object = params.as_object().ok_or("no values")?;
            let mut steps = Vec::new();
            for (key, value) in object {
                let value = value.as_f64().ok_or_else(|| format!("no way through the window for its value `{key}`"))?;
                let label = match key.as_str() {
                    "size" => "Size",
                    "flow" => "Flow",
                    "opacity" => "Opacity",
                    "hardness" => "Hardness",
                    "spacing" => "Spacing",
                    _ => return Err(format!("no way through the window for its value `{key}`")),
                };
                steps.push(Step::new(At::Slider(tr(label).to_owned(), value as f32), Do::Click(Mods::default())));
            }
            Ok(steps)
        }
        "brush.preset.apply" => {
            let preset = text(params, "preset").and_then(texturecraft_engine::paint::presets::find_preset).ok_or("no such preset")?;
            Ok(vec![click(spot("brush_presets")), click(named(preset.label))])
        }
        "tool.material" => {
            only(params, &["channel", "color", "value", "solo", "enabled"])?;
            let channel = text(params, "channel").and_then(Channel::parse).ok_or("no channel")?;
            let label = tr(channel.label());
            let mut steps = vec![click(spot(format!("section_tab_{}", tr("Material"))))];
            if let Some(color) = params.get("color") {
                steps.extend(colour(label, color)?);
            } else if let Some(value) = float(params, "value") {
                steps.extend(typed_value(label, value, 3));
            } else if flag(params, "solo") == Some(true) {
                let pill = format!("pill {}", tr(crate::fill_material_panel::pill_name(channel)));
                steps.push(Step::new(spot(pill), Do::Click(ALT)));
            } else if params.get("enabled").is_some() {
                let pill = format!("pill {}", tr(crate::fill_material_panel::pill_name(channel)));
                steps.push(click(spot(pill)));
            } else {
                return Err("no value".to_owned());
            }
            Ok(steps)
        }
        "tool.stroke" => {
            only(params, &["points", "viewport"])?;
            Ok(vec![trace(stroke(app, params).into_iter().map(At::View).collect())?])
        }
        "tool.strokeUv" => {
            only(params, &["points"])?;
            let points = params.get("points").and_then(Value::as_array).ok_or("no points")?;
            let uv: Vec<At> = points.iter().filter_map(|p| Some(At::Uv(p.get(0)?.as_f64()? as f32, p.get(1)?.as_f64()? as f32))).collect();
            Ok(vec![trace(uv)?])
        }
        "tool.click" => {
            if params.get("x0").is_some() {
                only(params, &["x0", "y0", "x1", "y1", "viewport"])?;
                let corner = |x: &str, y: &str| -> Result<At, String> {
                    let point = serde_json::json!({"x": float(params, x), "y": float(params, y), "viewport": params.get("viewport")});
                    view_point(app, &point)
                };
                return Ok(vec![Step::drag(corner("x0", "y0")?, corner("x1", "y1")?)]);
            }
            only(params, &["x", "y", "viewport"])?;
            Ok(vec![click(view_point(app, params)?)])
        }
        "tool.cloneSource" => {
            only(params, &["x", "y", "viewport"])?;
            Ok(vec![Step::new(view_point(app, params)?, Do::HoldClick(Key::V, "V".to_owned()))])
        }
        "tool.path" => {
            only(params, &["points", "viewport"])?;
            let mut steps = tool_button(app, Tool::Path);
            steps.extend(stroke(app, params).into_iter().map(|point| click(At::View(point))));
            Ok(steps)
        }
        _ => Err(format!("no way through the window for {command}")),
    }
}

// ---- the view and the camera

/// The items of the Viewport menu that run a command, its Camera submenu first where the item is in it
fn viewport_menu(app: &TextureCraftApp, command: &str, params: &Value) -> Option<Vec<String>> {
    let camera = |label: &str| Some(vec![tr("Camera").to_owned(), tr(label).to_owned()]);
    let view = match command {
        "camera.view" => text(params, "view").map(|view| format!("camera.view.{view}")),
        _ if command.starts_with("camera.view.") => Some(command.to_owned()),
        _ => None,
    };
    if let Some(view) = view {
        return crate::menus::CAMERA_VIEWS.iter().find(|(_, id)| *id == view).and_then(|(label, _)| camera(label));
    }
    let free = match command {
        "camera.rotation" => text(params, "mode").map(|mode| mode == "free"),
        "camera.rotation.free" => Some(true),
        "camera.rotation.constrained" => Some(false),
        _ => None,
    };
    if let Some(free) = free {
        return camera(if free { "Free rotation" } else { "Constrained rotation" });
    }
    if let Some(number) = command.strip_prefix("camera.bookmark").and_then(|number| number.parse::<usize>().ok()) {
        return (number <= app.session.doc.project.cameras.len())
            .then(|| vec![tr("Camera").to_owned(), crate::i18n::trf("Go to camera {number}", &[("number", &number)])]);
    }
    match command {
        "camera.perspective" => camera("Perspective"),
        "camera.orthographic" => camera("Orthographic"),
        "camera.next" => camera("Next camera"),
        "camera.previous" => camera("Previous camera"),
        _ => None,
    }
}

fn through_menubar(items: Vec<String>) -> Vec<Step> {
    let mut steps = vec![click(spot(format!("menubar {}", tr("Viewport"))))];
    steps.extend(items.into_iter().map(|label| click(At::Item(label))));
    steps
}

fn viewport(app: &TextureCraftApp, command: &str, params: &Value) -> Steps {
    match command {
        "viewport.view" => {
            only(params, &["mode"])?;
            let mode = text(params, "mode").ok_or("no mode")?;
            let label = match mode {
                "material" => tr("Material").to_owned(),
                "uvChecker" => tr("UV checker").to_owned(),
                "normalHeightMesh" => tr(texturecraft_engine::NORMAL_HEIGHT_MESH_LABEL).to_owned(),
                other => match Channel::parse(other) {
                    Some(channel) => tr(crate::view_mode_picker::channel_label(channel)).to_owned(),
                    None => return Err(format!("no way through the window for the view {other}")),
                },
            };
            Ok(vec![click(spot("v3d_mode")), click(At::Item(label))])
        }
        "view.solo" => {
            only(params, &["layer", "ignoreMask"])?;
            let layer = match params.get("layer") {
                Some(Value::Null) => app.session.solo.as_ref().map(|solo| solo.layer).ok_or("nothing is soloed")?,
                _ => the_layer(app, params)?,
            };
            let mods = if flag(params, "ignoreMask") == Some(true) { ALT_SHIFT } else { ALT };
            let mut steps = bring(app, layer)?;
            steps.push(Step::new(At::Row(layer, Part::Eye), Do::Click(mods)));
            Ok(steps)
        }
        "viewport.quickMask" | "viewport.quickMask.edit" | "viewport.quickMask.invert" | "viewport.quickMask.toggleEdit" | "viewport.quickMask.clear" => {
            let quick = &app.session.quick_mask;
            let wanted = flag(params, "enabled").or(flag(params, "editing"));
            let now = if command == "viewport.quickMask" { quick.enabled } else { quick.editing };
            if wanted == Some(now) {
                return Err("it is so already".to_owned());
            }
            if let Some(step) = keyed(app, command) {
                return Ok(vec![step]);
            }
            let label = match command {
                "viewport.quickMask" => "Enable Quick Mask",
                "viewport.quickMask.invert" => "Invert Quick Mask",
                "viewport.quickMask.clear" => "Clear Quick Mask",
                _ => "Edit Quick Mask",
            };
            Ok(through_menubar(vec![tr(label).to_owned()]))
        }
        "viewport.frame" if text(params, "target") == Some("selection") => viewport(app, "viewport.frameSelection", &Value::Null),
        "viewport.frameSelection" => Ok(through_menubar(vec![tr("Frame texture set").to_owned()])),
        _ => {
            only(params, &["target"])?;
            keyed(app, command).map(|step| vec![step]).ok_or_else(|| format!("no way through the window for {command}"))
        }
    }
}

fn camera(app: &TextureCraftApp, command: &str, params: &Value) -> Steps {
    if let Some(items) = viewport_menu(app, command, params) {
        if let Some(step) = keyed(app, command) {
            return Ok(vec![step]);
        }
        return Ok(through_menubar(items));
    }
    let cameras = &app.session.doc.project.cameras;
    let index = || -> Result<usize, String> {
        if let Some(index) = params.get("index").and_then(Value::as_u64) {
            return Ok(index as usize);
        }
        let name = text(params, "name").ok_or("no camera named")?;
        cameras.iter().position(|camera| camera.name == name).ok_or_else(|| format!("no camera {name}"))
    };
    let display = || {
        if app.ui.dock.is_visible(crate::docking::Panel::Display) { Vec::new() } else { vec![click(named("Display Settings"))] }
    };
    match command {
        "camera.select" => {
            let label = match params.get("index").or(params.get("name")) {
                None | Some(Value::Null) => tr(texturecraft_engine::camera_cmds::DEFAULT_CAMERA).to_owned(),
                _ => cameras.get(index()?).map(|camera| camera.name.clone()).ok_or("no such camera")?,
            };
            Ok(vec![click(spot("v3d_cam")), click(At::Item(label))])
        }
        "camera.add" => {
            let mut steps = vec![click(spot("v3d_cam")), click(item("Save view as camera"))];
            if let Some(name) = text(params, "name") {
                steps.extend(display());
                steps.push(click(spot(format!("camera_name {}", cameras.len()))));
                steps.extend(retype(name));
            }
            Ok(steps)
        }
        "camera.rename" => {
            let to = text(params, "to").ok_or("no name")?;
            let mut steps = display();
            steps.push(click(spot(format!("camera_name {}", index()?))));
            steps.extend(retype(to));
            Ok(steps)
        }
        "camera.remove" => {
            let mut steps = display();
            steps.push(click(spot(format!("camera_delete {}", index()?))));
            Ok(steps)
        }
        "camera.orbit" | "camera.snapRotate" | "camera.snapRotate.left" | "camera.snapRotate.right" | "camera.snapRotate.up" | "camera.snapRotate.down" => {
            orbit(app, command, params)
        }
        _ => Err(format!("no way through the window for {command}")),
    }
}

/// How far the view turns per point dragged
fn per_point(app: &TextureCraftApp) -> f32 {
    crate::viewport::ORBIT_RADIANS_PER_POINT * app.ui.prefs.orbit_scale()
}

/// An orbit is an Alt+drag across the view; a snap turn an Alt+Shift+drag
fn orbit(app: &TextureCraftApp, command: &str, params: &Value) -> Steps {
    let view = egui::vec2(app.session.viewport.x, app.session.viewport.y);
    let rpp = per_point(app).max(f32::EPSILON);
    let (reach, mods) = match command {
        "camera.orbit" => {
            only(params, &["dx", "dy"])?;
            let turn = |key: &str| (float(params, key).unwrap_or(0.0) as f32).to_radians() / rpp;
            (egui::vec2(-turn("dx"), turn("dy")), ALT)
        }
        "camera.snapRotate.left" => (egui::vec2(-view.x * 0.3, 0.0), ALT_SHIFT),
        "camera.snapRotate.right" => (egui::vec2(view.x * 0.3, 0.0), ALT_SHIFT),
        "camera.snapRotate.up" => (egui::vec2(0.0, -view.y * 0.3), ALT_SHIFT),
        "camera.snapRotate.down" => (egui::vec2(0.0, view.y * 0.3), ALT_SHIFT),
        _ => return Err("a snap turn of more than one step".to_owned()),
    };
    if reach.x.abs() > view.x * 0.9 || reach.y.abs() > view.y * 0.9 {
        return Err("a turn wider than the view".to_owned());
    }
    let from = view * 0.5 - reach * 0.5;
    Ok(vec![Step::new(At::View(from), Do::Drag(mods, Box::new(At::View(from + reach))))])
}

// ---- swatches and history

fn swatch(command: &str, params: &Value) -> Steps {
    let bar = format!("color_bar {}", tr(Channel::BaseColor.label()));
    let mut steps = vec![click(spot(format!("section_tab_{}", tr("Material")))), click(spot(bar))];
    match command {
        "swatch.add" => {
            let color = params.get("color").ok_or("no colour")?;
            steps.push(click(named("Hex color")));
            steps.extend(retype(&hex(color).ok_or("no colour to type")?));
            steps.push(click(spot("swatch_add")));
        }
        "swatch.remove" => {
            let index = params.get("index").and_then(Value::as_u64).ok_or("no index")?;
            steps.extend(menu(spot(format!("swatch {index}")), &["Remove swatch"]));
        }
        _ => return Err(format!("no way through the window for {command}")),
    }
    steps.push(Step::new(At::Here, Do::Shut));
    Ok(steps)
}

fn edit(app: &TextureCraftApp, command: &str, params: &Value) -> Steps {
    let times = params.get("steps").and_then(Value::as_u64).unwrap_or(1).clamp(1, 20);
    let step = keyed(app, command).ok_or_else(|| format!("{command} has no key"))?;
    Ok((0..times).map(|_| step.clone()).collect())
}
