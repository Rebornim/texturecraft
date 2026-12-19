//! Throwaway: shows what the test build's log says on Linux

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use texturecraft_ui_egui::TextureCraftApp;

#[test]
#[ignore = "writes a sample log"]
fn sample_log() {
    let dir = std::env::var_os("TC_UI_SNAPSHOTS").unwrap();
    craft::ui::runtime::diag::start(std::fs::File::create(std::path::Path::new(&dir).join("sample-log.txt")).unwrap());
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    h.state_mut().ui.prefs.language = "en".into();
    h.run_steps(6);
    let at = h.get_all_by_label("Thumbnail size").next().unwrap().rect().center();
    h.hover_at(at);
    h.run_steps(60);
    h.get_all_by_label("Thumbnail size").next().unwrap().click();
    h.run_steps(5);
    h.get_all_by_label("Thumbnail size").next().unwrap().click();
    h.run_steps(5);
    h.hover_at(egui::pos2(800.0, 400.0));
    h.run_steps(60);
    let ctx = h.ctx.clone();
    texturecraft_ui_egui::menus::invoke(h.state_mut(), &ctx, "ui.resetUi");
    h.run_steps(5);
    h.get_by_role_and_label(egui::Role::Button, "Reset").click();
    h.run_steps(20);
}
