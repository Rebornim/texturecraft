//! Display Settings, Shader Settings, the symmetry popover and the Channels dialog keep the quiet look they had before the
//! move onto the shared components: page titles in capitals, groups that fold by a chevron, and small check boxes

use egui::{Color32, Rect, Role, Shape};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::docking::Panel;

use crate::{BAKE_RESOLUTION, SETTLE_FRAMES, STARTUP_FRAMES, TEXTURE_RESOLUTION};

/// Wide enough that the top bar shows Symmetry's settings button
const WINDOW_SIZE: egui::Vec2 = egui::vec2(1760.0, 960.0);

/// Frames for a dialog to open and lay itself out
const DIALOG_FRAMES: usize = 5;

/// How far a check box's face may be from a square
const SQUARE_SLACK: f32 = 0.5;

fn app() -> Harness<'static, TextureCraftApp> {
    let session = texturecraft_engine::sample_session(TEXTURE_RESOLUTION, BAKE_RESOLUTION).unwrap();
    let mut harness = Harness::builder()
        .with_size(WINDOW_SIZE)
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));

    // The labels below are English; a first run would speak the system's language
    harness.state_mut().ui.prefs.language = "en".into();
    harness.run_steps(STARTUP_FRAMES);
    harness
}

/// The last frame's shapes that lie inside `area`, folded groups flattened
fn painted_in(harness: &Harness<'_, TextureCraftApp>, area: Rect) -> Vec<Shape> {
    fn flatten(shape: &Shape, area: Rect, out: &mut Vec<Shape>) {
        match shape {
            Shape::Vec(inner) => inner.iter().for_each(|shape| flatten(shape, area, out)),
            Shape::PaintChunk(inner) => inner.iter().for_each(|shape| flatten(&shape.shape, area, out)),
            shape if shape.visual_bounding_rect().is_positive() && area.contains_rect(shape.visual_bounding_rect()) => out.push(shape.clone()),
            _ => {}
        }
    }

    let mut out = Vec::new();
    harness.output().shapes.iter().for_each(|clipped| flatten(&clipped.shape, area, &mut out));
    out
}

/// The box the check box `label` paints, its fill, and the height of its label's line
fn face(harness: &Harness<'_, TextureCraftApp>, label: &str) -> (Rect, Color32, f32) {
    let row = harness.get_by_role_and_label(Role::CheckBox, label).rect().expand(1.0);
    let shapes = painted_in(harness, row);
    let square = |rect: Rect| (rect.width() - rect.height()).abs() < SQUARE_SLACK;
    let (side, fill) = shapes
        .iter()
        .find_map(|shape| match shape {
            Shape::Rect(rect) if square(rect.rect) && rect.fill.a() > 0 => Some((rect.rect, rect.fill)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{label} paints a box in {row:?}"));
    let line = shapes
        .iter()
        .find_map(|shape| match shape {
            Shape::Text(text) if text.galley.text() == label => Some(text.galley.rect.height()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{label} paints its label"));
    (side, fill, line)
}

/// Fails unless the check box `label` is smaller than the line of text beside it
fn assert_small(harness: &Harness<'_, TextureCraftApp>, label: &str) {
    let (side, _, line) = face(harness, label);
    assert!(side.height() < line, "{label}: the box {side:?} is smaller than its label's line of {line}");
}

/// Whether `text` is painted as written, letter case included
fn paints(harness: &Harness<'_, TextureCraftApp>, text: &str) -> bool {
    painted_in(harness, Rect::EVERYTHING).iter().any(|shape| matches!(shape, Shape::Text(found) if found.galley.text() == text))
}

/// Whether the foldable group `title` draws its arrow as a line, not as a filled triangle
fn folds_by_a_chevron(harness: &Harness<'_, TextureCraftApp>, title: &str) -> bool {
    let row = harness.get_by_role_and_label(Role::Button, title).rect().expand(1.0);
    let arrows: Vec<bool> = painted_in(harness, row)
        .iter()
        .filter_map(|shape| match shape {
            Shape::Path(path) => Some(path.fill.a() == 0),
            _ => None,
        })
        .collect();
    !arrows.is_empty() && arrows.into_iter().all(|line| line)
}

#[test]
fn display_settings_titles_are_capitals_over_plain_groups_and_small_boxes() {
    let mut harness = app();
    crate::show_rail_panel(&mut harness, "ui.view.display", Panel::Display);

    assert!(harness.query_by_role_and_label(Role::Heading, "Environment settings").is_some(), "the page title keeps its name as written");
    assert!(paints(&harness, "ENVIRONMENT SETTINGS"), "and is drawn in capitals");
    assert!(harness.query_by_role_and_label(Role::Button, "Environment").is_none(), "a plain group does not fold");
    assert_small(&harness, "Cast shadows");

    harness.get_by_role_and_label(Role::Button, "Post effects").scroll_to_me();
    harness.run_steps(SETTLE_FRAMES);
    assert!(folds_by_a_chevron(&harness, "Post effects"), "Post effects folds by a chevron");
}

#[test]
fn shader_settings_groups_fold_by_a_chevron_and_hold_small_boxes() {
    let mut harness = app();
    crate::show_rail_panel(&mut harness, "ui.view.shader", Panel::Shader);

    assert!(folds_by_a_chevron(&harness, "Transmission"), "Transmission folds by a chevron");
    assert_small(&harness, "Enable transmission");
}

#[test]
fn the_symmetry_popover_has_small_boxes_and_leaves_by_escape_alone() {
    let mut harness = app();
    crate::click_widget(&mut harness, Role::Button, "Symmetry settings");
    let axes = harness.state().session.tool.brush.symmetry.clone();
    let history = harness.state().session.history_labels();
    for axis in ["X", "Y", "Z"] {
        assert_small(&harness, axis);
    }

    harness.key_press(egui::Key::Escape);
    harness.run_steps(SETTLE_FRAMES);
    assert!(harness.query_by_role_and_label(Role::CheckBox, "X").is_none(), "Escape closes the popover");
    assert_eq!(harness.state().session.tool.brush.symmetry, axes, "and leaves the symmetry alone");
    assert_eq!(harness.state().session.history_labels(), history, "with no undo step");
}

#[test]
fn the_channels_dialogs_boxes_are_small_and_show_their_state() {
    let mut harness = app();
    let ctx = harness.ctx.clone();
    texturecraft_ui_egui::menus::invoke(harness.state_mut(), &ctx, "ui.view.textureSetSettings");
    harness.run_steps(SETTLE_FRAMES);
    crate::click_widget(&mut harness, Role::Button, "Add or remove channels");
    harness.run_steps(DIALOG_FRAMES);

    assert_small(&harness, "User0");
    let (_, empty, _) = face(&harness, "User0");
    crate::click_widget(&mut harness, Role::CheckBox, "User0");
    let (_, ticked, _) = face(&harness, "User0");
    assert_ne!(ticked, empty, "a ticked box reads apart from an empty one");
}
