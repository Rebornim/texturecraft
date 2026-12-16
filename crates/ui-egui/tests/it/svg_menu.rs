//! An SVG image's right-click menu changes how it is drawn: the kept file is drawn again

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use texturecraft_ui_egui::TextureCraftApp;

/// The Textures type's position in the shelf's type row (its table is crate-private)
const TEXTURES_TYPE: usize = 6;

const DRAWING: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="50"><rect x="10" y="10" width="30" height="30" fill="#ff0000"/></svg>"##;

#[test]
fn the_menu_of_an_svg_image_crops_it_to_the_drawing() {
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.shelf_tab = TEXTURES_TYPE;
    let (name, _) = harness.state_mut().session.import_svg_bytes("badge.svg", DRAWING.as_bytes().to_vec(), Default::default()).unwrap();
    harness.run_steps(4);
    let page = harness.state().session.images[&name].width as f32 / harness.state().session.images[&name].height as f32;

    harness.get_all_by_label(&name).next().unwrap_or_else(|| panic!("no tile {name}")).click_secondary();
    harness.run_steps(3);
    harness.get_by_label_contains("Cropped to the drawing").click();
    harness.run_steps(3);

    let image = &harness.state().session.images[&name];
    assert!(page > 1.5, "the page is twice as wide as it is high");
    assert_eq!(image.width, image.height, "cropped to the square it draws");
}
