//! Scratch (never merged): Shader Settings, and what Undo does to them
//! TC_UI_SNAPSHOTS=<dir> cargo test -p texturecraft-ui-egui --release --test ui_sweep_shader -- --ignored

use std::path::{Path, PathBuf};

use egui::accesskit::Role;
use egui::{Event, Modifiers, PointerButton, Pos2, Rect, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable, by};
use serde_json::json;
use texturecraft_engine::execute;
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::docking::Panel;

type H<'a> = Harness<'a, TextureCraftApp>;

fn dump(h: &H<'_>, dir: &Path, name: &str) {
    let mut out = String::new();
    for n in h.query_all(by().predicate(|_| true)) {
        let a = n.accesskit_node();
        let (label, value) = (a.label(), a.value());
        if label.is_none() && value.is_none() {
            continue;
        }
        if a.bounding_box().is_none() {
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
    h.query_all(by().role(role).label(label)).filter(|n| n.accesskit_node().bounding_box().is_some()).map(|n| n.rect()).next()
}

fn click(h: &mut H<'_>, role: Role, label: &str) -> bool {
    let Some(r) = find(h, role, label) else {
        eprintln!("MISS click {role:?} {label}");
        return false;
    };
    click_at(h, r.center(), PointerButton::Primary, Modifiers::NONE);
    true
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

fn app(session: texturecraft_engine::Session) -> H<'static> {
    let mut h = Harness::builder()
        .with_size(vec2(1920.0, 1400.0))
        .wgpu()
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    h.state_mut().ui.prefs.language = "en".into();
    h.run_steps(30);
    h
}

/// Undo of a layer step after a shader and a display setting changed
#[test]
#[ignore]
fn undo() {
    let Some(dir) = out_dir() else { return };
    let mut session = texturecraft_engine::sample_session(256, 64).unwrap();
    let state = |session: &texturecraft_engine::Session| {
        let display = &session.doc.project.display;
        format!("ior {}, environment {}, exposure {}, steps {}", display.ior, display.environment, display.env_exposure, session.history_labels().len())
    };
    fact(&dir, &format!("shader: start, {}", state(&session)));
    execute(&mut session, "layer.add.fill", &json!({"color": [0.8, 0.2, 0.1]})).unwrap();
    execute(&mut session, "display.set", &json!({"ior": 2.0, "environment": "Night", "exposure": 1.5})).unwrap();
    fact(&dir, &format!("shader: fill added, then settings changed, {}", state(&session)));
    execute(&mut session, "edit.undo", &json!({})).unwrap();
    fact(&dir, &format!("shader: after undo, {}", state(&session)));
    execute(&mut session, "edit.redo", &json!({})).unwrap();
    fact(&dir, &format!("shader: after redo, {}", state(&session)));
}

/// The panel and its displacement section
#[test]
#[ignore]
fn panel() {
    let Some(dir) = out_dir() else { return };
    let mut h = app(texturecraft_engine::sample_session(256, 64).unwrap());
    let h = &mut h;
    h.state_mut().ui.dock.focus(Panel::Shader);
    h.run_steps(6);
    save(h, &dir, "shader-01-parameters");
    if click(h, Role::Tab, "Displacement & tessellation") || click(h, Role::Button, "Displacement & tessellation") {
        save(h, &dir, "shader-02-displacement");
    }
    if click(h, Role::Button, "open-pbr") {
        save(h, &dir, "shader-03-choice");
    }
}
