//! The hover preview's line about the tile's dots: shown for an asset that varies at random, and only for one

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use texturecraft_ui_egui::TextureCraftApp;

/// The Textures type's position in the shelf's type row (its table is crate-private)
const TEXTURES_TYPE: usize = 6;
/// Frame length in seconds, so a few frames pass the tooltip's delay
const STEP_SECONDS: f32 = 0.25;
const LINE: &str = "Changes with the random seed";

fn shelf() -> Harness<'static, TextureCraftApp> {
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_step_dt(STEP_SECONDS)
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.shelf_tab = TEXTURES_TYPE;
    harness.run_steps(4);
    harness
}

/// Whether hovering tile `label` shows the random line
fn line_on_hover(label: &str) -> bool {
    let mut harness = shelf();
    harness.get_all_by_label(label).next().unwrap_or_else(|| panic!("no tile {label}")).hover();
    harness.run_steps(6);
    assert!(harness.query_all_by_label(label).count() > 1, "the hover preview of {label} is open");
    harness.query_by_label(LINE).is_some()
}

#[test]
fn random_line_shown_exactly_for_random_assets() {
    // Clouds follow the seed; a checker board is the same under every seed
    assert!(line_on_hover("Clouds"), "a seeded procedural says it changes with the seed");
    assert!(!line_on_hover("Checker"), "a fixed procedural has no such line");
}
