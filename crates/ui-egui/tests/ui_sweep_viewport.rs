//! Scratch (never merged): the claims about the 3D and 2D views
//! TC_UI_SNAPSHOTS=<dir> cargo test -p texturecraft-ui-egui --release --test ui_sweep_viewport -- --ignored --test-threads=1

use std::path::{Path, PathBuf};

use egui::accesskit::Role;
use egui::{Event, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable, by};
use serde_json::{Value, json};
use texturecraft_engine::{Session, execute};
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::state::ViewLayout;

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

fn sample() -> Session {
    texturecraft_engine::sample_session(256, 64).unwrap()
}

/// Two dabs on one spot of the 2D view, `pause` frames apart
fn two_dabs(dir: &Path, name: &str, pause: usize) {
    let mut h = app(sample());
    h.state_mut().session.tool.tool = texturecraft_engine::Tool::Paint;
    h.state_mut().ui.layout = ViewLayout::Only3D;
    h.run_steps(4);
    let at = h.state().viewport_rect.center();
    h.state_mut().ui.layout = ViewLayout::Only2D;
    h.run_steps(4);
    {
        let ui = &mut h.state_mut().ui;
        (ui.uv_zoom, ui.uv_pan, ui.uv_rotation) = (3.0, [0.2, 0.1], 0.4);
    }
    h.event(Event::PointerMoved(at));
    h.run_steps(60);
    let before = h.state().session.history_labels().len();
    save(&mut h, dir, &format!("viewport-{name}-before"));
    h.run_steps(60);
    for _ in 0..2 {
        for pressed in [true, false] {
            h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
            h.run_steps(2);
        }
        h.run_steps(pause);
    }
    h.run_steps(20);
    let steps = h.state().session.history_labels().split_off(before);
    let ui = &h.state().ui;
    fact(dir, &format!("viewport {name}: new history steps {steps:?}, zoom {} pan {:?} rotation {}", ui.uv_zoom, ui.uv_pan, ui.uv_rotation));
    save(&mut h, dir, &format!("viewport-{name}-after"));
}

#[test]
#[ignore]
fn quick_dabs_reset_the_2d_view() {
    let Some(dir) = out_dir() else { return };
    two_dabs(&dir, "quick-dabs", 2);
    two_dabs(&dir, "slow-dabs", 60);
}

#[test]
#[ignore]
fn transform_bar_per_projection() {
    let Some(dir) = out_dir() else { return };
    let mut h = app(sample());
    cmd(&mut h, &dir, "layer.add.fill", json!({"name": "Projected"}));
    for projection in ["planar", "triplanar", "warp"] {
        cmd(&mut h, &dir, "layer.fill.projection", json!({"projection": projection}));
        h.run_steps(10);
        for label in ["Transform tool", "Manipulator settings", "Reset"] {
            let shown = find(&h, Role::Button, label).is_some();
            fact(&dir, &format!("viewport {projection}: button {label} shown {shown}"));
        }
        save(&mut h, &dir, &format!("viewport-bar-{projection}"));
    }
}

#[test]
#[ignore]
fn mask_label_and_hovered_set() {
    let Some(dir) = out_dir() else { return };
    let mut h = app(sample());
    cmd(&mut h, &dir, "layer.add.fill", json!({"name": "Masked"}));
    save(&mut h, &dir, "viewport-content-selected");
    cmd(&mut h, &dir, "mask.add.black", json!({}));
    fact(&dir, &format!("viewport: target after adding a mask {:?}", h.state().session.target));
    save(&mut h, &dir, "viewport-mask-selected");
    let rect = h.state().viewport_rect;
    h.event(Event::PointerMoved(pos2(rect.center().x, rect.center().y)));
    h.run_steps(10);
    save(&mut h, &dir, "viewport-pointer-on-model");
}

#[test]
#[ignore]
fn layout_menu() {
    let Some(dir) = out_dir() else { return };
    let mut h = app(sample());
    save(&mut h, &dir, "viewport-start");
    for label in ["Screenshot of the viewport", "UV checker"] {
        let hit = click(&mut h, Role::Button, label);
        fact(&dir, &format!("viewport: clicked {label} {hit}"));
        save(&mut h, &dir, &format!("viewport-after-{}", label.replace(' ', "-")));
    }
}
