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

/// The old layer rows give the blend menu no name: it stands right above the row's opacity field
fn old_blend_menu(h: &mut H) {
    let mut fields: Vec<Rect> = h
        .query_all(egui_kittest::kittest::By::new().predicate(|node| node.label().is_some_and(|label| label.starts_with("Opacity of"))))
        .map(|node| node.rect())
        .collect();
    fields.sort_by(|a, b| a.top().total_cmp(&b.top()));
    println!("opacity fields {fields:?}");
    let Some(field) = fields.first() else { return };
    let at = field.center() - egui::vec2(0.0, 18.0);
    to(h, at);
    for pressed in [true, false] {
        h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        h.run_steps(2);
    }
    settle(h, 10);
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

scene!(file, h, 1760.0, 1100.0, {
    press(&mut h, &["File"], 0);
    // By place: the old build has another control named Open
    to(&mut h, egui::pos2(147.0, 74.0));
    to(&mut h, egui::pos2(148.0, 75.0));
});
scene!(edit, h, 1760.0, 1100.0, {
    press(&mut h, &["Edit"], 0);
    hover(&mut h, &["Settings", "Settings..."], 0);
});
scene!(add_effect, h, 1760.0, 1100.0, {
    press(&mut h, &["Add effect"], 0);
    hover(&mut h, &["Fill"], 0);
});
scene!(add_mask, h, 1760.0, 1100.0, {
    press(&mut h, &["Add mask"], 0);
    hover(&mut h, &["Black"], 0);
});
scene!(visibility, h, 1760.0, 1100.0, {
    press(&mut h, &["Show or hide texture sets"], 0);
    hover(&mut h, &["Hide All"], 0);
});
scene!(descriptions, h, 1760.0, 1100.0, {
    press(&mut h, &["Texture set list settings"], 0);
    hover(&mut h, &["Show All Descriptions"], 0);
});
scene!(sets, h, 1760.0, 1100.0, {
    away(&mut h);
});
scene!(shader_list, h, 1760.0, 1100.0, {
    press(&mut h, &["Main shader"], 0);
});
scene!(blend, h, 1760.0, 1100.0, {
    if all(&h, "Norm").is_empty() {
        old_blend_menu(&mut h);
    } else {
        press(&mut h, &["Norm", "Normal"], 0);
    }
    away(&mut h);
});
scene!(camera, h, 1760.0, 1100.0, {
    press(&mut h, &["Default camera"], 0);
    hover(&mut h, &["Save view as camera"], 0);
});
scene!(view_mode, h, 1760.0, 1100.0, {
    let at = find(&h, &["Default camera"], 0).map(|rect| rect.center().y).unwrap_or(0.0);
    let nth = all(&h, "Material").iter().position(|rect| (rect.center().y - at).abs() < 6.0).unwrap_or(0);
    press(&mut h, &["Material"], nth);
    hover(&mut h, &["Base color"], 0);
});
scene!(buttons, h, 1760.0, 1100.0, {
    away(&mut h);
});
scene!(export_list, h, 1600.0, 1100.0, {
    h.state_mut().ui.windows.export = true;
    settle(&mut h, 12);
    let shown = h.state().ui.export.preset.clone();
    println!("export preset {shown:?}");
    press(&mut h, &[&shown, "Output template", "PBR Metallic Roughness"], 0);
});
scene!(export_size, h, 1600.0, 1100.0, {
    h.state_mut().ui.windows.export = true;
    settle(&mut h, 12);
    press(&mut h, &["Size"], 0);
});
scene!(export_set, h, 1600.0, 1100.0, {
    h.state_mut().ui.windows.export = true;
    h.state_mut().ui.export.page = Some(0);
    let preset = h.state().ui.export.preset.clone();
    let set = h.state_mut().ui.export.sets.entry(0).or_default();
    set.preset = Some(preset);
    set.size = Some(128);
    set.padding = Some(("dilation".into(), 16));
    settle(&mut h, 12);
    press(&mut h, &["Size override"], 0);
});
scene!(templates_tab, h, 1600.0, 1100.0, {
    h.state_mut().ui.windows.export = true;
    h.state_mut().ui.export.tab = 1;
    settle(&mut h, 12);
    away(&mut h);
});
scene!(new_project, h, 1600.0, 1300.0, {
    view(&mut h, "ui.newProject");
    away(&mut h);
});
scene!(new_project_list, h, 1600.0, 1300.0, {
    view(&mut h, "ui.newProject");
    press(&mut h, &["Default (OpenPBR)", "Project template"], 0);
    hover(&mut h, &["PBR - Specular Glossiness (starter_assets)"], 0);
});

fn alpha(h: &mut H) {
    h.state_mut().ui.dock.focus(Panel::Properties);
    settle(h, 4);
    press(h, &["Alpha", "ALPHA"], 0);
    press(h, &["Alpha source", "Round"], 0);
    settle(h, 20);
}
scene!(alpha_open, h, 1600.0, 1000.0, {
    alpha(&mut h);
});
scene!(alpha_scrolled, h, 1600.0, 1000.0, {
    alpha(&mut h);
    if let Some(search) = find(&h, &["Square"], 0) {
        to(&mut h, search.center());
        h.event(Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(0.0, -190.0), modifiers: Modifiers::NONE, phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel });
        settle(&mut h, 20);
    }
});

scene!(display_flyout, h, 1760.0, 1100.0, {
    view(&mut h, "ui.view.display");
    away(&mut h);
});
scene!(bake_menu, h, 1760.0, 1100.0, {
    h.state_mut().ui.mode = texturecraft_ui_egui::state::Mode::Baking;
    settle(&mut h, 12);
    press(&mut h, &["Texture sets to bake"], 0);
    hover(&mut h, &["Uncheck All Texture Sets"], 0);
});
