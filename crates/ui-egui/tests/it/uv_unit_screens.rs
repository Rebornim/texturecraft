//! Pictures of the geometry mask rows and the Physical size section as they looked before the UI libs port

use egui::{Role, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;
use texturecraft_engine::commands::execute;
use texturecraft_engine::{Session, Tool};
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::state::ViewLayout;

type App = Harness<'static, TextureCraftApp>;

fn before() -> bool {
    std::env::var_os("TC_BEFORE").is_some()
}

/// Two UV tiles in one texture set, one mesh part on each
fn session(name: &str) -> Session {
    use texturecraft_engine::geom::glam::{Vec2, Vec3};
    use texturecraft_engine::geom::primitives::{cylinder, sphere};
    let mut mesh = cylinder(1.0, 1.3, 32);
    mesh.submeshes[0].name = "Body".into();
    let mut lid = sphere(1.08, 32, 16);
    for point in &mut lid.positions {
        *point = Vec3::new(point.x, point.y * 0.35 + 0.72, point.z);
    }
    for normal in &mut lid.normals {
        *normal = Vec3::new(normal.x, normal.y / 0.35, normal.z).normalize_or_zero();
    }
    for uv in &mut lid.uvs {
        *uv += Vec2::X;
    }
    lid.submeshes[0].name = "Lid".into();
    lid.materials.clear();
    mesh.append(&lid);
    mesh.submeshes[1].material = 0;
    Session::new_project(name, mesh, "builtin:udim_plane", None, 256).unwrap()
}

fn app(session: Session, size: egui::Vec2) -> App {
    let mut harness = Harness::builder()
        .with_size(size)
        .with_pixels_per_point(2.0)
        .wgpu()
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.prefs.language = "en".into();
    harness.state_mut().ui.layout = ViewLayout::Only2D;
    harness.run_steps(6);
    harness
}

fn save(harness: &mut App, name: &str) {
    harness.run_steps(6);
    let prefix = if before() { "old" } else { "oldmock" };
    let dir = std::path::PathBuf::from(std::env::var_os("TC_UI_SNAPSHOTS").expect("TC_UI_SNAPSHOTS"));
    std::fs::create_dir_all(&dir).unwrap();
    harness.render().unwrap().save(dir.join(format!("{prefix}-{name}.png"))).unwrap();
}

fn click(harness: &mut App, role: Role, label: &str) {
    harness.get_by_role_and_label(role, label).click();
    harness.run_steps(4);
}

/// Moves the pointer off the rows it clicked
fn rest_pointer(harness: &mut App) {
    harness.hover_at(egui::pos2(700.0, 500.0));
}

fn geometry_app(name: &str) -> App {
    let mut session = session(name);
    execute(&mut session, "layer.add.fill", &json!({})).unwrap();
    session.tool.tool = Tool::GeometryMask;
    app(session, vec2(1600.0, 960.0))
}

#[test]
#[ignore = "pictures"]
fn geometry_mask_section() {
    let mut harness = geometry_app("Tiles");
    save(&mut harness, "tool-start");
    if !before() {
        click(&mut harness, Role::CheckBox, "1001");
        rest_pointer(&mut harness);
        save(&mut harness, "tool-fill-tile-off");
    }
    let layers = harness.state().session.doc.project.texture_sets[0].stack.clone();
    let paint = layers.into_iter().find(|id| Some(*id) != harness.state().session.selected_layer()).unwrap().0;
    execute(&mut harness.state_mut().session, "layer.select", &json!({"layer": paint})).unwrap();
    save(&mut harness, "tool-paint-layer");
    if before() {
        return;
    }

    click(&mut harness, Role::CheckBox, "1001");
    rest_pointer(&mut harness);
    save(&mut harness, "tool-paint-tile-off");
    click_label(&mut harness, "Mesh parts");
    rest_pointer(&mut harness);
    save(&mut harness, "tool-paint-mesh-parts");
    click(&mut harness, Role::CheckBox, "Lid");
    rest_pointer(&mut harness);
    save(&mut harness, "tool-paint-part-off");
}

#[test]
#[ignore = "pictures"]
fn geometry_mask_menu() {
    let mut harness = geometry_app("Tiles");
    let row = harness.state().session.selected_layer().map(|id| harness.state().session.doc.project.layers[&id].name.clone()).unwrap();
    if !before() {
        click(&mut harness, Role::CheckBox, "1001");
    }
    harness.get_by_label(&row).click_secondary();
    harness.run_steps(6);
    save(&mut harness, "layer-menu-closed");
    let at = harness
        .get_all_by_label_contains("Geometry mask")
        .map(|node| node.rect())
        .filter(|rect| rect.top() < 455.0)
        .max_by(|a, b| a.left().total_cmp(&b.left()))
        .unwrap()
        .center();
    harness.hover_at(at);
    harness.run_steps(10);
    super::click_at(&mut harness, at);
    harness.run_steps(6);
    save(&mut harness, "layer-menu");
}

fn click_label(harness: &mut App, label: &str) {
    let at = harness.get_by_label(label).rect().center();
    super::click_at(harness, at);
}

fn physical_size(harness: &mut App, name: &str) {
    save(harness, name);
    if before() {
        return;
    }

    click(harness, Role::RadioButton, "Custom unit scale");
    save(harness, &format!("{name}-custom-empty"));
    let field = harness.get_by_role_and_label(Role::TextInput, "1 unit =").rect();
    super::click_at(harness, field.center());
    harness.event(egui::Event::Text("2.54".into()));
    harness.hover_at(field.right_center() + vec2(200.0, 40.0));
    harness.run_steps(2);
    save(harness, &format!("{name}-custom"));
}

#[test]
#[ignore = "pictures"]
fn new_project() {
    let mut harness = app(session("Tiles"), vec2(1600.0, 1800.0));
    let ctx = harness.ctx.clone();
    texturecraft_ui_egui::menus::invoke(harness.state_mut(), &ctx, "ui.newProject");
    harness.run_steps(6);
    harness.state_mut().ui.new_project.file = Some("robot.fbx".into());
    harness.run_steps(4);
    save(&mut harness, "new-project-top");
    harness.get_all_by_label("1 unit =").next().unwrap().scroll_to_me();
    harness.run_steps(30);
    physical_size(&mut harness, "new-project");
}

#[test]
#[ignore = "pictures"]
fn project_configuration() {
    let mut harness = app(session("Tiles"), vec2(1600.0, 1200.0));
    let ctx = harness.ctx.clone();
    texturecraft_ui_egui::menus::invoke(harness.state_mut(), &ctx, "ui.projectConfig");
    harness.run_steps(6);
    save(&mut harness, "project-config-top");
    let header = harness.get_all_by_label("Physical size").next().unwrap().rect().center();
    super::click_at(&mut harness, header);
    harness.run_steps(20);
    harness.get_all_by_label("1 unit =").next().unwrap().scroll_to_me();
    harness.run_steps(30);
    physical_size(&mut harness, "project-config");
}

#[test]
#[ignore = "pictures"]
fn fill_size() {
    for (project, name) in [("Tiles", "fill-size"), ("Custom unit", "fill-size-custom")] {
        let mut session = session(project);
        execute(&mut session, "layer.add.fill", &json!({})).unwrap();
        let layer = session.selected_layer().unwrap().0;
        execute(&mut session, "layer.fill.projection", &json!({"layer": layer, "projection": "planar", "scaleMode": "physicalSize"})).unwrap();
        session.tool.tool = Tool::Paint;
        let mut harness = app(session, vec2(1600.0, 1400.0));
        save(&mut harness, name);
        if before() {
            return;
        }
    }
}
