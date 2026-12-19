//! A shelf image or alpha dropped on the Layers panel asks what it becomes, then lands where it was dropped

use egui::{Key, Pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use serde_json::json;
use texturecraft_engine::Tool;
use texturecraft_engine::core::{Channel, Layer};
use texturecraft_engine::execute;
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::docking::Panel;
use texturecraft_ui_egui::shelf::Asset;

use crate::shelf_drop::{ball_stack_names, click, drop_asset, import_white_image, menu_open, sample_app};

/// How far inside a row's edge a drop still lands between rows
const EDGE: f32 = 2.0;

/// The sample app in English with a paint layer "Above" over one named "Below"
fn app_with_rows() -> Harness<'static, TextureCraftApp> {
    let mut harness = sample_app();
    let app = harness.state_mut();
    app.ui.prefs.language = "en".into();
    for name in ["Below", "Above"] {
        execute(&mut app.session, "layer.add.paint", &json!({"name": name})).unwrap();
    }
    harness.run_steps(4);
    harness
}

/// Between the rows "Above" and "Below"
fn between_rows(harness: &Harness<'_, TextureCraftApp>) -> Pos2 {
    let row = crate::layer_row(harness, "Above").rect();
    egui::pos2(row.center().x, row.bottom() - EDGE)
}

/// Drops `asset` between the two rows, which opens the menu there
fn drop_between(harness: &mut Harness<'_, TextureCraftApp>, asset: Asset) -> Pos2 {
    let position = between_rows(harness);
    drop_asset(harness, asset, position);

    // The menu's first frame only measures it
    harness.run_steps(2);
    assert!(menu_open(harness, position), "the drop asks first");
    position
}

/// Picks the menu item `label` nearest the drop at `position`
fn pick(harness: &mut Harness<'_, TextureCraftApp>, position: Pos2, label: &str) {
    let distance = |node: &egui_kittest::Node<'_>| node.rect().distance_to_pos(position);
    harness.get_all_by_label(label).min_by(|a, b| distance(a).total_cmp(&distance(b))).unwrap().click();
    harness.run_steps(3);
}

fn selected_layer<'h>(harness: &'h Harness<'_, TextureCraftApp>) -> &'h Layer {
    let session = &harness.state().session;
    session.doc.project.layer(session.selected_layer().unwrap()).unwrap()
}

#[test]
fn a_texture_on_the_stack_asks_then_lands_there() {
    for (choice, masked) in [("Roughness", false), ("Mask", true)] {
        let mut harness = app_with_rows();
        let image = import_white_image(&mut harness);
        let before = (harness.state().session.history_labels().len(), ball_stack_names(&harness));
        let position = drop_between(&mut harness, Asset::Texture(image));

        assert_eq!((harness.state().session.history_labels().len(), ball_stack_names(&harness)), before, "nothing happens before the pick");

        pick(&mut harness, position, choice);

        let names = ball_stack_names(&harness);
        assert_eq!(names[names.len() - 3..], ["Below", "logo 1", "Above"], "{choice}");
        assert_eq!(harness.state().session.history_labels().len(), before.0 + 1, "{choice}: one undo step");

        let layer = selected_layer(&harness);
        assert_eq!((layer.name.as_str(), layer.mask.is_some()), ("logo 1", masked));
        assert_eq!(layer.channels.keys().eq([&Channel::Roughness]), !masked, "{choice}");

        harness.state_mut().run("edit.undo", json!({})).unwrap();
        assert_eq!(ball_stack_names(&harness), before.1);
    }
}

#[test]
fn an_alpha_on_the_middle_of_a_row_asks_too() {
    let mut harness = app_with_rows();
    let name = format!("{} 1", texturecraft_engine::paint::alphas::find("scratches").unwrap().label);
    let row = crate::layer_row(&harness, "Above").rect().center();
    drop_asset(&mut harness, Asset::Alpha("scratches"), row);
    harness.run_steps(2);
    pick(&mut harness, row, "Mask");

    let names = ball_stack_names(&harness);
    assert_eq!(names[names.len() - 3..], ["Below", name.as_str(), "Above"]);
    assert!(selected_layer(&harness).mask.is_some());
}

#[test]
fn a_waiting_menu_goes_with_what_it_was_for() {
    type Change = fn(&mut Harness<'_, TextureCraftApp>);
    let changes: [(&str, Change); 5] = [
        ("Escape", |harness| harness.key_press(Key::Escape)),
        ("a press outside", |harness| click(harness, egui::pos2(700.0, 945.0))),
        ("another texture set", |harness| {
            harness.state_mut().run("textureSet.select", json!({"ts": 1})).unwrap();
        }),
        ("the layers there removed", |harness| {
            // The drop is beside one of the two rows it lies between
            for _ in ["Above", "Below"] {
                harness.state_mut().run("layer.remove", json!({})).unwrap();
            }
        }),
        ("a hidden panel", |harness| harness.state_mut().ui.dock.close(Panel::Layers)),
    ];

    for (change, apply) in changes {
        let mut harness = app_with_rows();
        let image = import_white_image(&mut harness);
        let position = drop_between(&mut harness, Asset::Texture(image));
        apply(&mut harness);
        harness.run_steps(3);
        assert!(!menu_open(&harness, position), "{change}");

        // Back where it was, the drop does not come back
        harness.state_mut().run("textureSet.select", json!({"ts": 0})).unwrap();
        harness.state_mut().ui.dock.focus(Panel::Layers);
        harness.run_steps(3);
        assert!(!menu_open(&harness, position), "{change}: the drop was let go");
        assert!(!ball_stack_names(&harness).contains(&"logo 1".to_string()), "{change}: nothing was added");
    }
}

#[test]
fn a_tool_shortcut_waits_while_the_menu_is_open() {
    let mut harness = app_with_rows();
    let image = import_white_image(&mut harness);
    let position = drop_between(&mut harness, Asset::Texture(image));
    let tool = harness.state().session.tool.tool;

    // 4 picks the polygon fill tool
    harness.key_press(Key::Num4);
    harness.run_steps(2);
    assert_eq!(harness.state().session.tool.tool, tool);

    harness.key_press(Key::Escape);
    harness.run_steps(2);
    assert!(!menu_open(&harness, position));
    harness.key_press(Key::Num4);
    harness.run_steps(2);
    assert_eq!(harness.state().session.tool.tool, Tool::PolygonFill, "the shortcut works again once the menu is gone");
}
