//! A library alpha renders at the side its Resolution picks (`tool.brush {alphaResolution}`): a
//! fixed side finer than the stamp keeps a big stamp's edges sharp on the CPU

use serde_json::{Value, json};
use texturecraft_engine::core::Channel;
use texturecraft_engine::geom::glam::Vec2;
use texturecraft_engine::geom::primitives;
use texturecraft_engine::{Session, execute};

const SET: u32 = 1024;

fn session() -> Session {
    let mut s = Session::new_project("t", primitives::sphere(1.0, 48, 24), "builtin:sphere", None, SET).unwrap();
    s.viewport = Vec2::new(400.0, 400.0);
    s.camera.yaw = 0.0;
    s.camera.pitch = 0.0;
    s.update();
    s
}

fn base_colour(s: &Session) -> Vec<f32> {
    (0..SET * SET).map(|i| s.caches[0].composite.value(Channel::BaseColor, i % SET, i / SET)[0]).collect()
}

/// Texels a big ring stamp painted part way: the edges a coarse tip blurs
fn partly_painted(resolution: Value) -> usize {
    let mut s = session();
    let before = base_colour(&s);
    s.tool.values.insert(Channel::BaseColor, [0.0, 0.0, 0.0]);
    execute(&mut s, "tool.brush", &json!({"alpha": {"library": "ring"}, "size": 60, "hardness": 100, "alphaResolution": resolution})).unwrap();
    execute(&mut s, "tool.stroke", &json!({"points": [[200, 200], [201, 200]]})).unwrap();
    s.update();

    let change: Vec<f32> = base_colour(&s).iter().zip(&before).map(|(after, before)| (after - before).abs()).collect();
    let full = change.iter().copied().fold(0.0, f32::max);
    assert!(full > 0.3, "the stroke painted: {full}");
    change.iter().filter(|c| **c > 0.05 * full && **c < 0.95 * full).count()
}

#[test]
fn custom_side_sharpens_large_stamps() {
    let coarse = partly_painted(json!({"custom": {"factor": -3}}));
    let fine = partly_painted(json!("textureSet"));
    assert!(fine < coarse, "the texture set's side leaves fewer blurred edge texels: {fine} vs {coarse}");
}

#[test]
fn alpha_resolution_round_trips_and_refuses_unknown_modes() {
    let mut s = session();
    execute(&mut s, "tool.brush", &json!({"alphaResolution": {"custom": {"factor": 99}}})).unwrap();
    let state = execute(&mut s, "tool.brush", &json!({})).unwrap();
    assert_eq!(state["alphaResolution"], json!({"custom": {"factor": 1}}), "the factor is clamped to ×2");
    assert!(execute(&mut s, "tool.brush", &json!({"alphaResolution": "huge"})).is_err());
}
