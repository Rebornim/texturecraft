//! Throwaway: the menu, dropdown and picker pictures, the same screens in every build (never merged)

use egui::{Event, Modifiers, PointerButton, Pos2, Rect, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::docking::Panel;

type H = Harness<'static, TextureCraftApp>;

fn app(width: f32, height: f32) -> H {
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut h = Harness::builder()
        .with_size(egui::vec2(width, height))
        .with_pixels_per_point(2.0)
        .wgpu()
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    h.state_mut().ui.prefs.language = "en".into();
    h.state_mut().ui.prefs.brightness = match std::env::var("TC_SHOT_THEME").as_deref() {
        Ok("dark") => texturecraft_ui_egui::theme::Brightness::Dark,
        Ok("light") => texturecraft_ui_egui::theme::Brightness::Light,
        _ => texturecraft_ui_egui::theme::Brightness::MediumDark,
    };
    h.run_steps(8);
    h
}

fn settle(h: &mut H, steps: usize) {
    for _ in 0..steps {
        std::thread::sleep(std::time::Duration::from_millis(30));
        h.run_steps(1);
    }
}

fn save(h: &mut H, name: &str) {
    settle(h, 30);
    let picture = h.render().unwrap();
    if let Some(dir) = std::env::var_os("TC_UI_SNAPSHOTS") {
        picture.save(std::path::Path::new(&dir).join(format!("{name}.png"))).unwrap();
    }
}

/// Every control whose name or value is `name`, top to bottom then left to right
fn all(h: &H, name: &str) -> Vec<Rect> {
    let mut found: Vec<Rect> = h
        .query_all(egui_kittest::kittest::By::new().predicate(|node| node.role() != Role::Window))
        .filter(|node| {
            let node = node.accesskit_node();
            node.label().as_deref() == Some(name) || node.value().as_deref() == Some(name)
        })
        .filter(|node| node.accesskit_node().bounding_box().is_some())
        .map(|node| node.rect())
        .filter(|rect| rect.is_positive())
        .collect();
    found.sort_by(|a, b| (a.top(), a.left()).partial_cmp(&(b.top(), b.left())).unwrap());
    found
}

/// The first of `names` the screen has, its `nth` one; with none, the log lists what there is
fn find(h: &H, names: &[&str], nth: usize) -> Option<Rect> {
    for name in names {
        let found = all(h, name);
        if !found.is_empty() {
            return Some(found[nth.min(found.len() - 1)]);
        }
    }
    let mut seen = Vec::new();
    for node in h.query_all(egui_kittest::kittest::By::new().predicate(|node| !matches!(node.role(), Role::Label))) {
        let rect = node.accesskit_node().bounding_box();
        let node = node.accesskit_node();
        if node.label().is_some() || node.value().is_some() {
            seen.push(format!("{:?} {:?}={:?} {:?}", node.role(), node.label(), node.value(), rect));
        }
    }
    println!("MISSING {names:?}\n{}", seen.join("\n"));
    None
}

fn to(h: &mut H, at: Pos2) {
    h.event(Event::PointerMoved(at));
    settle(h, 3);
}

fn press(h: &mut H, names: &[&str], nth: usize) -> Option<Rect> {
    let rect = find(h, names, nth)?;
    let at = rect.center();
    to(h, at);
    for pressed in [true, false] {
        h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        h.run_steps(2);
    }
    settle(h, 10);
    Some(rect)
}

fn hover(h: &mut H, names: &[&str], nth: usize) {
    if let Some(rect) = find(h, names, nth) {
        to(h, rect.center() + egui::vec2(3.0, 0.0));
        to(h, rect.center());
    }
}

/// Pointer out of the way, over the model
fn away(h: &mut H) {
    to(h, egui::pos2(900.0, 1300.0));
}

fn view(h: &mut H, id: &str) {
    let ctx = h.ctx.clone();
    texturecraft_ui_egui::menus::invoke(h.state_mut(), &ctx, id);
    settle(h, 8);
}

macro_rules! scene {
    ($name:ident, $h:ident, $w:expr, $t:expr, $body:block) => {
        #[test]
        #[ignore = "picture"]
        fn $name() {
            let mut $h = app($w, $t);
            $body
            save(&mut $h, stringify!($name));
        }
    };
}


scene!(bake_menu, h, 1760.0, 1100.0, {
    h.state_mut().ui.mode = texturecraft_ui_egui::state::Mode::Baking;
    settle(&mut h, 8);
    press(&mut h, &["Texture sets to bake"], 0);
    hover(&mut h, &["Uncheck All Texture Sets"], 0);
});
scene!(drop_question, h, 1600.0, 1100.0, {
    use serde_json::json;
    use texturecraft_engine::core::Channel;
    use texturecraft_engine::formats::{Dest, SourceRef};
    let library = std::env::temp_dir().join("n3r-shots-templates");
    let _ = std::fs::create_dir_all(&library);
    h.state_mut().session.load_export_presets(library);
    let base = texturecraft_engine::formats::builtin_preset("Unreal Engine (Packed)").unwrap();
    let mine = texturecraft_engine::formats::ExportPreset { name: "Mine".into(), ..base };
    h.state_mut().run("export.preset.save", json!({ "preset": mine })).unwrap();
    h.state_mut().ui.windows.export = true;
    h.state_mut().ui.export.tab = 1;
    h.state_mut().ui.export.preset = "Mine".into();
    settle(&mut h, 12);
    let ctx = h.ctx.clone();
    let source = SourceRef::Channel { channel: Channel::BaseColor, component: 0 };
    let params = json!({"output": 0, "channel": serde_json::to_value(Dest::G).unwrap(), "source": serde_json::to_value(&source).unwrap()});
    println!("drop {:?}", texturecraft_ui_egui::control::handle(h.state_mut(), &ctx, "ui.export.drop", &params));
    settle(&mut h, 8);
});
scene!(thumb_size, h, 1760.0, 1100.0, {
    press(&mut h, &["Thumbnail size"], 0);
});
scene!(display_flyout, h, 1760.0, 1100.0, {
    view(&mut h, "ui.view.display");
    away(&mut h);
});
scene!(layer_menu, h, 1760.0, 1000.0, {
    if let Some(rect) = find(&h, &["Layer 2"], 0) {
        let at = rect.center();
        to(&mut h, at);
        for pressed in [true, false] {
            h.event(Event::PointerButton { pos: at, button: PointerButton::Secondary, pressed, modifiers: Modifiers::NONE });
            h.run_steps(2);
        }
        settle(&mut h, 10);
    }
});
