//! Throwaway: the shared-controls pictures, the same screens in every build (never merged)

use egui::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::docking::Panel;

fn app(fill: bool) -> Harness<'static, TextureCraftApp> {
    let mut session = texturecraft_engine::sample_session(256, 64).unwrap();
    if fill {
        texturecraft_engine::execute(&mut session, "layer.add.fill", &json!({"color": [0.8, 0.3, 0.1]})).unwrap();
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

fn save(h: &mut Harness<'_, TextureCraftApp>, name: &str) {
    for _ in 0..30 {
        std::thread::sleep(std::time::Duration::from_millis(40));
        h.run_steps(1);
    }
    let picture = h.render().unwrap();
    if let Some(dir) = std::env::var_os("TC_UI_SNAPSHOTS") {
        picture.save(std::path::Path::new(&dir).join(format!("{name}.png"))).unwrap();
    }
}

fn view(h: &mut Harness<'_, TextureCraftApp>, id: &str) {
    let ctx = h.ctx.clone();
    texturecraft_ui_egui::menus::invoke(h.state_mut(), &ctx, id);
    h.run_steps(8);
    // No control holds the keyboard focus, as in the BEFORE pictures
    ctx.memory_mut(|memory| {
        if let Some(id) = memory.focused() {
            memory.surrender_focus(id);
        }
    });
    h.run_steps(4);
}

#[test]
#[ignore = "picture"]
fn brush() {
    let mut h = app(false);
    save(&mut h, "brush");
}

#[test]
#[ignore = "picture"]
fn fill() {
    let mut h = app(true);
    save(&mut h, "fill");
}

#[test]
#[ignore = "picture"]
fn display() {
    let mut h = app(false);
    view(&mut h, "ui.view.display");
    save(&mut h, "display");
}

#[test]
#[ignore = "picture"]
fn shader() {
    let mut h = app(false);
    view(&mut h, "ui.view.shader");
    save(&mut h, "shader");
}

#[test]
#[ignore = "picture"]
fn symmetry() {
    let mut h = app(false);
    h.state_mut().run("tool.brush", json!({"symmetryRadial": 7, "symmetryAxis": "y"})).unwrap();
    h.run_steps(4);
    h.get_by_label("Symmetry settings").click();
    h.run_steps(8);
    save(&mut h, "symmetry");
}

#[test]
#[ignore = "picture"]
fn channels() {
    let mut h = app(false);
    h.state_mut().ui.dock.focus(Panel::TextureSetSettings);
    h.run_steps(8);
    h.get_by_role_and_label(Role::Button, "Add or remove channels").click();
    h.run_steps(8);
    save(&mut h, "channels");
}

#[test]
#[ignore = "picture"]
fn toast() {
    let mut h = app(false);
    for _ in 0..10 {
        h.run_steps(2);
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    h.state_mut().toast("Saved C:/Users/me/Pictures/render.png", false);
    h.run_steps(4);
    let picture = h.render().unwrap();
    if let Some(dir) = std::env::var_os("TC_UI_SNAPSHOTS") {
        picture.save(std::path::Path::new(&dir).join("toast.png")).unwrap();
    }
}
