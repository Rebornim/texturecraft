//! Scratch (never merged): the claims about Display Settings
//! TC_UI_SNAPSHOTS=<dir> cargo test -p texturecraft-ui-egui --release --test ui_sweep_display -- --ignored --test-threads=1

use std::path::{Path, PathBuf};

use egui::accesskit::Role;
use egui::{Event, Modifiers, PointerButton, Pos2, Rect, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable, by};
use serde_json::{Value, json};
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

fn app(session: Session) -> H<'static> {
    let mut h = Harness::builder()
        .with_size(vec2(1920.0, 1400.0))
        .with_step_dt(1.0 / 60.0)
        .wgpu()
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    h.state_mut().ui.prefs.language = "en".into();
    h.run_steps(30);
    h
}

fn cmd(h: &mut H<'_>, dir: &Path, id: &str, params: Value) -> Value {
    let result = execute(&mut h.state_mut().session, id, &params);
    h.run_steps(5);
    match result {
        Ok(value) => value,
        Err(error) => {
            fact(dir, &format!("MISS {id}: {error}"));
            Value::Null
        }
    }
}

fn display() -> H<'static> {
    let mut h = app(texturecraft_engine::sample_session(256, 64).unwrap());
    h.state_mut().ui.dock.focus(texturecraft_ui_egui::docking::Panel::Display);
    h.run_steps(10);
    h
}

/// The panel's section `title`: the widest match is the heading or jump button in the panel
fn section(h: &mut H<'_>, dir: &Path, title: &str) {
    let rect = h.query_all(by().label(title)).filter(|n| n.accesskit_node().bounding_box().is_some()).map(|n| n.rect()).max_by(|a, b| a.width().total_cmp(&b.width()));
    let Some(rect) = rect else {
        fact(dir, &format!("MISS section {title}"));
        return;
    };
    click_at(h, rect.center(), PointerButton::Primary, Modifiers::NONE);
    h.run_steps(30);
}

fn pose(h: &H<'_>) -> String {
    let session = &h.state().session;
    let current = texturecraft_engine::camera_cmds::current(session);
    let camera = session.camera;
    format!("chosen {current:?} yaw {:.1} fov {:.1}, slider value {:.1}", camera.yaw.to_degrees(), camera.fov, session.doc.project.display.fov)
}

#[test]
#[ignore]
fn sections() {
    let Some(dir) = out_dir() else { return };
    let mut h = display();
    for (index, title) in ["Environment settings", "Camera settings", "Post effects", "Render settings", "Visualization settings"].into_iter().enumerate() {
        section(&mut h, &dir, title);
        save(&mut h, &dir, &format!("display-section-{index}"));
    }
}

#[test]
#[ignore]
fn restore_after_turning_a_saved_camera() {
    let Some(dir) = out_dir() else { return };
    let mut h = display();
    section(&mut h, &dir, "Camera settings");
    cmd(&mut h, &dir, "camera.set", json!({"yaw": 70, "pitch": 30}));
    cmd(&mut h, &dir, "camera.add", json!({"name": "Side"}));
    cmd(&mut h, &dir, "camera.select", json!({"name": "Side"}));
    fact(&dir, &format!("display restore, camera chosen: {}", pose(&h)));
    save(&mut h, &dir, "display-restore-1-chosen");
    cmd(&mut h, &dir, "camera.orbit", json!({"dx": 20, "dy": 0}));
    fact(&dir, &format!("display restore, turned: {}", pose(&h)));
    save(&mut h, &dir, "display-restore-2-turned");
    let hit = click(&mut h, Role::Button, "Restore");
    h.run_steps(60);
    fact(&dir, &format!("display restore, after Restore (clicked {hit}): {}", pose(&h)));
    save(&mut h, &dir, "display-restore-3-after");
}

#[test]
#[ignore]
fn field_of_view_of_a_saved_camera() {
    let Some(dir) = out_dir() else { return };
    let mut h = display();
    section(&mut h, &dir, "Camera settings");
    cmd(&mut h, &dir, "camera.set", json!({"fov": 20}));
    cmd(&mut h, &dir, "camera.add", json!({"name": "Long lens"}));
    cmd(&mut h, &dir, "camera.select", json!({}));
    fact(&dir, &format!("display fov, default camera: {}", pose(&h)));
    cmd(&mut h, &dir, "camera.select", json!({"name": "Long lens"}));
    fact(&dir, &format!("display fov, saved camera: {}", pose(&h)));
    save(&mut h, &dir, "display-fov-saved-camera");
}
