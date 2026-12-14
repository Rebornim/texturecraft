//! Scratch (never merged): what the Layers panel does when its controls are really used
//! TC_UI_SNAPSHOTS=<dir> cargo test -p texturecraft-ui-egui --release --test ui_sweep_layers -- --ignored

#![allow(dead_code, unused_imports)]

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

fn pick_row(h: &mut H<'_>, name: &str, modifiers: Modifiers) {
    let at = row(h, name).unwrap().right_center() - vec2(120.0, 0.0);
    h.event(Event::PointerMoved(at));
    h.event(Event::ModifiersChanged(modifiers));
    h.run_steps(1);
    click_at(h, at, PointerButton::Primary, modifiers);
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    h.run_steps(2);
}

/// Copy and cut with two layers really selected, the tab's right-click menu, and a drag held at the list's bottom edge
#[test]
#[ignore]
fn second_tries() {
    let Some(dir) = out_dir() else { return };
    for cut in [false, true] {
        let mut h = harness();
        let h = &mut h;
        pick_row(h, "Plain paint", Modifiers::NONE);
        h.run_steps(4);
        pick_row(h, "Child", Modifiers::COMMAND);
        h.run_steps(4);
        let before = layers(h);
        let selected = h.state().session.selected_layers().len();
        h.event(Event::PointerMoved(row(h, "Child").unwrap().center()));
        h.run_steps(1);
        h.event(if cut { Event::Cut } else { Event::Copy });
        h.run_steps(4);
        let between = layers(h);
        h.event(Event::Paste(String::new()));
        h.run_steps(4);
        fact(&dir, &format!("clipboard cut={cut}: {selected} selected, layers {before} -> {between} -> {} after paste", layers(h)));
        save(h, &dir, &format!("m01-clipboard-{cut}"));
    }

    let mut h = harness();
    let h = &mut h;
    match find(h, Role::Tab, "Layers") {
        Some(r) => {
            click_at(h, r.left_center() + vec2(20.0, 0.0), PointerButton::Secondary, Modifiers::NONE);
            save(h, &dir, "m02-tab-right-click");
            escape(h);
        }
        None => fact(&dir, "MISS Layers tab"),
    }

    for index in 0..30 {
        h.state_mut().run("layer.add.paint", json!({"name": format!("Long {index}")}));
    }
    h.run_steps(10);
    let panel = find(h, Role::TabPanel, "Layers").expect("the Layers panel");
    let from = row(h, "Long 29").unwrap().right_center() - vec2(120.0, 0.0);
    let edge = pos2(from.x, panel.bottom() - 6.0);
    h.event(Event::PointerMoved(from));
    h.run_steps(1);
    h.event(Event::PointerButton { pos: from, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    for step in 1..=10 {
        h.event(Event::PointerMoved(from.lerp(edge, step as f32 / 10.0)));
        h.run_steps(1);
    }
    let before = row(h, "Long 29").map(|r| r.top());
    h.run_steps(60);
    fact(&dir, &format!("auto scroll: panel {panel:?}, held at {edge:?}, row top {before:?} -> {:?}", row(h, "Long 29").map(|r| r.top())));
    save(h, &dir, "m03-drag-at-edge");
}
