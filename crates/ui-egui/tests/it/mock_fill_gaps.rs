//! Throwaway: the Fill properties pictures (never merged)

use egui::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;
use texturecraft_engine::core::{LayerId, LayerKind, LinkParam, MaterialLink};
use texturecraft_ui_egui::TextureCraftApp;

use crate::filter_support::click_at;

const SETTLE: usize = 25;

fn png(pixel: impl Fn(u32, u32) -> [u8; 3]) -> Vec<u8> {
    let picture = image::RgbImage::from_fn(128, 128, |x, y| image::Rgb(pixel(x, y)));
    let mut bytes = Vec::new();
    picture.write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png).unwrap();
    bytes
}

/// The app with a fill selected whose Base color, Roughness and Normal read images
fn app(flags: &[&'static str], linked: bool) -> (Harness<'static, TextureCraftApp>, LayerId) {
    let mut session = texturecraft_engine::sample_session(256, 64).unwrap();
    let brick = |x: u32, y: u32| (y % 32 < 3) || ((x + (y / 32 % 2) * 32) % 64 < 3);
    let color = session.import_resource_bytes("brick_color.png", png(|x, y| if brick(x, y) { [176, 168, 156] } else { [168, 78, 52] })).unwrap();
    let rough = session.import_resource_bytes("brick_rough.png", png(|x, y| if brick(x, y) { [230; 3] } else { [140; 3] })).unwrap();
    let normal = session.import_resource_bytes("brick_normal.png", png(|x, y| if brick(x, y) { [110, 150, 235] } else { [128, 128, 255] })).unwrap();
    let height = session.import_resource_bytes("brick_height.png", png(|x, y| if brick(x, y) { [60; 3] } else { [200; 3] })).unwrap();
    let added = texturecraft_engine::execute(&mut session, "layer.add.fill", &json!({})).unwrap();
    let layer = added["layer"].as_u64().unwrap();
    for channel in ["metallic", "height"] {
        let _ = texturecraft_engine::execute(&mut session, "layer.fill.set", &json!({"layer": layer, "channel": channel, "enabled": linked}));
    }
    for (channel, name) in [("baseColor", &color), ("roughness", &rough), ("normal", &normal)] {
        texturecraft_engine::execute(&mut session, "layer.fill.set", &json!({"layer": layer, "channel": channel, "image": name, "enabled": true})).unwrap();
    }
    if linked {
        texturecraft_engine::execute(&mut session, "layer.fill.set", &json!({"layer": layer, "channel": "height", "image": height, "enabled": true})).unwrap();
        texturecraft_engine::execute(&mut session, "layer.fill.set", &json!({"layer": layer, "channel": "metallic", "image": height, "enabled": true}))
            .unwrap();
        let float = |id: &str, label: &str, value: f64| LinkParam {
            id: id.into(),
            label: label.into(),
            group: String::new(),
            value: json!({"t": "float", "v": value}),
            default: json!({"t": "float", "v": value}),
            min: 0.0,
            max: 1.0,
            options: Vec::new(),
        };
        let outputs = [("baseColor", &color), ("roughness", &rough), ("metallic", &height), ("normal", &normal), ("height", &height), ("wearMask", &height)];
        let link = MaterialLink {
            name: "Old brick wall".into(),
            package: String::new(),
            graph: "main".into(),
            params: vec![float("wear", "Wear", 0.35), float("mortar", "Mortar depth", 0.6)],
            presets: Vec::new(),
            inputs: Vec::new(),
            size: 256,
            resolution: None,
            mapping: Default::default(),
            outputs: outputs.iter().map(|(output, image)| ((*output).to_owned(), (*image).clone())).collect(),
        };
        if let Some(LayerKind::Fill(fill)) = session.doc.project.layers.get_mut(&LayerId(layer)).map(|layer| &mut layer.kind) {
            fill.link = Some(Box::new(link));
        }
    }
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 1700.0))
        .with_pixels_per_point(2.0)
        .wgpu()
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.prefs.language = "en".into();
    for flag in flags {
        harness.ctx.data_mut(|data| data.insert_temp(egui::Id::new(*flag), true));
    }
    harness.run_steps(SETTLE);
    click(&mut harness, Role::Tab, "Material");
    (harness, LayerId(layer))
}

/// Clicks the last `role` named `label` (the inner one where a panel repeats a name)
fn click(harness: &mut Harness<'_, TextureCraftApp>, role: Role, label: &str) {
    let at = place(harness, role, label);
    click_at(harness, at);
    harness.run_steps(SETTLE);
}

fn place(harness: &Harness<'_, TextureCraftApp>, role: Role, label: &str) -> egui::Pos2 {
    harness.get_all_by_role_and_label(role, label).last().unwrap_or_else(|| panic!("no {role:?} {label}")).rect().center()
}

fn hover(harness: &mut Harness<'_, TextureCraftApp>, at: egui::Pos2) {
    harness.hover_at(at);
    harness.run_steps(SETTLE);
}

fn right_click(harness: &mut Harness<'_, TextureCraftApp>, pos: egui::Pos2) {
    harness.hover_at(pos);
    harness.run_steps(1);
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Secondary, pressed, modifiers: egui::Modifiers::NONE });
        harness.run_steps(1);
    }
    harness.run_steps(SETTLE);
}

/// The middle of the first slot of a channel
fn slot(harness: &Harness<'_, TextureCraftApp>, label: &str) -> egui::Pos2 {
    harness.get_all_by_role_and_label(Role::ComboBox, label).next().unwrap_or_else(|| panic!("no slot {label}")).rect().center()
}

/// Away from every control of the panel
const REST: egui::Pos2 = egui::pos2(700.0, 30.0);

fn save(harness: &mut Harness<'_, TextureCraftApp>, name: &str) {
    // The orb and the slot pictures arrive from worker threads
    for _ in 0..30 {
        std::thread::sleep(std::time::Duration::from_millis(40));
        harness.run_steps(1);
    }
    let picture = harness.render().unwrap();
    if let Some(directory) = std::env::var_os("TC_UI_SNAPSHOTS") {
        picture.save(std::path::Path::new(&directory).join(format!("{name}.png"))).unwrap();
    }
}

/// Opens the first list showing `value` and rests on `option`
fn open_list(harness: &mut Harness<'_, TextureCraftApp>, value: &str, option: &str) {
    let at = slot(harness, value);
    click_at(harness, at);
    harness.run_steps(SETTLE);
    let at = place(harness, Role::ListBoxOption, option);
    hover(harness, at);
}

/// The reset glyph of the band named `title`
fn band_reset(harness: &Harness<'_, TextureCraftApp>, title: &str) -> egui::Pos2 {
    let band = place(harness, Role::Button, title);
    let resets = harness.get_all_by_role_and_label(Role::Button, "Restore defaults").map(|node| node.rect().center());
    resets.min_by(|a, b| (a.y - band.y).abs().total_cmp(&(b.y - band.y).abs())).unwrap()
}

#[test]
#[ignore = "picture"]
fn before_images() {
    let (mut harness, _) = app(&[], false);
    hover(&mut harness, REST);
    save(&mut harness, "old-images-folded");
    click(&mut harness, Role::Button, "Attributes");
    hover(&mut harness, REST);
    save(&mut harness, "old-images");
}

#[test]
#[ignore = "picture"]
fn before_linked() {
    let (mut harness, _) = app(&[], true);
    hover(&mut harness, REST);
    save(&mut harness, "old-linked");
}

#[test]
#[ignore = "picture"]
fn before_menu() {
    let (mut harness, _) = app(&[], false);
    let at = slot(&harness, "Roughness");
    right_click(&mut harness, at);
    save(&mut harness, "old-menu");
}

#[test]
#[ignore = "picture"]
fn after_images() {
    let (mut harness, _) = app(&[], false);
    hover(&mut harness, REST);
    save(&mut harness, "new-images");
    open_list(&mut harness, "Automatic (sRGB)", "ACEScg");
    save(&mut harness, "new-images-list");
    click(&mut harness, Role::ListBoxOption, "ACEScg");
    hover(&mut harness, REST);
    save(&mut harness, "new-images-picked");
}

#[test]
#[ignore = "picture"]
fn after_images_folded() {
    let (mut harness, _) = app(&["mock-folded"], false);
    hover(&mut harness, REST);
    save(&mut harness, "new-folded");
    for nth in 0..3 {
        let at = harness.get_all_by_role_and_label(Role::Button, "Attributes").nth(nth).unwrap().rect().center();
        click_at(&mut harness, at);
        harness.run_steps(SETTLE);
    }
    hover(&mut harness, REST);
    save(&mut harness, "new-folded-open");
    open_list(&mut harness, "Automatic (sRGB)", "ACEScg");
    save(&mut harness, "new-folded-list");
}

#[test]
#[ignore = "picture"]
fn after_mapping() {
    let (mut harness, _) = app(&[], true);
    hover(&mut harness, REST);
    save(&mut harness, "new-mapping");
    open_list(&mut harness, "None", "wearMask");
    save(&mut harness, "new-mapping-list");
    click(&mut harness, Role::ListBoxOption, "wearMask");
    let reset = band_reset(&harness, "Channels mapping");
    hover(&mut harness, reset);
    harness.run_steps(60);
    save(&mut harness, "new-mapping-reset");
}

#[test]
#[ignore = "picture"]
fn after_mapping_button() {
    let (mut harness, _) = app(&["mock-restore-button"], true);
    open_list(&mut harness, "None", "wearMask");
    click(&mut harness, Role::ListBoxOption, "wearMask");
    hover(&mut harness, REST);
    save(&mut harness, "new-mapping-button");
}

#[test]
#[ignore = "picture"]
fn after_output_spaces() {
    let (mut harness, _) = app(&[], true);
    click(&mut harness, Role::Button, "Color spaces");
    hover(&mut harness, REST);
    save(&mut harness, "new-outputs");
    open_list(&mut harness, "Automatic (sRGB)", "Linear Rec.709");
    save(&mut harness, "new-outputs-list");
}

#[test]
#[ignore = "picture"]
fn after_menus() {
    let (mut harness, _) = app(&[], false);
    let at = slot(&harness, "Roughness");
    right_click(&mut harness, at);
    save(&mut harness, "new-menu-slot");

    let (mut harness, _) = app(&[], true);
    hover(&mut harness, REST);
    save(&mut harness, "new-open");
    let at = place(&harness, Role::Button, "Channels mapping");
    right_click(&mut harness, at);
    let item = place(&harness, Role::Button, "Close all groups");
    hover(&mut harness, item);
    save(&mut harness, "new-menu-group");
    click_at(&mut harness, item);
    harness.run_steps(SETTLE);
    hover(&mut harness, REST);
    save(&mut harness, "new-closed");
}
