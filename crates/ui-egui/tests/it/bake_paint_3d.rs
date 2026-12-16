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
    with_mesh(target, LOW)
}

fn with_mesh(target: BakePaintTarget, mesh: &[u8]) -> Harness<'static, TextureCraftApp> {
    let mut s = Session::from_mesh_bytes("low.obj", mesh, 128, "Bake brush").unwrap();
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

#[test]
fn cage_drag_from_another_material_starts_on_the_active_set() {
    let obj = std::str::from_utf8(LOW).unwrap().replace("f 1/1", "usemtl Left\nf 1/1").replace("f 2/5", "usemtl Right\nf 2/5");
    let mut h = with_mesh(BakePaintTarget::Cage, obj.as_bytes());
    let center = h.state().viewport_rect.center();
    let a = center - vec2(45.0, 0.0);
    let b = center + vec2(45.0, 0.0);
    let app = h.state();
    let s = &app.session;
    let active = |at: Pos2| {
        let local = at - app.viewport_rect.min;
        s.texture_set_at(Vec2::new(local.x, local.y), s.viewport) == Some(s.ts())
    };
    assert_ne!(active(a), active(b));
    let (from, to) = if active(a) { (b, a) } else { (a, b) };
    let other = picked(app, from);
    let here = picked(app, to);
    pointer(&mut h, from, Some(true));
    pointer(&mut h, from.lerp(center, 0.5), None);
    assert!(h.state().session.doc.bake_paint.is_empty());
    pointer(&mut h, to, None);
    pointer(&mut h, to, Some(false));
    let s = &h.state().session;
    let map = s.doc.bake_paint.get(&(s.ts(), BakePaintTarget::Cage)).expect("a stroke on the active set");
    assert_eq!(s.doc.bake_paint.len(), 1);
    assert_eq!(map.sample(other), 1.0);
    assert!((map.sample(here) - 0.25).abs() < 0.01);
}

#[test]
fn narrow_cage_stroke_crosses_a_continuous_triangle_edge() {
    let square = b"v -1 -1 0\nv 1 -1 0\nv 1 1 0\nv -1 1 0\nvt 0 0\nvt 1 0\nvt 1 1\nvt 0 1\nf 1/1 2/2 3/3 4/4\n";
    check_narrow_stroke(square);
}

#[test]
fn narrow_cage_stroke_crosses_multiple_triangles_per_pixel() {
    use std::fmt::Write as _;
    let mut strip = String::new();
    const COLUMNS: usize = 512;
    for i in 0..=COLUMNS {
        let u = i as f32 / COLUMNS as f32;
        let x = u * 2.0 - 1.0;
        writeln!(strip, "v {x} -1 0\nv {x} 1 0\nvt {u} 0\nvt {u} 1").unwrap();
    }
    for i in 0..COLUMNS {
        let [a, b, c, d] = [1, 2, 3, 4].map(|j| 2 * i + j);
        writeln!(strip, "f {a}/{a} {c}/{c} {d}/{d} {b}/{b}").unwrap();
    }
    check_narrow_stroke(strip.as_bytes());
}

fn check_narrow_stroke(square: &[u8]) {
    let mut h = with_mesh(BakePaintTarget::Cage, square);
    h.state_mut().session.camera.distance *= 7.0;
    h.state_mut().ui.bake_paint_brush.radius = 0.002;
    h.state_mut().ui.bake_paint_brush.hardness = 1.0;
    let center = h.state().viewport_rect.center();
    let from = center - vec2(12.5, 0.0);
    let to = center + vec2(12.5, 0.0);
    let uv = picked(h.state(), center);
    pointer(&mut h, from, Some(true));
    pointer(&mut h, to, None);
    pointer(&mut h, to, Some(false));
    let s = &h.state().session;
    let map = &s.doc.bake_paint[&(s.ts(), BakePaintTarget::Cage)];
    assert!(map.sample(uv) < 0.5, "a continuous edge must stay painted");
}

#[test]
fn a_straight_drag_uses_the_same_soft_edge_as_the_uv_brush() {
    let mut h = harness(BakePaintTarget::Cage);
    h.state_mut().ui.bake_paint_brush.radius = 0.08;
    h.state_mut().ui.bake_paint_brush.hardness = 0.0;
    let center = h.state().viewport_rect.center();
    let from = center - vec2(65.0, 0.0);
    let to = center - vec2(12.0, 0.0);
    let points = [picked(h.state(), from).to_array(), picked(h.state(), to).to_array()];
    pointer(&mut h, from, Some(true));
    pointer(&mut h, to, None);
    pointer(&mut h, to, Some(false));
    let s = &mut h.state_mut().session;
    let key = (s.ts(), BakePaintTarget::Cage);
    let on_model = s.doc.bake_paint[&key].clone();
    s.undo().unwrap();
    texturecraft_engine::execute(s, "bake.cage.paint", &serde_json::json!({"points": points, "value":0.25, "radius":0.08, "hardness":0.0})).unwrap();
    let expected = &s.doc.bake_paint[&key];
    assert!(on_model.values.iter().zip(&expected.values).all(|(a, b)| (a - b).abs() < 0.001), "extra dabs changed brush hardness");
}

#[test]
fn a_map_preview_paints_the_visible_low_poly_even_if_hidden_in_setup() {
    let mut h = harness(BakePaintTarget::Cage);
    h.state_mut().ui.bake_visualization.project_mesh.shown = false;
    h.state_mut().ui.bake_visualization.map_preview = true;
    h.state_mut().ui.bake_visualization.map_preview_size = texturecraft_engine::core::BakeResolution::R256;
    h.state_mut().ui.dock.focus(texturecraft_ui_egui::docking::Panel::MeshMapSettings);
    h.run_steps(3);
    let at = h.state().viewport_rect.center() - vec2(32.0, 0.0);
    pointer(&mut h, at, Some(true));
    assert!(h.state().session.bake_preview_active());
    pointer(&mut h, at, Some(false));
    assert!(h.state().session.doc.bake_paint.contains_key(&(0, BakePaintTarget::Cage)));
}
