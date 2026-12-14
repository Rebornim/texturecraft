//! Scratch (never merged): click-through states of the painting tools
//! TC_UI_SNAPSHOTS=<dir> cargo test -p texturecraft-ui-egui --release --test ui_sweep_tools -- --ignored

use std::path::{Path, PathBuf};

use egui::accesskit::Role;
use egui::{Event, Modifiers, PointerButton, Pos2, Rect, pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable, by};
use serde_json::json;
use texturecraft_engine::execute;
use texturecraft_ui_egui::TextureCraftApp;

type H<'a> = Harness<'a, TextureCraftApp>;

const TOOLS: [&str; 9] = ["paint", "eraser", "path", "projection", "polygonFill", "smudge", "clone", "colorPicker", "geometryMask"];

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

fn harness(size: egui::Vec2, tool: &str, mask: bool) -> H<'static> {
    let mut s = texturecraft_engine::sample_session(256, 64).unwrap();
    let paint = execute(&mut s, "layer.add.paint", &json!({})).unwrap()["layer"].clone();
    if mask {
        execute(&mut s, "mask.add.black", &json!({"layer": paint})).unwrap();
    }
    execute(&mut s, "tool.select", &json!({"tool": tool})).unwrap();
    let mut h = Harness::builder()
        .with_size(size)
        .wgpu()
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, s));
    h.state_mut().ui.prefs.language = "en".into();
    h.run_steps(30);
    h
}

fn out_dir() -> Option<PathBuf> {
    let dir = std::env::var_os("TC_UI_SNAPSHOTS").map(PathBuf::from)?;
    std::fs::create_dir_all(&dir).unwrap();
    Some(dir)
}

/// Every tool at a normal window size, then tall with its sections unfolded, on content and on a mask
#[test]
#[ignore]
fn every_tool() {
    let Some(dir) = out_dir() else { return };
    for (i, tool) in TOOLS.iter().enumerate() {
        let mut h = harness(egui::vec2(1920.0, 1032.0), tool, false);
        save(&mut h, &dir, &format!("{i}-{tool}-default"));

        for mask in [false, true] {
            let mut h = harness(egui::vec2(1920.0, 2600.0), tool, mask);
            for band in ["Stamp Overlap", "Text", "Blending"] {
                for role in [Role::Button, Role::DisclosureTriangle] {
                    if find(&h, role, band).is_some() {
                        click(&mut h, role, band);
                        break;
                    }
                }
            }
            save(&mut h, &dir, &format!("{i}-{tool}-tall{}", if mask { "-mask" } else { "" }));
        }
    }
}

/// Menus and popups of the Paint tool, the top bar and the shelf
#[test]
#[ignore]
fn paint_popups() {
    let Some(dir) = out_dir() else { return };
    let mut h = harness(egui::vec2(1920.0, 1400.0), "paint", false);
    let h = &mut h;

    // Shelf: right click and second click on the selected tool
    let shelf = h.query_all(by().role(Role::Button).label_contains("Paint")).map(|n| n.rect()).find(|r| r.right() < 60.0);
    if let Some(r) = shelf {
        h.event(Event::PointerMoved(r.center()));
        h.run_steps(60);
        save(h, &dir, "p01-shelf-hover");
        click_at(h, r.center(), PointerButton::Secondary, Modifiers::NONE);
        save(h, &dir, "p02-shelf-right-click");
        escape(h);
        click_at(h, r.center(), PointerButton::Primary, Modifiers::NONE);
        save(h, &dir, "p03-shelf-second-click");
        escape(h);
    } else {
        eprintln!("MISS shelf paint");
    }

    // Top bar
    click(h, Role::Button, "Lazy mouse");
    save(h, &dir, "p04-lazy-on");
    click(h, Role::Button, "Symmetry");
    click(h, Role::Button, "Symmetry settings");
    save(h, &dir, "p05-symmetry-settings");
    if click(h, Role::CheckBox, "Radial symmetry") {
        save(h, &dir, "p06-symmetry-radial");
    }
    click(h, Role::Button, "Symmetry settings");
    escape(h);
    let size = h.query_all(by().label("Size")).map(|n| n.rect()).find(|r| r.top() < 90.0);
    if let Some(r) = size {
        click_at(h, r.center(), PointerButton::Secondary, Modifiers::NONE);
        save(h, &dir, "p07-topbar-size-right-click");
        escape(h);
    }

    // Views: right click opens Properties at the cursor
    for (x, name) in [(700.0, "3d"), (1250.0, "2d")] {
        click_at(h, pos2(x, 600.0), PointerButton::Secondary, Modifiers::NONE);
        save(h, &dir, &format!("p08-right-click-{name}"));
        escape(h);
        click_at(h, pos2(x, 1370.0), PointerButton::Primary, Modifiers::NONE);
    }

    for (label, name) in [("Brush presets", "p09-brush-presets"), ("Alpha", "p10-alpha-slot"), ("Stencil", "p11-stencil-slot")] {
        if name.ends_with("slot") {
            click(h, Role::Tab, label);
            h.run_steps(60);
            save(h, &dir, &format!("{name}-section"));
            let slot = h.query_all(by().role(Role::Button).label_contains(label)).map(|n| n.rect()).filter(|r| r.left() > 1400.0).last();
            if let Some(r) = slot {
                click_at(h, r.center(), PointerButton::Primary, Modifiers::NONE);
            }
        } else {
            click(h, Role::Button, label);
        }
        save(h, &dir, name);
        escape(h);
    }

    click(h, Role::Tab, "Material");
    h.run_steps(60);
    save(h, &dir, "p12-material-section");
    let card = h.query_all(by().role(Role::Button).label_contains("Base color")).map(|n| n.rect()).filter(|r| r.left() > 1400.0).last();
    if let Some(r) = card {
        click_at(h, r.center(), PointerButton::Primary, Modifiers::NONE);
        save(h, &dir, "p13-material-base-color-click");
        escape(h);
        click_at(h, r.center(), PointerButton::Secondary, Modifiers::NONE);
        save(h, &dir, "p14-material-base-color-right-click");
        escape(h);
    }
}

/// Path: points placed in the 3D view, one selected, then painted and reopened from Layers
#[test]
#[ignore]
fn path_states() {
    let Some(dir) = out_dir() else { return };
    let mut h = harness(egui::vec2(1920.0, 1400.0), "path", false);
    let h = &mut h;
    for p in [pos2(560.0, 640.0), pos2(680.0, 560.0), pos2(790.0, 690.0)] {
        click_at(h, p, PointerButton::Primary, Modifiers::NONE);
    }
    save(h, &dir, "q01-three-points");
    click_at(h, pos2(680.0, 560.0), PointerButton::Primary, Modifiers::NONE);
    save(h, &dir, "q02-point-selected");
    click_at(h, pos2(680.0, 560.0), PointerButton::Secondary, Modifiers::NONE);
    save(h, &dir, "q03-point-right-click");
    escape(h);
    click(h, Role::Button, "Closed path");
    save(h, &dir, "q04-closed");
    click(h, Role::Button, "Apply");
    h.run_steps(20);
    save(h, &dir, "q05-applied");
}

/// Projection with a stencil, clone with a source, polygon fill hovering
#[test]
#[ignore]
fn other_tools() {
    let Some(dir) = out_dir() else { return };
    let mut h = harness(egui::vec2(1920.0, 1400.0), "projection", false);
    let image = h.state().session.images.keys().next().cloned();
    eprintln!("images {image:?}");
    if let Some(image) = image {
        h.state_mut().run("tool.stencil", json!({"image": image}));
    }
    save(&mut h, &dir, "r01-projection-stencil");

    let mut h = harness(egui::vec2(1920.0, 1400.0), "clone", false);
    h.state_mut().run("tool.cloneSource", json!({"uv": [0.3, 0.3]}));
    save(&mut h, &dir, "r02-clone-source");

    let mut h = harness(egui::vec2(1920.0, 1400.0), "polygonFill", false);
    h.event(Event::PointerMoved(pos2(680.0, 600.0)));
    save(&mut h, &dir, "r03-polygon-fill-hover");
}

/// Every command with its default key, and the listed actions that have no function yet
#[test]
#[ignore]
fn shortcuts() {
    use texturecraft_ui_egui::keymap::{NOT_AVAILABLE_ACTIONS, REFERENCE_ACTIONS, bindings};
    let Some(dir) = out_dir() else { return };
    let mut out = String::new();
    for b in bindings() {
        out.push_str(&format!("works\t{}\t{}\t{}\t{}\n", b.id, b.group, b.label, b.default.unwrap_or("")));
    }
    for b in NOT_AVAILABLE_ACTIONS.iter().map(|(_, row)| row).chain(&REFERENCE_ACTIONS) {
        out.push_str(&format!("no function\t{}\t{}\t{}\t{}\n", b.id, b.group, b.label, b.default.unwrap_or("")));
    }
    std::fs::write(dir.join("shortcuts.tsv"), out).unwrap();
}
