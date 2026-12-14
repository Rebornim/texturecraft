//! Scratch (never merged): the Properties panel for each kind of layer and effect
//! TC_UI_SNAPSHOTS=<dir> cargo test -p texturecraft-ui-egui --release --test ui_sweep_properties -- --ignored
#![allow(dead_code)]

use std::path::{Path, PathBuf};

use egui::accesskit::Role;
use egui::{Event, Modifiers, PointerButton, Pos2, Rect, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable, by};
use serde_json::{Value, json};
use texturecraft_engine::core::LayerId;
use texturecraft_engine::{Session, execute};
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

/// Runs a command, writing down a refusal instead of stopping the sweep
fn run(s: &mut Session, dir: &Path, command: &str, params: Value) -> Value {
    match execute(s, command, &params) {
        Ok(value) => value,
        Err(error) => {
            fact(dir, &format!("REFUSED {command} {params}: {error}"));
            Value::Null
        }
    }
}

fn harness(setup: impl FnOnce(&mut Session)) -> H<'static> {
    let mut s = texturecraft_engine::sample_session(256, 64).unwrap();
    setup(&mut s);
    let mut h = Harness::builder()
        .with_size(vec2(1920.0, 2400.0))
        .wgpu()
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, s));
    h.state_mut().ui.prefs.language = "en".into();
    h.run_steps(30);
    h
}

/// One picture per fill projection, then a fill with symmetry on and one with a uniform normal
#[test]
#[ignore]
fn fills() {
    let Some(dir) = out_dir() else { return };
    for projection in ["uvTile", "uv", "triplanar", "planar", "spherical", "cylindrical", "warp"] {
        let mut h = harness(|s| {
            run(s, &dir, "layer.add.fill", json!({"name": "New fill"}));
            run(s, &dir, "layer.fill.set", json!({"channel": "roughness", "procedural": "clouds"}));
            run(s, &dir, "layer.fill.projection", json!({"projection": projection}));
        });
        save(&mut h, &dir, &format!("p01-fill-{projection}"));
    }
    for kind in ["mirror", "radial"] {
        let mut h = harness(|s| {
            run(s, &dir, "layer.add.fill", json!({"name": "New fill"}));
            run(s, &dir, "layer.fill.projection", json!({"projection": "planar", "symmetry": true, "symmetryType": kind}));
        });
        save(&mut h, &dir, &format!("p02-fill-symmetry-{kind}"));
    }
    let mut h = harness(|s| {
        run(s, &dir, "layer.add.fill", json!({"name": "New fill"}));
    });
    save(&mut h, &dir, "p03-fill-new-material-mode");
    click(&mut h, Role::Tab, "Channels");
    save(&mut h, &dir, "p04-fill-new-channels-mode");
    for (index, slot) in ["Normal", "Roughness", "Base color"].into_iter().enumerate() {
        if click(&mut h, Role::ComboBox, slot) {
            save(&mut h, &dir, &format!("p05-slot-picker-{index}"));
            escape(&mut h);
        }
        if let Some(r) = find(&h, Role::ComboBox, slot) {
            click_at(&mut h, r.center(), PointerButton::Secondary, Modifiers::NONE);
            save(&mut h, &dir, &format!("p06-slot-right-click-{index}"));
            escape(&mut h);
        }
    }
}

/// Paint layer, folder, instance and each effect, on content and in a mask
#[test]
#[ignore]
fn layers_and_effects() {
    let Some(dir) = out_dir() else { return };
    let plain: [(&str, &str); 2] = [("p10-paint-layer", "layer.add.paint"), ("p11-folder", "layer.add.group")];
    for (name, command) in plain {
        let mut h = harness(|s| {
            run(s, &dir, command, json!({}));
        });
        save(&mut h, &dir, name);
    }
    let mut h = harness(|s| {
        let source = run(s, &dir, "layer.add.fill", json!({"name": "Source"}));
        run(s, &dir, "layer.instance", json!({"layer": source["layer"]}));
    });
    save(&mut h, &dir, "p12-instance");
    let mut h = harness(|s| {
        let source = run(s, &dir, "layer.add.fill", json!({"name": "Source"}));
        run(s, &dir, "layer.instance", json!({"layer": source["layer"]}));
        run(s, &dir, "layer.select", json!({"layer": source["layer"]}));
    });
    save(&mut h, &dir, "p13-instance-source");

    let effects = [
        ("levels", "effect.add.levels", json!({})),
        ("filter-empty", "effect.add.filter", json!({"filter": "none"})),
        ("filter-blur", "effect.add.filter", json!({"filter": "blur"})),
        ("fill", "effect.add.fill", json!({})),
        ("paint", "effect.add.paint", json!({})),
        ("anchor", "effect.add.anchor", json!({})),
        ("generator", "effect.add.generator", json!({})),
        ("compare", "effect.add.compare", json!({})),
        ("color-selection", "effect.add.colorSelection", json!({})),
    ];
    for (name, command, params) in effects {
        for target in ["content", "mask"] {
            if target == "content" && matches!(name, "generator" | "compare" | "color-selection") {
                continue;
            }
            let mut params = params.clone();
            params["target"] = json!(target);
            let mut h = harness(|s| {
                let layer = run(s, &dir, "layer.add.fill", json!({"name": "Holder"}));
                params["layer"] = layer["layer"].clone();
                run(s, &dir, command, params.clone());
            });
            save(&mut h, &dir, &format!("p20-{name}-{target}"));
            if name == "filter-empty" && click(&mut h, Role::Button, "Add filter") {
                save(&mut h, &dir, &format!("p21-filter-picker-{target}"));
            }
        }
    }
}

/// A slot whose anchor point was deleted, and the metal finishes as they arrive
#[test]
#[ignore]
fn anchors_and_finishes() {
    let Some(dir) = out_dir() else { return };
    let mut h = harness(|s| {
        let below = run(s, &dir, "layer.add.fill", json!({"name": "Anchored"}));
        let anchor = run(s, &dir, "effect.add.anchor", json!({"layer": below["layer"], "target": "content"}));
        let reader = run(s, &dir, "layer.add.fill", json!({"name": "Reader"}));
        run(s, &dir, "layer.fill.set", json!({"layer": reader["layer"], "channel": "roughness", "anchor": anchor["effect"]}));
        run(s, &dir, "layer.select", json!({"layer": reader["layer"]}));
    });
    save(&mut h, &dir, "p30-anchor-slot");
    let anchor =
        h.state().session.doc.project.layers.values().find(|layer| layer.name == "Anchored").and_then(|layer| layer.content_effects.first()).map(|e| e.id.0);
    let reader = h.state().session.doc.project.layers.values().find(|layer| layer.name == "Reader").map(|layer| layer.id.0);
    h.state_mut().run("effect.remove", json!({"effect": anchor}));
    h.state_mut().run("layer.select", json!({"layer": reader}));
    save(&mut h, &dir, "p31-anchor-slot-broken");

    for finish in ["matFinishGrind", "matFinishHammered", "matFinishRaw", "matFinishSanded"] {
        let mut h = harness(|s| {
            let layer = run(s, &dir, "layer.add.fill", json!({"name": "Holder"}));
            run(s, &dir, "effect.add.filter", json!({"layer": layer["layer"], "target": "content", "filter": finish}));
        });
        save(&mut h, &dir, &format!("p40-{finish}"));
    }
}

/// The panel squeezed, and its group titles clicked
#[test]
#[ignore]
fn groups_and_color_window() {
    let Some(dir) = out_dir() else { return };
    let mut h = harness(|s| {
        run(s, &dir, "layer.add.fill", json!({"name": "New fill"}));
    });
    for (index, title) in ["Fill", "UV transformations", "Material", "Symmetry"].into_iter().enumerate() {
        let before = h.query_all(by().predicate(|_| true)).count();
        if click(&mut h, Role::Button, title) || click(&mut h, Role::DisclosureTriangle, title) {
            let after = h.query_all(by().predicate(|_| true)).count();
            fact(&dir, &format!("click on title {title}: {before} -> {after} nodes"));
            save(&mut h, &dir, &format!("p50-title-{index}"));
        }
    }
    let mut h = harness(|s| {
        run(s, &dir, "layer.add.fill", json!({"name": "New fill"}));
    });
    let swatch = h.query_all(by().role(Role::Button).label_contains("color")).map(|n| n.rect()).find(|r| r.width() > 40.0);
    match swatch {
        Some(r) => {
            click_at(&mut h, r.center(), PointerButton::Primary, Modifiers::NONE);
            save(&mut h, &dir, "p60-color-window");
        }
        None => fact(&dir, "MISS colour swatch"),
    }
}
