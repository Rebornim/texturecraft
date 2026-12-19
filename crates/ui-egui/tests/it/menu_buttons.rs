//! The panels' menu buttons show a chevron beside their icon, which tells them from the buttons that act at once

use egui::accesskit::Role;
use egui::{Rect, Shape};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::state::Mode;

use crate::{BAKE_RESOLUTION, SETTLE_FRAMES, STARTUP_FRAMES, TEXTURE_RESOLUTION};

const WINDOW_SIZE: egui::Vec2 = egui::vec2(1600.0, 1000.0);

/// How far a chevron's middle may lie above or below its button's middle, in points
const CHEVRON_OFFSET: f32 = 2.0;

/// Whether `button` paints a line of its own in its right half at mid height, where the chevron stands beside the icon
fn has_a_chevron(harness: &Harness<'_, TextureCraftApp>, button: &str) -> bool {
    fn paints_it(shape: &Shape, button: Rect) -> bool {
        match shape {
            Shape::Path(path) => {
                let line = path.visual_bounding_rect();
                button.contains_rect(line) && line.center().x > button.center().x && (line.center().y - button.center().y).abs() < CHEVRON_OFFSET
            }
            Shape::Vec(shapes) => shapes.iter().any(|shape| paints_it(shape, button)),
            Shape::PaintChunk(shapes) => shapes.iter().any(|clipped| paints_it(&clipped.shape, button)),
            _ => false,
        }
    }

    let button = harness.get_by_role_and_label(Role::Button, button).rect();
    harness.output().shapes.iter().any(|clipped| paints_it(&clipped.shape, button))
}

#[test]
fn menu_buttons_show_a_chevron_beside_their_icon() {
    let session = texturecraft_engine::sample_session(TEXTURE_RESOLUTION, BAKE_RESOLUTION).unwrap();
    let mut harness = Harness::builder()
        .with_size(WINDOW_SIZE)
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.prefs.language = "en".into();
    harness.run_steps(STARTUP_FRAMES);

    assert!(!has_a_chevron(&harness, "Remove layer"), "a button that acts at once shows its icon alone");
    for menu in ["Add effect", "Add mask", "Show or hide texture sets", "Texture set list settings"] {
        assert!(has_a_chevron(&harness, menu), "{menu} has a chevron beside its icon");
    }

    harness.state_mut().ui.mode = Mode::Baking;
    harness.run_steps(SETTLE_FRAMES);
    assert!(has_a_chevron(&harness, "Texture sets to bake"), "the baking list's menu has one too");
}
