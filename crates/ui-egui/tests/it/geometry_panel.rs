//! The Geometry mask tool's Properties page, the layer menu's Geometry mask rows and the tool's click, on a texture set
//! with two UV tiles and two mesh parts

use egui::{Key, Modifiers, PointerButton, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};
use texturecraft_engine::core::GeometryMask;
use texturecraft_engine::{Session, Tool, execute};
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::state::ViewLayout;

use crate::{SETTLE_FRAMES, STARTUP_FRAMES};

type App = Harness<'static, TextureCraftApp>;

const PAGE_TITLE: &str = "Properties - Geometry mask";
/// Parts Lid on tile 1001 and Body on tile 1002, in one texture set
const TWO_TILES: &str = "o Lid\nv -1 0 0\nv 0 0 0\nv 0 1 0\nv -1 1 0\nvt 0 0\nvt 1 0\nvt 1 1\nvt 0 1\nf 1/1 2/2 3/3 4/4\n\
                         o Body\nv 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nvt 1 0\nvt 2 0\nvt 2 1\nvt 1 1\nf 5/5 6/6 7/7 8/8\n";

/// The two-part mesh with UV tiles on or off, a fill layer selected and the Geometry mask tool equipped
fn app(tiled: bool) -> App {
    let mut session = Session::from_mesh_bytes("tiles.obj", TWO_TILES.as_bytes(), 128, "tiles").unwrap();
    execute(&mut session, "textureSet.uvTiles", &json!({"enabled": tiled})).unwrap();
    execute(&mut session, "layer.add.fill", &json!({})).unwrap();
    session.tool.tool = Tool::GeometryMask;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.prefs.language = "en".into();
    harness.run_steps(STARTUP_FRAMES);
    harness
}

fn run(harness: &mut App, command: &str, params: Value) -> Value {
    let result = execute(&mut harness.state_mut().session, command, &params).unwrap();
    harness.run_steps(SETTLE_FRAMES);
    result
}

fn mask(harness: &App) -> Option<GeometryMask> {
    let session = &harness.state().session;
    session.doc.project.layers[&session.selected_layer().unwrap()].geometry_mask.clone()
}

fn tiles(tiles: &[u32]) -> Option<GeometryMask> {
    Some(GeometryMask::UvTiles { tiles: tiles.to_vec() })
}

fn parts(parts: &[&str]) -> Option<GeometryMask> {
    Some(GeometryMask::Parts(parts.iter().map(|part| (*part).to_owned()).collect()))
}

fn undo_steps(harness: &App) -> usize {
    harness.state().session.history_labels().len()
}

fn pick(harness: &mut App, role: Role, label: &str) {
    harness.get_by_role_and_label(role, label).click();
    harness.run_steps(SETTLE_FRAMES);
}

/// Clicks the picture of the card whose checkbox is `name`, above the checkbox
fn click_picture(harness: &mut App, name: &str) {
    let check = harness.get_by_role_and_label(Role::CheckBox, name).rect();
    click_at(harness, check.center_top() - egui::vec2(0.0, 20.0));
}

fn click_at(harness: &mut App, at: egui::Pos2) {
    harness.hover_at(at);
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        harness.run_steps(SETTLE_FRAMES);
    }
}

#[test]
fn every_kind_of_layer_and_target_shows_the_same_page() {
    let mut harness = app(true);
    run(&mut harness, "mask.add.white", json!({}));
    let shows_page = |harness: &App, what: &str| {
        assert!(harness.query_all_by_label_contains(PAGE_TITLE).next().is_some(), "{what}: the panel is titled for the tool");
        for tile in ["1001", "1002"] {
            assert_eq!(harness.query_all_by_role_and_label(Role::CheckBox, tile).count(), 1, "{what}: one card for tile {tile}");
        }
        assert!(harness.query_by_role_and_label(Role::Tab, "Alpha").is_none(), "{what}: no brush tabs");
    };
    shows_page(&harness, "a fill layer's mask");

    run(&mut harness, "layer.add.paint", json!({}));
    shows_page(&harness, "a paint layer");
    run(&mut harness, "layer.group", json!({}));
    shows_page(&harness, "a folder");

    harness.state_mut().session.tool.tool = Tool::Paint;
    run(&mut harness, "layer.add.paint", json!({}));
    assert!(harness.query_by_role_and_label(Role::CheckBox, "1001").is_none(), "another tool gets its own page");
}

#[test]
fn a_card_shows_or_hides_the_layer_by_pointer_and_keyboard() {
    let mut harness = app(true);
    let steps = undo_steps(&harness);

    click_picture(&mut harness, "1001");
    assert_eq!(mask(&harness), tiles(&[1002]), "a click on the picture hides the layer on that tile");
    assert_eq!(undo_steps(&harness), steps + 1, "as one undo step");
    assert!(harness.query_by_label("Shown on 1 of 2").is_some());

    pick(&mut harness, Role::CheckBox, "1002");
    assert_eq!(mask(&harness), tiles(&[]), "the checkbox itself counts once");

    harness.get_by_role_and_label(Role::CheckBox, "1001").focus();
    harness.run_steps(SETTLE_FRAMES);
    harness.key_press(Key::Space);
    harness.run_steps(SETTLE_FRAMES);
    assert_eq!(mask(&harness), tiles(&[1001]), "Space ticks the focused card");

    pick(&mut harness, Role::CheckBox, "1002");
    assert_eq!(mask(&harness), None, "ticking the last hidden tile clears the mask");
}

#[test]
fn the_switch_and_the_reset_show_the_layer_everywhere_in_one_step() {
    let mut harness = app(true);
    let steps = undo_steps(&harness);
    pick(&mut harness, Role::RadioButton, "Mesh parts");
    assert_eq!(undo_steps(&harness), steps, "without a mask the switch changes no layer");
    pick(&mut harness, Role::CheckBox, "Lid");
    assert_eq!(mask(&harness), parts(&["Body"]));

    pick(&mut harness, Role::RadioButton, "UV tiles");
    assert_eq!(mask(&harness), None, "a parts mask does not carry over to tiles");
    assert_eq!(undo_steps(&harness), steps + 2);
    assert!(harness.query_by_role_and_label(Role::CheckBox, "1001").is_some());

    pick(&mut harness, Role::CheckBox, "1001");
    pick(&mut harness, Role::Button, "Show everywhere");
    assert_eq!(mask(&harness), None);
    assert_eq!(undo_steps(&harness), steps + 4);
}

#[test]
fn a_tile_mask_left_without_uv_tiles_can_be_cleared() {
    let mut harness = app(true);
    run(&mut harness, "layer.set", json!({"geometryMask": {"uvTiles": [1002]}}));
    run(&mut harness, "textureSet.uvTiles", json!({"enabled": false}));
    assert_eq!(mask(&harness), tiles(&[1002]), "the mask waits for its tile");

    pick(&mut harness, Role::Button, "Show everywhere");
    assert_eq!(mask(&harness), None);
    assert!(harness.query_by_role_and_label(Role::RadioButton, "UV tiles").is_none(), "one tile is no choice");
    assert!(harness.query_by_role_and_label(Role::CheckBox, "Lid").is_some());
}

#[test]
fn a_click_in_the_view_switches_parts_but_not_tiles() {
    let mut harness = app(true);
    harness.state_mut().ui.layout = ViewLayout::Only3D;
    harness.run_steps(SETTLE_FRAMES);
    // Off the seam between the two parts, which is in the middle
    let on_model = harness.state().viewport_rect.center() + egui::vec2(20.0, 0.0);

    click_at(&mut harness, on_model);
    assert_eq!(mask(&harness), None, "tiles are ticked in Properties");

    pick(&mut harness, Role::RadioButton, "Mesh parts");
    click_at(&mut harness, on_model);
    assert!(matches!(mask(&harness), Some(GeometryMask::Parts(shown)) if shown.len() == 1), "a part is clicked in the view");
}

#[test]
fn the_layer_menu_lists_tiles_and_parts_and_greys_the_list_not_in_use() {
    let mut harness = app(true);
    let open = |harness: &mut App| {
        let name = {
            let session = &harness.state().session;
            session.doc.project.layers[&session.selected_layer().unwrap()].name.clone()
        };
        super::layer_row(harness, &name).click_secondary();
        harness.run_steps(SETTLE_FRAMES);
        harness.get_by_role_and_label(Role::MenuItem, "Geometry mask").click();
        harness.run_steps(SETTLE_FRAMES);
    };
    // The cards of the tool's page have the same names
    harness.state_mut().session.tool.tool = Tool::Paint;

    open(&mut harness);
    pick(&mut harness, Role::MenuItemCheckBox, "1001");
    assert_eq!(mask(&harness), tiles(&[1002]));

    open(&mut harness);
    let greyed = |harness: &App, name: &str| harness.get_by_role_and_label(Role::MenuItemCheckBox, name).accesskit_node().is_disabled();
    assert!(greyed(&harness, "Lid") && !greyed(&harness, "1001"));
    pick(&mut harness, Role::MenuItem, "Show everywhere");
    assert_eq!(mask(&harness), None);
}

#[test]
fn a_set_without_uv_tiles_keeps_the_parts_menu() {
    let mut harness = app(false);
    harness.state_mut().session.tool.tool = Tool::Paint;
    let name = {
        let session = &harness.state().session;
        session.doc.project.layers[&session.selected_layer().unwrap()].name.clone()
    };
    super::layer_row(&harness, &name).click_secondary();
    harness.run_steps(SETTLE_FRAMES);
    pick(&mut harness, Role::MenuItem, "Geometry mask");

    assert!(harness.query_by_role_and_label(Role::MenuItemCheckBox, "1001").is_none());
    assert!(harness.query_by_role_and_label(Role::MenuItem, "Show on all parts").is_some());
    pick(&mut harness, Role::MenuItemCheckBox, "Lid");
    assert_eq!(mask(&harness), parts(&["Body"]));
}
