//! Scratch (never merged): post effects and the picture size in Rendering mode
//! TC_UI_SNAPSHOTS=<dir> cargo test -p texturecraft-ui-egui --release --test ui_sweep_rendering -- --ignored

use std::path::{Path, PathBuf};

use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable, by};
use texturecraft_ui_egui::TextureCraftApp;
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

/// Capture the 3D view in Painting mode, then the finished render of the same view
fn both_modes(h: &mut H<'_>, dir: &Path, name: &str) {
    h.state_mut().ui.mode = Mode::Painting;
    h.state_mut().ui.layout = ViewLayout::Only3D;
    for _ in 0..20 {
        h.run_steps(1);
        h.render().unwrap();
    }
    save(h, dir, &format!("rendering-{name}-view"));

    h.state_mut().ui.render.max_samples = 32;
    h.state_mut().ui.mode = Mode::Rendering;
    for _ in 0..80 {
        // Each frame is submitted, so the tracer adds its samples
        h.run_steps(1);
        h.render().unwrap();
    }
    save(h, dir, &format!("rendering-{name}-render"));
}

/// Off, then all strong: the 3D view changes, does the render?
#[test]
#[ignore]
fn post_effects() {
    let Some(dir) = out_dir() else { return };
    for (name, on) in [("effects-off", false), ("effects-on", true)] {
        let mut session = texturecraft_engine::sample_session(512, 128).unwrap();
        let display = &mut session.doc.project.display;
        display.post_effects = on;
        (display.vignette, display.bloom, display.grain, display.sharpen) = (1.0, 1.0, 1.0, 1.0);
        both_modes(&mut app(session, 1.0), &dir, name);
    }
}

/// The same window at 200%: edges in the render against edges in the 3D view
#[test]
#[ignore]
fn scaled_display() {
    let Some(dir) = out_dir() else { return };
    for (name, pixels_per_point) in [("scale-100", 1.0), ("scale-200", 2.0)] {
        let session = texturecraft_engine::sample_session(512, 128).unwrap();
        both_modes(&mut app(session, pixels_per_point), &dir, name);
    }
}
