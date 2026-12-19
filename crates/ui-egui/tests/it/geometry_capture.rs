//! Check branch only: pictures of the Geometry mask page
use egui::{Role, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;
use texturecraft_engine::{Session, Tool, execute};
use texturecraft_ui_egui::TextureCraftApp;

#[test]
#[ignore]
fn capture() {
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
    let mut session = Session::new_project("Tiles", mesh, "builtin:udim_plane", None, 256).unwrap();
    execute(&mut session, "layer.add.paint", &json!({})).unwrap();
    session.tool.tool = Tool::GeometryMask;
    let mut h = Harness::builder()
        .with_size(vec2(1600.0, 960.0))
        .with_pixels_per_point(2.0)
        .wgpu()
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    h.state_mut().ui.prefs.language = "en".into();
    h.run_steps(6);
    let dir = std::path::PathBuf::from(std::env::var_os("TC_UI_SNAPSHOTS").unwrap());
    let mut save = |h: &mut Harness<'static, TextureCraftApp>, name: &str| {
        h.hover_at(egui::pos2(700.0, 500.0));
        for _ in 0..20 {
            h.run_steps(2);
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let image = h.render().unwrap();
        image.save(dir.join(format!("{name}.png"))).unwrap();
    };
    save(&mut h, "tiles-all");
    h.get_by_role_and_label(Role::CheckBox, "1001").click();
    h.run_steps(4);
    save(&mut h, "tiles-1001-off");
    h.get_by_role_and_label(Role::RadioButton, "Mesh parts").click();
    h.run_steps(4);
    h.get_by_role_and_label(Role::CheckBox, "Lid").click();
    h.run_steps(4);
    save(&mut h, "parts-lid-off");
}
