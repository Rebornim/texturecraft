//! Open all groups and Close all groups of the Properties panel: from a group's right-click menu and as commands

use egui::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use serde_json::json;
use texturecraft_engine::core::LayerId;
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::menus::invoke;
use texturecraft_ui_egui::properties_popup::PropertiesPopup;

use crate::SETTLE_FRAMES;
use crate::fill_support::fill_app;

/// Tall enough that Properties shows both patterns with their groups open
const WINDOW_SIZE: egui::Vec2 = egui::vec2(1600.0, 2400.0);

/// A fill whose Base color and Roughness read patterns, so two groups share the title Attributes
fn app() -> (Harness<'static, TextureCraftApp>, LayerId) {
    let (mut harness, layer) = fill_app(json!({}), None, Some("Material"), WINDOW_SIZE);
    for (channel, on) in [("baseColor", true), ("roughness", true), ("metallic", false), ("normal", false), ("height", false)] {
        harness.state_mut().run("layer.fill.set", json!({"layer": layer.0, "channel": channel, "enabled": on})).unwrap();
    }
    for channel in ["baseColor", "roughness"] {
        harness.state_mut().run("layer.fill.set", json!({"layer": layer.0, "channel": channel, "procedural": "Clouds"})).unwrap();
    }
    harness.run_steps(SETTLE_FRAMES);
    (harness, layer)
}

/// Whether each group titled `title` is open, top to bottom
fn open(harness: &Harness<'_, TextureCraftApp>, title: &str) -> Vec<bool> {
    let mut groups: Vec<(f32, bool)> =
        harness.query_all_by_label(title).filter_map(|node| node.accesskit_node().data().is_expanded().map(|open| (node.rect().top(), open))).collect();
    groups.sort_by(|a, b| a.0.total_cmp(&b.0));
    groups.into_iter().map(|(_, open)| open).collect()
}

fn command(harness: &mut Harness<'_, TextureCraftApp>, id: &str) {
    let ctx = harness.ctx.clone();
    invoke(harness.state_mut(), &ctx, id);
    harness.run_steps(SETTLE_FRAMES);
}

fn press(harness: &mut Harness<'_, TextureCraftApp>, button: egui::PointerButton, pos: egui::Pos2) {
    harness.hover_at(pos);
    harness.run_steps(1);
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton { pos, button, pressed, modifiers: egui::Modifiers::NONE });
        harness.run_steps(1);
    }
    harness.run_steps(SETTLE_FRAMES);
}

#[test]
fn the_menu_of_a_group_opens_and_closes_them_all() {
    let (mut harness, _) = app();
    let title = harness.get_all_by_role_and_label(Role::Heading, "Attributes").next().unwrap().rect().center();

    assert_eq!(open(&harness, "Attributes"), [false, false], "each group starts as it did before");

    press(&mut harness, egui::PointerButton::Primary, title);

    assert_eq!(open(&harness, "Attributes"), [true, false], "a click opens its own group only");

    for (row, expected) in [("Open all groups", true), ("Close all groups", false)] {
        press(&mut harness, egui::PointerButton::Secondary, title);
        let at = harness.get_by_role_and_label(Role::MenuItem, row).rect().center();
        press(&mut harness, egui::PointerButton::Primary, at);

        assert_eq!(open(&harness, "Attributes"), [expected; 2], "{row}");
    }
}

#[test]
fn the_commands_reach_the_shown_selection_only() {
    let (mut harness, layer) = app();

    command(&mut harness, "ui.properties.openAllGroups");

    assert_eq!(open(&harness, "Attributes"), [true, true]);

    let copy = harness.state_mut().run("layer.duplicate", json!({"layer": layer.0})).unwrap();
    harness.run_steps(SETTLE_FRAMES);

    assert_ne!(harness.state().session.selected_layer(), Some(layer), "the copy is selected: {copy}");
    assert!(!open(&harness, "Attributes").contains(&true), "another layer keeps its own groups");
}

#[test]
fn the_popup_and_the_dock_keep_their_groups_apart() {
    let (mut harness, _) = app();
    let bounds = harness.state().viewport_rect;
    harness.state_mut().properties_popup = PropertiesPopup { open: true, at: bounds.min, bounds };
    harness.run_steps(SETTLE_FRAMES);
    let popup = harness.get_by_role_and_label(Role::Dialog, "Properties").rect();
    let title =
        harness.get_all_by_role_and_label(Role::Heading, "Filtering and edges").map(|node| node.rect().center()).find(|at| popup.contains(*at)).unwrap();

    press(&mut harness, egui::PointerButton::Primary, title);

    let states = open(&harness, "Filtering and edges");
    assert!(states.contains(&true) && states.contains(&false), "only the popup's group closed: {states:?}");
}
