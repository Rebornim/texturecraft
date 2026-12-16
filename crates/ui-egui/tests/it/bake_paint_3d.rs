//! Brush input on two adjacent low-poly faces with a wide gap between their UV islands

use egui::{Event, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::Harness;
use texturecraft_engine::{Session, core::BakePaintTarget, geom::glam::Vec2};
use texturecraft_ui_egui::{TextureCraftApp, state::Mode};

const LOW: &[u8] = b"v -1 -1 0
v 0 -1 0
v 1 -1 0
v -1 1 0
v 0 1 0
v 1 1 0
vt 0 0
vt 0.3 0
vt 0.3 1
vt 0 1
vt 0.7 0
vt 1 0
vt 1 1
vt 0.7 1
f 1/1 2/2 5/3 4/4
f 2/5 3/6 6/7 5/8
";

fn harness(target: BakePaintTarget) -> Harness<'static, TextureCraftApp> {
    let mut s = Session::from_mesh_bytes("low.obj", LOW, 128, "Bake brush").unwrap();
    s.camera.yaw = 0.0;
    s.camera.pitch = 0.0;
    s.add_high_poly_bytes("high.obj", LOW.to_vec()).unwrap();
    let mut h = Harness::builder()
        .with_size(vec2(1800.0, 1200.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, s));
    let ui = &mut h.state_mut().ui;
    ui.mode = Mode::Baking;
    ui.bake_visualization.map_preview = false;
    ui.bake_paint_brush.on = true;
    ui.bake_paint_brush.target = target;
    ui.bake_paint_brush.value = 0.25;
    h.run_steps(4);
    assert!(h.state().ui.bake_paint_brush.on);
    h
}

fn pointer(h: &mut Harness<'_, TextureCraftApp>, pos: Pos2, pressed: Option<bool>) {
    let events = &mut h.input_mut().events;
    events.push(Event::PointerMoved(pos));
    if let Some(pressed) = pressed {
        events.push(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
    }
    h.step();
}

fn picked(app: &TextureCraftApp, pos: Pos2) -> Vec2 {
    let at = pos - app.viewport_rect.min;
    app.session.pick(Vec2::new(at.x, at.y), app.session.viewport).unwrap().uv
}

#[test]
fn cage_drag_crosses_the_model_without_painting_between_uv_islands() {
    let mut h = harness(BakePaintTarget::Cage);
    let center = h.state().viewport_rect.center();
    let from = center - vec2(50.0, 0.0);
    let to = center + vec2(50.0, 0.0);
    let left = picked(h.state(), from);
    let right = picked(h.state(), to);
    assert!(left.distance(right) > 0.4);
    pointer(&mut h, from, Some(true));
    pointer(&mut h, center - vec2(15.0, 0.0), None);
    pointer(&mut h, center + vec2(15.0, 0.0), None);
    pointer(&mut h, to, Some(false));

    let s = &mut h.state_mut().session;
    let key = (s.ts(), BakePaintTarget::Cage);
    let map = s.doc.bake_paint.get(&key).expect("a 3D cage stroke");
    assert!((map.sample(left) - 0.25).abs() < 0.01);
    assert!((map.sample(right) - 0.25).abs() < 0.01);
    assert_eq!(map.sample(left.lerp(right, 0.5)), 1.0);
    let loaded = Session::from_project_bytes(&s.to_project_bytes().unwrap()).unwrap();
    assert_eq!(loaded.doc.bake_paint[&key].values, map.values);
    s.undo().unwrap();
    assert!(!s.doc.bake_paint.contains_key(&key));
}

#[test]
fn skew_click_hits_the_low_poly_only_while_visible_and_starts_a_new_undo_step() {
    let mut h = harness(BakePaintTarget::Skew);
    let center = h.state().viewport_rect.center();
    let a = center - vec2(32.0, 0.0);
    let b = center + vec2(32.0, 0.0);
    let uv = picked(h.state(), a);
    let other = picked(h.state(), b);
    h.state_mut().ui.bake_visualization.project_mesh.shown = false;
    pointer(&mut h, a, Some(true));
    pointer(&mut h, a, Some(false));
    assert!(h.state().session.doc.bake_paint.is_empty());
    h.state_mut().ui.bake_visualization.project_mesh.shown = true;
    for at in [a, b] {
        pointer(&mut h, at, Some(true));
        pointer(&mut h, at, Some(false));
    }
    let s = &mut h.state_mut().session;
    let key = (s.ts(), BakePaintTarget::Skew);
    let map = s.doc.bake_paint.get(&key).expect("a 3D skew dab");
    assert!((map.sample(other) - 0.25).abs() < 0.01);
    s.undo().unwrap();
    assert_eq!(s.doc.bake_paint[&key].sample(other), 0.0);
    assert!((s.doc.bake_paint[&key].sample(uv) - 0.25).abs() < 0.01);
}
