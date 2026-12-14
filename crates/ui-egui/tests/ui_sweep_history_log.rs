//! Scratch (never merged): the names History gives to changed settings
//! TC_UI_SNAPSHOTS=<dir> cargo test -p texturecraft-ui-egui --release --test ui_sweep_history_log -- --ignored

use std::path::{Path, PathBuf};

use egui::accesskit::Role;
use egui::vec2;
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

/// Different settings changed one after another
#[test]
#[ignore]
fn names() {
    let Some(dir) = out_dir() else { return };
    let mut h = app(texturecraft_engine::sample_session(256, 64).unwrap());
    let h = &mut h;
    let session = &mut h.state_mut().session;
    execute(session, "layer.add.fill", &json!({"color": [0.8, 0.2, 0.1]})).unwrap();
    for change in [json!({"rotation": 30.0}), json!({"scale": 2.0}), json!({"projection": "triplanar"})] {
        execute(session, "layer.fill.projection", &change).unwrap();
    }
    for change in [json!({"channel": "all", "opacity": 0.5}), json!({"channel": "all", "mode": "multiply"})] {
        execute(session, "layer.blend", &change).unwrap();
    }
    fact(&dir, &format!("history-log: {:?}", session.history_labels()));
    h.state_mut().ui.dock.focus(Panel::History);
    h.run_steps(6);
    save(h, &dir, "history-log-01-names");
    h.state_mut().ui.dock.focus(Panel::Log);
    h.run_steps(6);
    save(h, &dir, "history-log-02-log");
}
