//! Scratch (never merged): what the Layers panel does when its controls are really used
//! TC_UI_SNAPSHOTS=<dir> cargo test -p texturecraft-ui-egui --release --test ui_sweep_layers -- --ignored

use std::path::{Path, PathBuf};

use egui::accesskit::Role;
use egui::{Event, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable, by};
use serde_json::{Value, json};
use texturecraft_engine::core::LayerId;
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

fn builtin(mesh: &str) -> H<'static> {
    let geometry = texturecraft_engine::geom::primitives::builtin(mesh).unwrap();
    app(texturecraft_engine::Session::new_project("Sets", geometry, &format!("builtin:{mesh}"), None, 256).unwrap())
}

fn set_names(h: &H<'_>) -> Vec<String> {
    h.state().session.doc.project.texture_sets.iter().map(|set| set.name.clone()).collect()
}

fn set_visible(h: &H<'_>) -> Vec<bool> {
    h.state().session.doc.project.texture_sets.iter().map(|set| set.visible).collect()
}

fn set_row(h: &H<'_>, name: &str) -> Pos2 {
    let r = find(h, Role::ListItem, name).unwrap_or_else(|| panic!("no row {name}"));
    pos2(r.left() + r.width() * 0.25, r.center().y)
}

fn selected_rows(h: &H<'_>, names: &[String]) -> Vec<String> {
    h.query_all(by().role(Role::ListItem))
        .filter(|node| node.accesskit_node().is_selected() == Some(true))
        .filter_map(|node| node.accesskit_node().label())
        .filter(|label| names.contains(label))
        .collect()
}

/// Two squares side by side, one material each, in the order given
fn squares(order: &[(&str, f32)]) -> String {
    let mut out = String::new();
    for (index, (name, x)) in order.iter().enumerate() {
        let first = index * 4 + 1;
        for (dx, y) in [(0.0, 0.0), (0.9, 0.0), (0.9, 0.9), (0.0, 0.9)] {
            out.push_str(&format!("v {} {y} 0\n", x + dx));
        }
        out.push_str("vt 0 0\nvt 1 0\nvt 1 1\nvt 0 1\n");
        let corner = |offset: usize| format!("{0}/{0}", first + offset);
        out.push_str(&format!("usemtl {name}\nf {} {} {}\nf {} {} {}\n", corner(0), corner(1), corner(2), corner(0), corner(2), corner(3)));
    }
    out
}

/// Which set each material's part shows after the mesh file changes
#[test]
#[ignore]
fn mesh_reload_matches_sets() {
    let Some(dir) = out_dir() else { return };
    let file = std::env::temp_dir().join(format!("ui_sweep_sets_{}.obj", std::process::id()));
    let cases: [(&str, &[(&str, f32)]); 4] = [
        ("same", &[("Red", 0.0), ("Blue", 1.0)]),
        ("swapped", &[("Blue", 1.0), ("Red", 0.0)]),
        ("one-removed", &[("Blue", 1.0)]),
        ("one-added", &[("Red", 0.0), ("Blue", 1.0), ("Green", 2.0)]),
    ];
    for (name, order) in cases {
        std::fs::write(&file, squares(&[("Red", 0.0), ("Blue", 1.0)])).unwrap();
        let path = file.display().to_string();
        let mut s = texturecraft_engine::sample_session(256, 64).unwrap();
        execute(&mut s, "file.new", &json!({"mesh": path, "resolution": 256})).unwrap();
        fact(&dir, &format!("reload {name}: before, materials {:?}", s.mesh.materials));
        for ts in 0..s.doc.project.texture_sets.len() {
            let color = if s.doc.project.texture_sets[ts].name == "Red" { [0.9, 0.05, 0.05] } else { [0.05, 0.1, 0.9] };
            execute(&mut s, "textureSet.select", &json!({"ts": ts})).unwrap();
            let layer = id(&execute(&mut s, "layer.add.fill", &json!({"name": "Color"})).unwrap(), "layer");
            let reply = execute(&mut s, "layer.fill.set", &json!({"layer": layer.0, "channel": "baseColor", "color": color}));
            if let Err(error) = reply {
                fact(&dir, &format!("fill color failed: {error}"));
            }
        }
        std::fs::write(&file, squares(order)).unwrap();
        for command in ["file.reimportMesh", "file.changeMesh"] {
            let reply = execute(&mut s, command, &json!({"path": path}));
            let pairs: Vec<String> = s
                .doc
                .project
                .texture_sets
                .iter()
                .map(|set| format!("set {} on material {:?}", set.name, s.mesh.materials.get(set.material)))
                .collect();
            let error = reply.err().map(|error| error.to_string());
            fact(&dir, &format!("reload {name} {command}: error {error:?}, materials {:?}, {}", s.mesh.materials, pairs.join(", ")));
        }
        let mut h = app(s);
        save(&mut h, &dir, &format!("r-{name}"));
    }
    let _ = std::fs::remove_file(&file);
}

/// The list and what clicks on it do
#[test]
#[ignore]
fn list() {
    let Some(dir) = out_dir() else { return };
    let mut h = builtin("material_ball");
    let h = &mut h;
    let names = set_names(h);
    fact(&dir, &format!("list: sets {names:?}"));
    save(h, &dir, "t01-list");
    let r = set_row(h, &names[1]);
    click_at(h, r, PointerButton::Secondary, Modifiers::NONE);
    save(h, &dir, "t02-row-menu");
    escape(h);
    if click(h, Role::Button, "Texture set list settings") {
        save(h, &dir, "t03-list-menu");
        escape(h);
    }

    // Several rows
    let r = set_row(h, &names[0]);
    click_at(h, r, PointerButton::Primary, Modifiers::NONE);
    for (what, modifiers) in [("ctrl", Modifiers::COMMAND), ("shift", Modifiers::SHIFT)] {
        let r = set_row(h, &names[1]);
        h.event(Event::ModifiersChanged(modifiers));
        click_at(h, r, PointerButton::Primary, modifiers);
        h.event(Event::ModifiersChanged(Modifiers::NONE));
        h.run_steps(3);
        fact(&dir, &format!("list: {what}+click on the second row selects {:?}", selected_rows(h, &names)));
        let r = set_row(h, &names[0]);
        click_at(h, r, PointerButton::Primary, Modifiers::NONE);
    }
    save(h, &dir, "t04-after-ctrl-click");

    // Alt+click on an eye, then a drag over two eyes
    let eyes = |h: &H<'_>| -> Vec<Rect> { h.query_all(by().role(Role::Button).label("Hide texture set")).map(|node| node.rect()).collect() };
    let found = eyes(h);
    fact(&dir, &format!("list: {} eyes", found.len()));
    if found.len() > 1 {
        h.event(Event::ModifiersChanged(Modifiers::ALT));
        click_at(h, found[0].center(), PointerButton::Primary, Modifiers::ALT);
        h.event(Event::ModifiersChanged(Modifiers::NONE));
        h.run_steps(3);
        fact(&dir, &format!("list: alt+click on the first eye, visible {:?}", set_visible(h)));
        execute(&mut h.state_mut().session, "textureSet.visibility", &json!({"mode": "showAll"})).unwrap();
        h.run_steps(3);
        let (from, to) = (found[0].center(), found[1].center());
        h.event(Event::PointerMoved(from));
        h.run_steps(2);
        h.event(Event::PointerButton { pos: from, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
        for step in 1..=8 {
            h.event(Event::PointerMoved(from + (to - from) * (step as f32 / 8.0)));
            h.run_steps(1);
        }
        h.event(Event::PointerButton { pos: to, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
        h.run_steps(4);
        fact(&dir, &format!("list: drag from the first eye to the second, visible {:?}", set_visible(h)));
    }

    // Double-click to rename
    let r = set_row(h, &names[0]);
    for _ in 0..2 {
        h.event(Event::PointerMoved(r));
        h.event(Event::PointerButton { pos: r, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
        h.event(Event::PointerButton { pos: r, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
        h.run_steps(1);
    }
    save(h, &dir, "t05-rename");
}

/// The settings panel, its channel window and its lists
#[test]
#[ignore]
fn settings() {
    let Some(dir) = out_dir() else { return };
    let mut h = builtin("material_ball");
    let h = &mut h;
    execute(&mut h.state_mut().session, "textureSet.channels", &json!({"add": ["ambientOcclusion", "user0"]})).unwrap();
    h.run_steps(4);
    if !click(h, Role::Tab, "Texture Set Settings") {
        fact(&dir, "MISS settings tab");
    }
    save(h, &dir, "t10-settings-top");
    let formats: Vec<String> =
        h.state().session.doc.project.texture_sets[0].formats().iter().map(|(channel, format)| format!("{} {}", channel.id(), format.label())).collect();
    fact(&dir, &format!("settings: formats {formats:?}"));
    for (name, label) in [("t11-gear-user0", "User0 format"), ("t12-gear-base-color", "Base color format")] {
        if click(h, Role::Button, label) {
            save(h, &dir, name);
            escape(h);
        }
    }
    let name = h.query_all(by().role(Role::Label).label("User0")).map(|node| node.rect()).next();
    if let Some(r) = name {
        for _ in 0..2 {
            h.event(Event::PointerMoved(r.center()));
            h.event(Event::PointerButton { pos: r.center(), button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
            h.event(Event::PointerButton { pos: r.center(), button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
            h.run_steps(1);
        }
        save(h, &dir, "t13-double-click-user0");
        escape(h);
    }
    if click(h, Role::Button, "Add or remove channels") {
        save(h, &dir, "t14-channel-window");
        escape(h);
    }
    if let Some(r) = find(h, Role::Button, "Add or remove channels") {
        h.event(Event::PointerMoved(r.center() + vec2(0.0, 40.0)));
        for part in 1..=3 {
            for _ in 0..8 {
                h.event(Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: vec2(0.0, -60.0),
                    phase: egui::TouchPhase::Move,
                    modifiers: Modifiers::NONE,
                    source: egui::MouseWheelSource::Wheel,
                });
                h.run_steps(2);
            }
            save(h, &dir, &format!("t15-settings-scrolled-{part}"));
        }
    }
}

/// UV tile rows and the settings of a picked tile
#[test]
#[ignore]
fn tiles() {
    let Some(dir) = out_dir() else { return };
    let mut h = builtin("udim_plane");
    let h = &mut h;
    let tiles = h.state().session.doc.project.texture_sets[0].uv_tiles.clone();
    fact(&dir, &format!("tiles: {tiles:?}"));
    execute(&mut h.state_mut().session, "textureSet.tile.resolution", &json!({"tile": tiles[1], "resolution": 128})).unwrap();
    h.run_steps(6);
    for tile in &tiles[..2] {
        let label = format!("UV tile {tile}");
        let found = find(h, Role::ListItem, &label);
        if let Some(r) = found {
            let modifiers = if *tile == tiles[0] { Modifiers::NONE } else { Modifiers::COMMAND };
            h.event(Event::ModifiersChanged(modifiers));
            click_at(h, pos2(r.left() + r.width() * 0.25, r.center().y), PointerButton::Primary, modifiers);
            h.event(Event::ModifiersChanged(Modifiers::NONE));
            h.run_steps(3);
        }
    }
    let selected: Vec<String> = h
        .query_all(by().role(Role::ListItem))
        .filter(|node| node.accesskit_node().is_selected() == Some(true))
        .filter_map(|node| node.accesskit_node().label())
        .filter(|label| label.starts_with("UV tile"))
        .collect();
    fact(&dir, &format!("tiles: click one, ctrl+click the next, selected {selected:?}"));
    click(h, Role::Tab, "Texture Set Settings");
    save(h, &dir, "t20-tile-selected");
    let r = find(h, Role::ListItem, &format!("UV tile {}", tiles[1]));
    if let Some(r) = r {
        let at = pos2(r.left() + r.width() * 0.25, r.center().y);
        click_at(h, at, PointerButton::Secondary, Modifiers::NONE);
        save(h, &dir, "t21-tile-right-click");
        escape(h);
        h.event(Event::PointerMoved(at));
        h.run_steps(4);
        save(h, &dir, "t22-tile-hover");
    }
}

/// Brush over a set that is not the current one
#[test]
#[ignore]
fn other_set() {
    let Some(dir) = out_dir() else { return };
    let mut h = builtin("material_ball");
    let h = &mut h;
    let names = set_names(h);
    let r = set_row(h, &names[1]);
    h.event(Event::PointerMoved(r));
    h.run_steps(6);
    save(h, &dir, "t30-row-hover");
    let viewport = h.state().session.viewport;
    fact(&dir, &format!("other set: viewport {viewport:?}"));
    execute(&mut h.state_mut().session, "layer.add.paint", &Value::Null).unwrap();
    for set in 0..names.len() {
        execute(&mut h.state_mut().session, "textureSet.select", &json!({"ts": set})).unwrap();
        h.run_steps(3);
        // The ball sits in the middle of the 3D view, left of the 2D view
        let at = pos2(420.0, 560.0);
        h.event(Event::PointerMoved(at));
        h.run_steps(4);
        save(h, &dir, &format!("t31-brush-set-{set}"));
        click_at(h, at, PointerButton::Primary, Modifiers::NONE);
        save(h, &dir, &format!("t32-click-set-{set}"));
    }
}
