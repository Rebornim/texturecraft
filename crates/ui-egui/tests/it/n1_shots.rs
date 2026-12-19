//! Throwaway: a reset icon's tooltip and the controls whose tooltip stayed, the same screens in every build (never merged)

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};
use texturecraft_ui_egui::TextureCraftApp;

const RESETS: [&str; 4] = ["Restore defaults", "Stencil: Reset to defaults", "Fill: Reset to defaults", "Reset Fill"];

fn app(commands: &[(&str, Value)], stencil: bool) -> Harness<'static, TextureCraftApp> {
    let mut session = texturecraft_engine::sample_session(256, 64).unwrap();
    if stencil {
        let mut png = Vec::new();
        let white = image::RgbaImage::from_pixel(4, 4, image::Rgba([255, 255, 255, 255]));
        white.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        let name = session.import_resource_bytes("logo.png", png).unwrap();
        texturecraft_engine::execute(&mut session, "tool.stencil", &json!({"image": name, "center": [0.5, -0.25], "scale": 2.0})).unwrap();
    }
    for (command, params) in commands {
        texturecraft_engine::execute(&mut session, command, params).unwrap();
    }
    let mut h = Harness::builder()
        .with_size(egui::vec2(1760.0, 1400.0))
        .with_pixels_per_point(2.0)
        .wgpu()
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    h.state_mut().ui.prefs.language = "en".into();
    h.run_steps(8);
    h
}

fn settle(h: &mut Harness<'_, TextureCraftApp>) {
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(40));
        h.run_steps(1);
    }
}

fn save(h: &mut Harness<'_, TextureCraftApp>, name: &str, at: egui::Rect) {
    let picture = h.render().unwrap();
    if let Some(dir) = std::env::var_os("TC_UI_SNAPSHOTS") {
        let dir = std::path::Path::new(&dir);
        picture.save(dir.join(format!("{name}.png"))).unwrap();
        std::fs::write(dir.join(format!("{name}.json")), json!([at.min.x, at.min.y, at.max.x, at.max.y]).to_string()).unwrap();
    }
}

/// The only reset that has something to put back
fn live_reset(h: &Harness<'_, TextureCraftApp>) -> egui::Rect {
    let found: Vec<_> = h
        .query_all_by_role(egui::Role::Button)
        .filter(|node| {
            let node = node.accesskit_node();
            !node.is_disabled() && node.label().is_some_and(|label| RESETS.contains(&label.as_str()))
        })
        .map(|node| node.rect())
        .collect();
    println!("live resets {found:?}");
    found[0]
}

fn hover_reset(h: &mut Harness<'_, TextureCraftApp>, name: &str) {
    for _ in 0..3 {
        h.query_all_by_role(egui::Role::Button)
            .find(|node| {
                let node = node.accesskit_node();
                !node.is_disabled() && node.label().is_some_and(|label| RESETS.contains(&label.as_str()))
            })
            .unwrap()
            .scroll_to_me();
        h.run_steps(20);
    }
    let at = live_reset(h);
    h.hover_at(at.center());
    settle(h);
    save(h, name, at);
}

fn tab(h: &mut Harness<'_, TextureCraftApp>, name: &str) {
    h.get_by_role_and_label(egui::Role::Tab, name).click();
    h.run_steps(60);
}

#[test]
#[ignore = "picture"]
fn size() {
    let mut h = app(&[("tool.brush", json!({"size": 0.1}))], false);
    hover_reset(&mut h, "size");
}

#[test]
#[ignore = "picture"]
fn card() {
    let mut h = app(&[("tool.material", json!({"channel": "metallic", "value": 0.8}))], false);
    tab(&mut h, "Material");
    hover_reset(&mut h, "card");
}

#[test]
#[ignore = "picture"]
fn stencil() {
    let mut h = app(&[], true);
    tab(&mut h, "Stencil");
    hover_reset(&mut h, "stencil");
}

#[test]
#[ignore = "picture"]
fn fill() {
    let mut h = app(&[("layer.add.fill", json!({"color": [0.8, 0.3, 0.1]})), ("layer.fill.projection", json!({"tiling": 3.0}))], false);
    hover_reset(&mut h, "fill");
}

/// "Thumbnail size": rest on it, open its menu, close it, leave
#[test]
#[ignore = "picture"]
fn leave() {
    let mut h = app(&[], false);
    let at = h.get_all_by_label("Thumbnail size").next().unwrap().rect();
    h.hover_at(at.center());
    settle(&mut h);
    save(&mut h, "leave-1-rest", at);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: at.center(), button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
        h.run_steps(2);
    }
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    h.hover_at(egui::pos2(880.0, 700.0));
    settle(&mut h);
    save(&mut h, "leave-2-gone", at);
}
