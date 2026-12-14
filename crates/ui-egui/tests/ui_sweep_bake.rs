//! Scratch (never merged): what cage painting, the cage distances and the Baking Log do before a bake
//! TC_UI_SNAPSHOTS=<dir> cargo test -p texturecraft-ui-egui --release --test ui_sweep_bake -- --ignored

use std::path::{Path, PathBuf};

use egui::{Pos2, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable, by};
use serde_json::json;
use texturecraft_engine::core::BakePaintTarget;
use texturecraft_engine::execute;
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::baking_log::BakingLogTab;
use texturecraft_ui_egui::docking::Panel;
use texturecraft_ui_egui::state::{Mode, ViewLayout};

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

fn app(session: texturecraft_engine::Session, pixels_per_point: f32) -> H<'static> {
    let mut h = Harness::builder()
        .with_size(vec2(1600.0, 1000.0))
        .with_pixels_per_point(pixels_per_point)
        .wgpu()
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    h.state_mut().ui.prefs.language = "en".into();
    h.run_steps(30);
    h
}

/// The built-in sample with a small high poly, in Baking mode with Common Settings in front
fn baking() -> H<'static> {
    let mut session = texturecraft_engine::sample_session(256, 64).unwrap();
    session.add_high_poly_bytes("High.obj", b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n".to_vec()).unwrap();
    let mut h = app(session, 1.0);
    h.state_mut().ui.mode = Mode::Baking;
    h.run_steps(6);
    h.state_mut().ui.dock.focus(Panel::CommonSettings);
    h.run_steps(4);
    h
}

fn cage_is_painted(h: &H<'_>) -> bool {
    h.state().session.doc.bake_paint.contains_key(&(0, BakePaintTarget::Cage))
}

fn drag(h: &mut H<'_>, from: Pos2, to: Pos2) {
    h.drag_at(from);
    h.run_steps(2);
    h.hover_at(to);
    h.run_steps(2);
    h.drop_at(to);
    h.run_steps(4);
}

/// The three tabs of the Baking Log and the top bar before any bake
#[test]
#[ignore]
fn log_before_a_bake() {
    let Some(dir) = out_dir() else { return };
    let mut h = baking();
    for (tab, name) in [(BakingLogTab::BakingProcess, "process"), (BakingLogTab::HighPolyParameters, "high-poly"), (BakingLogTab::MatchingByName, "matching")] {
        h.state_mut().ui.baking_log_tab = tab;
        save(&mut h, &dir, &format!("bake-log-before-{name}"));
    }
}

/// The cage brush: its settings, the tools it greys, and a drag in each view
#[test]
#[ignore]
fn cage_painting() {
    let Some(dir) = out_dir() else { return };
    let mut h = baking();
    h.state_mut().ui.layout = ViewLayout::Only3D;
    h.run_steps(4);
    h.get(by().label_contains("Paint Cage")).scroll_to_me();
    h.run_steps(4);
    h.get(by().label_contains("Paint Cage")).click();
    h.run_steps(4);
    fact(&dir, &format!("cage brush on: {}, layout after starting from 3D only: {:?}", h.state().ui.bake_paint_brush.on, h.state().ui.layout));
    save(&mut h, &dir, "bake-cage-brush-on");

    // Split: the 3D view takes the left half of the views, the 2D view the right half
    drag(&mut h, pos2(1000.0, 700.0), pos2(1050.0, 730.0));
    fact(&dir, &format!("painted after a drag in the 3D view: {}", cage_is_painted(&h)));
    drag(&mut h, pos2(1300.0, 450.0), pos2(1400.0, 480.0));
    fact(&dir, &format!("painted after a drag in the 2D view: {}", cage_is_painted(&h)));
    save(&mut h, &dir, "bake-cage-painted");
}

/// Which cage amounts and distances the commands take
#[test]
#[ignore]
fn cage_limits() {
    let Some(dir) = out_dir() else { return };
    let mut session = texturecraft_engine::sample_session(256, 64).unwrap();
    for value in [-0.5, 0.5, 1.5] {
        let reply = execute(&mut session, "bake.cage.paint", &json!({"points": [[0.5, 0.5]], "value": value}));
        fact(&dir, &format!("cage paint value {value}: {:?}", reply.err().map(|error| error.to_string())));
    }
    for relative in [true, false] {
        session.doc.project.texture_sets[0].bake.cage.relative_to_bounding_box = relative;
        for distance in [0.04, 0.06, 5.0] {
            let reply = execute(&mut session, "bake.settings", &json!({"maxFrontal": distance}));
            fact(&dir, &format!("relative {relative}, max frontal {distance}: {:?}", reply.err().map(|error| error.to_string())));
        }
    }
}
