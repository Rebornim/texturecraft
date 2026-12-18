//! Pictures of asset drags over the layer stack and the model, mid-drag and dropped

use egui::{Event, Modifiers, PointerButton, Pos2, Rect};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use serde_json::json;
use texturecraft_engine::execute;
use texturecraft_engine::geom::glam::Vec2;
use texturecraft_ui_egui::TextureCraftApp;

const SMART_MASKS: usize = 2;
const FILTERS: usize = 3;
const TEXTURES: usize = 6;

fn scene() -> Harness<'static, TextureCraftApp> {
    let mut session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut png = Vec::new();
    image::RgbaImage::from_fn(64, 64, |x, y| {
        let on = (x / 8 + y / 8) % 2 == 0;
        image::Rgba(if on { [230, 120, 60, 255] } else { [40, 90, 140, 255] })
    })
    .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
    .unwrap();
    session.import_resource_bytes("checker.png", png).unwrap();
    execute(&mut session, "layer.add.fill", &json!({"name": "Fill 1", "color": [0.6, 0.3, 0.1]})).unwrap();
    execute(&mut session, "layer.add.paint", &json!({"name": "Paint 2"})).unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_pixels_per_point(2.0)
        .wgpu()
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|context| {
            let mut app = TextureCraftApp::new(context, session);
            app.ui.prefs.language = "en".into();
            app.ui.layout = texturecraft_ui_egui::state::ViewLayout::Only3D;
            app
        });
    // The 3D view and the list settle only once a frame was drawn
    for _ in 0..4 {
        harness.run_steps(8);
        harness.render().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));
    }
    harness
}

fn save(harness: &mut Harness<'_, TextureCraftApp>, name: &str) {
    harness.run_steps(8);
    let image = harness.render().unwrap();
    if let Some(directory) = std::env::var_os("TC_UI_SNAPSHOTS") {
        image.save(std::path::Path::new(&directory).join(format!("{name}.png"))).unwrap();
    }
}

fn settle(harness: &mut Harness<'_, TextureCraftApp>) {
    // Away from the model, so no brush outline covers the result
    harness.hover_at(egui::pos2(700.0, 945.0));
    for _ in 0..4 {
        harness.run_steps(8);
        harness.render().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));
    }
}

fn report(harness: &Harness<'_, TextureCraftApp>) {
    let session = &harness.state().session;
    let names: Vec<_> = session.doc.project.texture_sets[0].stack.iter().map(|id| session.doc.project.layer(*id).unwrap().name.clone()).collect();
    eprintln!("stack {names:?}, undo {:?}", session.history_labels());
}

fn button(harness: &mut Harness<'_, TextureCraftApp>, position: Pos2, pressed: bool) {
    harness.event(Event::PointerButton { pos: position, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
    harness.run_steps(2);
}

/// Drag the shelf tile `label` over `at`
fn hold(harness: &mut Harness<'_, TextureCraftApp>, tab: usize, label: &str, at: Pos2) {
    harness.state_mut().ui.shelf_tab = tab;
    harness.state_mut().ui.shelf_filter = label.trim_end_matches(".png").into();
    for _ in 0..4 {
        harness.run_steps(8);
        harness.render().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));
    }
    let tile = harness
        .query_all_by_label(label)
        .map(|node| node.rect())
        .filter(|rect| rect.right() < 300.0 && rect.top() > 120.0 && rect.height() > 40.0)
        .min_by(|a, b| a.top().total_cmp(&b.top()).then(a.left().total_cmp(&b.left())))
        .expect("the asset's tile")
        .center();
    harness.hover_at(tile);
    harness.run_steps(2);
    button(harness, tile, true);
    harness.hover_at(tile + egui::vec2(24.0, 0.0));
    harness.run_steps(2);
    harness.hover_at(at);
    harness.run_steps(3);
}

fn row(harness: &Harness<'_, TextureCraftApp>, name: &str) -> Rect {
    let found: Vec<Rect> = harness.query_all_by_label_contains(name).map(|node| node.rect()).filter(|rect| rect.left() > 1100.0).collect();
    eprintln!("{name}: {found:?}");
    *found.iter().max_by(|a, b| a.area().total_cmp(&b.area())).expect("the layer's row")
}

/// The gap between `name`'s row and the next one
fn gap_below(harness: &Harness<'_, TextureCraftApp>, name: &str) -> Pos2 {
    let row = row(harness, name);
    egui::pos2(row.center().x, row.bottom() - 2.0)
}

fn slot(harness: &Harness<'_, TextureCraftApp>, name: &str) -> Pos2 {
    let row = row(harness, name);
    let inside = |node: &egui_kittest::Node<'_>| {
        let label = node.accesskit_node().label().unwrap_or_default().to_lowercase();
        row.contains(node.rect().center()) && node.rect().width() < 60.0 && label.contains("mask")
    };
    let found: Vec<_> = harness.get_all_by(|node| node.label().is_some()).filter(inside).map(|node| (node.accesskit_node().label(), node.rect())).collect();
    eprintln!("row {row:?}, mask parts {found:?}");
    found.first().map_or(egui::pos2(row.left() + 96.0, row.center().y), |(_, rect)| rect.center())
}

fn model(harness: &Harness<'_, TextureCraftApp>) -> Pos2 {
    let app = harness.state();
    let rect = app.viewport_rect;
    let steps = |length: f32| (1..(length / 8.0) as usize).map(|step| step as f32 * 8.0);
    let hits: Vec<Pos2> = steps(rect.height())
        .flat_map(|y| steps(rect.width()).map(move |x| (x, y)))
        .filter(|&(x, y)| app.session.texture_set_at(Vec2::new(x, y), app.session.viewport) == Some(0))
        .map(|(x, y)| rect.min + egui::vec2(x, y))
        .collect();
    hits[hits.len() / 2]
}

#[test]
#[ignore = "renders pictures; set TC_UI_SNAPSHOTS"]
fn texture_between_rows() {
    let mut harness = scene();
    save(&mut harness, "00-idle");
    let at = gap_below(&harness, "Paint 2");
    hold(&mut harness, TEXTURES, "checker.png", at);
    save(&mut harness, "01-texture-line");
    button(&mut harness, at, false);
    save(&mut harness, "02-texture-menu");
    let Some(item) = harness
        .query_all_by_label("Base Color")
        .chain(harness.query_all_by_label("Base color"))
        .min_by(|a, b| a.rect().center().distance(at).total_cmp(&b.rect().center().distance(at)))
    else {
        return;
    };
    let item = item.rect().center();
    harness.hover_at(item);
    save(&mut harness, "03-texture-menu-hover");
    button(&mut harness, item, true);
    button(&mut harness, item, false);
    settle(&mut harness);
    save(&mut harness, "04-texture-result");
}

#[test]
#[ignore = "renders pictures; set TC_UI_SNAPSHOTS"]
fn texture_on_the_empty_mask_slot() {
    let mut harness = scene();
    let at = slot(&harness, "Fill 1");
    hold(&mut harness, TEXTURES, "checker.png", at);
    save(&mut harness, "05-slot-hover");
    button(&mut harness, at, false);
    settle(&mut harness);
    save(&mut harness, "06-slot-result");
}

#[test]
#[ignore = "renders pictures; set TC_UI_SNAPSHOTS"]
fn filter_between_rows() {
    let mut harness = scene();
    let at = gap_below(&harness, "Paint 2");
    hold(&mut harness, FILTERS, "Blur", at);
    save(&mut harness, "07-filter-line");
    button(&mut harness, at, false);
    settle(&mut harness);
    save(&mut harness, "08-filter-result");
}

#[test]
#[ignore = "renders pictures; set TC_UI_SNAPSHOTS"]
fn filter_on_the_model() {
    let mut harness = scene();
    let at = model(&harness);
    hold(&mut harness, FILTERS, "Blur", at);
    save(&mut harness, "09-filter-model-drag");
    button(&mut harness, at, false);
    report(&harness);
    settle(&mut harness);
    save(&mut harness, "10-filter-model-result");
}

#[test]
#[ignore = "renders pictures; set TC_UI_SNAPSHOTS"]
fn smart_mask_on_the_model() {
    let mut harness = scene();
    let at = model(&harness);
    hold(&mut harness, SMART_MASKS, "Edges Worn", at);
    save(&mut harness, "11-smart-mask-model-drag");
    button(&mut harness, at, false);
    report(&harness);
    settle(&mut harness);
    save(&mut harness, "12-smart-mask-model-result");
}

#[test]
#[ignore = "renders pictures; set TC_UI_SNAPSHOTS"]
fn texture_between_rows_as_mask() {
    let mut harness = scene();
    let at = gap_below(&harness, "Paint 2");
    hold(&mut harness, TEXTURES, "checker.png", at);
    button(&mut harness, at, false);
    harness.run_steps(4);
    let Some(item) = harness.query_all_by_label("Mask").map(|node| node.rect().center()).min_by(|a, b| a.distance(at).total_cmp(&b.distance(at))) else {
        return;
    };
    harness.hover_at(item);
    button(&mut harness, item, true);
    button(&mut harness, item, false);
    report(&harness);
    settle(&mut harness);
    save(&mut harness, "13-texture-mask-result");
}
