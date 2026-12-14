//! Scratch (never merged): the Export textures window, its UV tiles, its setup across projects and the mesh options
//! TC_UI_SNAPSHOTS=<dir> cargo test -p texturecraft-ui-egui --release --test ui_sweep_export -- --ignored

use std::path::{Path, PathBuf};

use egui::accesskit::Role;
use egui::{Event, Modifiers, PointerButton, Pos2, Rect, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable, by};
use serde_json::json;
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

/// A one-mesh project named `name`
fn project(name: &str, mesh: &str) -> texturecraft_engine::Session {
    let geometry = texturecraft_engine::geom::primitives::builtin(mesh).unwrap();
    texturecraft_engine::Session::new_project(name, geometry, &format!("builtin:{mesh}"), None, 256).unwrap()
}

/// The page of a texture set with UV tiles, and the list of exports as PSD
#[test]
#[ignore]
fn tiles() {
    let Some(dir) = out_dir() else { return };
    let mut h = app(project("Tiles", "udim_plane"));
    let h = &mut h;
    let tiles = h.state().session.doc.project.texture_sets[0].uv_tiles.clone();
    fact(&dir, &format!("export: the set has the UV tiles {tiles:?}"));
    h.state_mut().ui.windows.export = true;
    h.run_steps(6);
    save(h, &dir, "export-01-settings");
    h.state_mut().ui.export.page = Some(0);
    h.run_steps(6);
    save(h, &dir, "export-02-set-page-with-tiles");
    h.state_mut().ui.export.format = "psd".into();
    h.run_steps(6);
    save(h, &dir, "export-03-set-page-psd");
    h.state_mut().ui.export.tab = 2;
    h.run_steps(6);
    save(h, &dir, "export-04-list-psd");
}

/// The ticks and the size after another project's window was open
#[test]
#[ignore]
fn setup_across_projects() {
    let Some(dir) = out_dir() else { return };
    let mut h = app(project("First", "material_ball"));
    let h = &mut h;
    h.state_mut().ui.windows.export = true;
    h.run_steps(6);
    h.state_mut().ui.export.skip = vec![0];
    h.state_mut().ui.export.size = 1024;
    h.run_steps(6);
    click(h, Role::Button, "Save settings");
    fact(&dir, &format!("export: first project saved, unticked {:?}, size {}", h.state().ui.export.skip, h.state().ui.export.size));
    let first = std::mem::replace(&mut h.state_mut().session, project("Second", "cube"));
    h.state_mut().ui.windows.export = true;
    h.run_steps(6);
    fact(&dir, &format!("export: second project open, unticked {:?}, size {}", h.state().ui.export.skip, h.state().ui.export.size));
    click(h, Role::Button, "Save settings");
    h.state_mut().session = first;
    h.state_mut().ui.windows.export = true;
    h.run_steps(6);
    fact(&dir, &format!("export: first project again, unticked {:?}, size {}", h.state().ui.export.skip, h.state().ui.export.size));
    save(h, &dir, "export-10-first-project-again");
}

/// A chosen size on a smaller texture set
#[test]
#[ignore]
fn size() {
    let Some(dir) = out_dir() else { return };
    let mut session = project("Size", "cube");
    for size in [128, 2048] {
        let plan = execute(&mut session, "export.plan", &json!({"size": size})).unwrap();
        fact(&dir, &format!("export: a 256 set exported at {size} writes {} by {}", plan[0]["size"], plan[0]["height"]));
    }
}

/// Mesh Export Options
#[test]
#[ignore]
fn mesh_options() {
    let Some(dir) = out_dir() else { return };
    let mut h = app(project("Mesh", "cube"));
    let h = &mut h;
    let id = h.state().session.project_id;
    h.state_mut().ui.windows.mesh_export_options = Some(id);
    h.run_steps(6);
    save(h, &dir, "export-20-mesh-options");
}
