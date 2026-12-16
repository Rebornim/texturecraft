//! The Alpha tab's Resolution band: Auto, Texture Set or Custom set the brush's alpha resolution; Custom's Size lists sides of the texture set

use egui::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use texturecraft_engine::paint::alpha_resolution::AlphaResolution;
use texturecraft_ui_egui::TextureCraftApp;

use crate::fill_support::click_node;

const WINDOW_SIZE: egui::Vec2 = egui::vec2(1600.0, 960.0);
const STARTUP_FRAMES: usize = 4;
const SETTLE_FRAMES: usize = 3;

/// The Mode switch's words
const MODES: [&str; 3] = ["Auto", "Texture Set", "Custom"];

fn app_on_alpha_tab() -> Harness<'static, TextureCraftApp> {
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut harness = Harness::builder()
        .with_size(WINDOW_SIZE)
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.prefs.language = "en".into();
    harness.run_steps(STARTUP_FRAMES);
    harness.get_by_role_and_label(Role::Tab, "Alpha").click();
    harness.run_steps(SETTLE_FRAMES);
    harness
}

/// Scrolls the Resolution band's rows into view (the Parameters band right below them) and clicks one of its modes
fn choose(harness: &mut Harness<'_, TextureCraftApp>, mode: &str) {
    harness.get_by_role_and_label(Role::Button, "Parameters").scroll_to_me();
    harness.run_steps(SETTLE_FRAMES);
    if harness.query_by_role_and_label(Role::RadioButton, mode).is_some() {
        click_node(harness, Role::RadioButton, mode);
        return;
    }

    // A panel too narrow for the switch's words shows it as a dropdown named by the mode chosen
    let shown = MODES.into_iter().find(|shown| harness.query_by_role_and_label(Role::ComboBox, shown).is_some());
    click_node(harness, Role::ComboBox, shown.unwrap_or_else(|| panic!("no Mode switch or dropdown")));
    click_node(harness, Role::ListBoxOption, mode);
}

/// Whether a size dropdown shows `text`
fn size_shows(harness: &Harness<'_, TextureCraftApp>, text: &str) -> bool {
    harness.query_all(egui_kittest::kittest::by().role(Role::ComboBox).label_contains(text)).next().is_some()
}

#[test]
fn resolution_band_sets_the_brush_and_custom_offers_sides() {
    let mut harness = app_on_alpha_tab();
    assert_eq!(harness.state().session.tool.brush.alpha_resolution, AlphaResolution::Auto);

    choose(&mut harness, "Texture Set");
    assert_eq!(harness.state().session.tool.brush.alpha_resolution, AlphaResolution::TextureSet);
    assert!(!size_shows(&harness, "128"), "only Custom has a size");

    choose(&mut harness, "Custom");
    assert!(matches!(harness.state().session.tool.brush.alpha_resolution, AlphaResolution::Custom { .. }));
    assert!(size_shows(&harness, "128"), "Custom starts at half the 256 texture set");

    choose(&mut harness, "Auto");
    assert_eq!(harness.state().session.tool.brush.alpha_resolution, AlphaResolution::Auto);
    assert!(!size_shows(&harness, "128"));
}
