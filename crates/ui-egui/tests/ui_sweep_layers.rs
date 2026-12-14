//! Scratch (never merged): what the Layers panel does when its controls are really used
//! TC_UI_SNAPSHOTS=<dir> cargo test -p texturecraft-ui-egui --release --test ui_sweep_layers -- --ignored

use std::path::{Path, PathBuf};

use egui::accesskit::Role;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable, by};
use serde_json::{Value, json};
use texturecraft_engine::core::{Channel, LayerId};
use texturecraft_engine::execute;
use texturecraft_ui_egui::TextureCraftApp;

type H<'a> = Harness<'a, TextureCraftApp>;

fn dump(h: &H<'_>, dir: &Path, name: &str) {
    let mut out = String::new();
    for n in h.query_all(by().predicate(|_| true)) {
        let a = n.accesskit_node();
        let (label, value) = (a.label(), a.value());
        if label.is_none() && value.is_none() {
            continue;
        }
        let r = n.rect();
        out.push_str(&format!(
            "{:?}\t{}\t{}\t{}\t{:.0},{:.0} {:.0}x{:.0}\n",
            a.role(),
            label.unwrap_or_default().replace('\n', " / "),
            value.unwrap_or_default().replace('\n', " / "),
            match (a.is_disabled(), a.toggled()) {
                (true, _) => "DISABLED",
                (_, Some(egui::accesskit::Toggled::True)) => "on",
                _ => "",
            },
            r.left(),
            r.top(),
            r.width(),
            r.height()
        ));
    }
    std::fs::write(dir.join(format!("{name}.tree.tsv")), out).unwrap();
}

fn save(h: &mut H<'_>, dir: &Path, name: &str) {
    h.run_steps(8);
    let start = std::time::Instant::now();
    while !texturecraft_ui_egui::orb_previews::OrbPreviews::settled(&h.ctx) && start.elapsed() < std::time::Duration::from_secs(20) {
        std::thread::sleep(std::time::Duration::from_millis(10));
        h.run_steps(1);
    }
    h.run_steps(2);
    dump(h, dir, name);
    match h.render() {
        Ok(image) => {
            image.save(dir.join(format!("{name}.png"))).unwrap();
            eprintln!("wrote {name}");
        }
        Err(e) => eprintln!("MISS {name}: {e}"),
    }
}

fn click_at(h: &mut H<'_>, pos: Pos2, button: PointerButton, modifiers: Modifiers) {
    h.event(Event::PointerMoved(pos));
    h.run_steps(2);
    h.event(Event::PointerButton { pos, button, pressed: true, modifiers });
    h.run_steps(1);
    h.event(Event::PointerButton { pos, button, pressed: false, modifiers });
    h.run_steps(5);
}

fn find(h: &H<'_>, role: Role, label: &str) -> Option<Rect> {
    h.query_all(by().role(role).label(label)).map(|n| n.rect()).next()
}

fn click(h: &mut H<'_>, role: Role, label: &str) -> bool {
    let Some(r) = find(h, role, label) else {
        eprintln!("MISS click {role:?} {label}");
        return false;
    };
    click_at(h, r.center(), PointerButton::Primary, Modifiers::NONE);
    true
}

fn escape(h: &mut H<'_>) {
    h.key_press(egui::Key::Escape);
    h.run_steps(4);
}

fn out_dir() -> Option<PathBuf> {
    let dir = std::env::var_os("TC_UI_SNAPSHOTS").map(PathBuf::from)?;
    std::fs::create_dir_all(&dir).unwrap();
    Some(dir)
}

fn fact(dir: &Path, text: &str) {
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("facts.txt")).unwrap();
    writeln!(file, "{text}").unwrap();
    eprintln!("FACT {text}");
}

fn id(v: &Value, key: &str) -> LayerId {
    LayerId(v[key].as_u64().unwrap())
}

/// Rows, bottom to top: Plain paint, Masked fill (two content effects, a generator in its mask), Tagged folder holding Child
fn harness() -> H<'static> {
    let mut s = texturecraft_engine::sample_session(256, 64).unwrap();
    execute(&mut s, "layer.add.paint", &json!({"name": "Plain paint"})).unwrap();
    let fill = id(&execute(&mut s, "layer.add.fill", &json!({"name": "Masked fill"})).unwrap(), "layer");
    execute(&mut s, "effect.add.filter", &json!({"layer": fill.0, "target": "content", "filter": "invert", "name": "Effect A"})).unwrap();
    execute(&mut s, "effect.add.levels", &json!({"layer": fill.0, "target": "content", "name": "Effect B"})).unwrap();
    execute(&mut s, "mask.add.black", &json!({"layer": fill.0})).unwrap();
    execute(&mut s, "effect.add.generator", &json!({"layer": fill.0, "generator": "edgeWear"})).unwrap();
    let folder = id(&execute(&mut s, "layer.add.group", &json!({"name": "Tagged folder"})).unwrap(), "layer");
    execute(&mut s, "layer.colorTag", &json!({"layer": folder.0, "tag": 3})).unwrap();
    execute(&mut s, "layer.add.paint", &json!({"name": "Child"})).unwrap();
    execute(&mut s, "layer.select", &json!({"layer": fill.0, "target": "content"})).unwrap();
    let mut h = Harness::builder()
        .with_size(vec2(1920.0, 1400.0))
        .wgpu()
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, s));
    h.state_mut().ui.prefs.language = "en".into();
    h.run_steps(30);
    h
}

fn row(h: &H<'_>, name: &str) -> Option<Rect> {
    find(h, Role::ListItem, name)
}

fn layers(h: &H<'_>) -> usize {
    h.state().session.doc.project.layers.len()
}

fn layer_named(h: &H<'_>, name: &str) -> Option<LayerId> {
    h.state().session.doc.project.layers.values().find(|layer| layer.name == name).map(|layer| layer.id)
}

/// The panel and its menus as they look
#[test]
#[ignore]
fn pictures() {
    let Some(dir) = out_dir() else { return };
    let mut h = harness();
    let h = &mut h;
    save(h, &dir, "l01-panel");
    for (name, label) in [("l02-row-menu-fill", "Masked fill"), ("l03-row-menu-folder", "Tagged folder")] {
        if let Some(r) = row(h, label) {
            click_at(h, r.center(), PointerButton::Secondary, Modifiers::NONE);
            save(h, &dir, name);
            escape(h);
        }
    }
    for (name, label) in [("l04-content-menu", "Select the layer content (Masked fill)"), ("l05-mask-menu", "Select the mask")] {
        let found = h.query_all(by().role(Role::Button).label_contains(label)).map(|n| n.rect()).next();
        if let Some(r) = found {
            click_at(h, r.center(), PointerButton::Secondary, Modifiers::NONE);
            save(h, &dir, name);
            escape(h);
        } else {
            fact(&dir, &format!("MISS thumbnail {label}"));
        }
    }
    if let Some(r) = row(h, "Plain paint") {
        click_at(h, r.center(), PointerButton::Primary, Modifiers::NONE);
    }
    if let Some(r) = row(h, "Masked fill") {
        click_at(h, r.center(), PointerButton::Primary, Modifiers::COMMAND);
        click_at(h, r.center(), PointerButton::Secondary, Modifiers::NONE);
        save(h, &dir, "l06-row-menu-two-selected");
        escape(h);
    }
    let tab = h.query_all(by().label("Layers")).map(|n| n.rect()).next();
    if let Some(r) = tab {
        click_at(h, r.center(), PointerButton::Secondary, Modifiers::NONE);
        save(h, &dir, "l07-tab-right-click");
        escape(h);
    }
}

/// The trash button while an effect is selected
#[test]
#[ignore]
fn trash_with_an_effect_selected() {
    let Some(dir) = out_dir() else { return };
    let mut h = harness();
    let h = &mut h;
    let found = h.query_all(by().role(Role::Button).label_contains("Select the layer content (Masked fill)")).map(|n| n.rect()).next();
    if let Some(r) = found {
        click_at(h, r.center(), PointerButton::Primary, Modifiers::NONE);
    }
    if let Some(r) = row(h, "Effect A") {
        click_at(h, r.center(), PointerButton::Primary, Modifiers::NONE);
    }
    save(h, &dir, "l10-effect-selected");
    fact(&dir, &format!("trash: target before {:?}, layers {}", h.state().session.target, layers(h)));
    let trash = h.query_all(by().role(Role::Button).label_contains("Remove layer")).map(|n| n.rect()).next();
    match trash {
        Some(r) => click_at(h, r.center(), PointerButton::Primary, Modifiers::NONE),
        None => fact(&dir, "MISS trash button"),
    }
    fact(&dir, &format!("trash: after, layers {}, fill still there {}", layers(h), layer_named(h, "Masked fill").is_some()));
    save(h, &dir, "l11-after-trash");
}

/// Copy and cut with two layers selected
#[test]
#[ignore]
fn clipboard_with_two_layers_selected() {
    let Some(dir) = out_dir() else { return };
    for cut in [false, true] {
        let mut h = harness();
        let h = &mut h;
        for (name, modifiers) in [("Plain paint", Modifiers::NONE), ("Masked fill", Modifiers::COMMAND)] {
            let r = row(h, name).unwrap();
            click_at(h, r.right_center() - vec2(120.0, 0.0), PointerButton::Primary, modifiers);
        }
        let before = layers(h);
        let selected = h.state().session.selected_layers().len();
        h.event(if cut { Event::Cut } else { Event::Copy });
        h.run_steps(4);
        let between = layers(h);
        h.event(Event::Paste(String::new()));
        h.run_steps(4);
        fact(&dir, &format!("clipboard cut={cut}: {selected} selected, layers {before} -> {between} -> {} after paste", layers(h)));
    }
}

/// What new layers start with
#[test]
#[ignore]
fn new_layer_blending() {
    let Some(dir) = out_dir() else { return };
    let mut h = harness();
    let h = &mut h;
    for button in ["Add paint layer", "Add fill layer", "Add folder"] {
        click(h, Role::Button, button);
        let Some(layer) = h.state().session.selected_layer() else { continue };
        let layer = &h.state().session.doc.project.layers[&layer];
        let channels: Vec<String> = layer.channels.iter().map(|(channel, blend)| format!("{}={:?}", channel.id(), blend.mode)).collect();
        fact(&dir, &format!("new from {button}: {}", channels.join(" ")));
        let name = layer.name.clone();
        fact(&dir, &format!("named {name}"));
    }
    h.state_mut().ui.layer_channel = Channel::Height;
    h.state_mut().ui.layer_material_view = false;
    save(h, &dir, "l20-new-layers-height");
}

/// Wheel and arrow keys on a row's blend mode, and dragging down the eyes
#[test]
#[ignore]
fn blend_mode_stepping_and_eye_drag() {
    let Some(dir) = out_dir() else { return };
    let mut h = harness();
    let h = &mut h;
    let mode = |h: &H<'_>| {
        let layer = layer_named(h, "Plain paint").unwrap();
        h.state().session.doc.project.layers[&layer].channels.get(&h.state().ui.layer_channel).map(|blend| blend.mode)
    };
    let r = row(h, "Plain paint").unwrap();
    let at = pos2(r.right() - 30.0, r.center().y - 10.0);
    click_at(h, at, PointerButton::Primary, Modifiers::NONE);
    save(h, &dir, "l30-blend-menu");
    escape(h);
    fact(&dir, &format!("blend before {:?}", mode(h)));
    h.key_press(Key::ArrowDown);
    h.run_steps(4);
    fact(&dir, &format!("blend after arrow down {:?}", mode(h)));
    h.event(Event::PointerMoved(at));
    h.run_steps(2);
    h.event(Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: vec2(0.0, -1.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    });
    h.run_steps(8);
    fact(&dir, &format!("blend after wheel {:?}", mode(h)));
    click_at(h, at, PointerButton::Secondary, Modifiers::NONE);
    save(h, &dir, "l31-blend-right-click");
    escape(h);

    let shown = |h: &H<'_>| h.state().session.doc.project.layers.values().filter(|layer| layer.visible).count();
    let (top, bottom) = (row(h, "Tagged folder").unwrap(), row(h, "Plain paint").unwrap());
    let x = top.left() + 16.0;
    let before = shown(h);
    let from = pos2(x, top.center().y);
    h.event(Event::PointerMoved(from));
    h.run_steps(1);
    h.event(Event::PointerButton { pos: from, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    for step in 1..=12 {
        h.event(Event::PointerMoved(pos2(x, egui::lerp(from.y..=bottom.center().y, step as f32 / 12.0))));
        h.run_steps(1);
    }
    let to = pos2(x, bottom.center().y);
    h.event(Event::PointerButton { pos: to, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(4);
    fact(&dir, &format!("eye drag over 4 rows: visible {before} -> {}", shown(h)));
}

/// Dragging a row to the bottom edge of a list too long for the panel, and an instance painted on
#[test]
#[ignore]
fn auto_scroll_and_instances() {
    let Some(dir) = out_dir() else { return };
    let mut h = harness();
    let h = &mut h;
    for index in 0..30 {
        h.state_mut().run("layer.add.paint", json!({"name": format!("Long {index}")}));
    }
    h.run_steps(10);
    let first = row(h, "Long 29").unwrap();
    save(h, &dir, "l40-long-list");
    let from = first.right_center() - vec2(120.0, 0.0);
    h.event(Event::PointerMoved(from));
    h.run_steps(1);
    h.event(Event::PointerButton { pos: from, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    let lowest = h.query_all(by().role(Role::ListItem).label_contains("Long")).map(|n| n.rect().bottom()).fold(0.0f32, f32::max);
    for step in 1..=10 {
        h.event(Event::PointerMoved(pos2(from.x, egui::lerp(from.y..=(lowest - 6.0).min(1380.0), step as f32 / 10.0))));
        h.run_steps(1);
    }
    let before = row(h, "Long 29").map(|r| r.top());
    h.run_steps(60);
    fact(&dir, &format!("auto scroll: dragged row top {before:?} -> {:?} after 60 frames at the bottom edge", row(h, "Long 29").map(|r| r.top())));
    save(h, &dir, "l41-drag-at-edge");
    h.event(Event::PointerButton { pos: pos2(from.x, lowest - 6.0), button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(4);

    let source = layer_named(h, "Plain paint").unwrap();
    let made = h.state_mut().run("layer.instance", json!({"layer": source.0}));
    h.run_steps(6);
    fact(&dir, &format!("instance made {made:?}"));
    save(h, &dir, "l42-instance");
    let folder = layer_named(h, "Tagged folder").unwrap();
    let refused = execute(&mut h.state_mut().session, "effect.add.filter", &json!({"layer": folder.0, "target": "content", "filter": "blur"}));
    fact(&dir, &format!("filter on a folder's content: {refused:?}"));
}
