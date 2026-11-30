//! Patterns drawn with a look (see [`PatternLook`]): seamless at every whole-number scale, with their kind's own controls

use texturecraft_core::{PatternLook, ProceduralKind};
use texturecraft_geom::glam::Vec2;
use texturecraft_texel::noise;

use crate::clouds;

/// How far Disorder 1 pushes a point, in repeats of the pattern
const DISORDER_REACH: f32 = 0.05;

/// The value of `kind` drawn with `look` at `point` of its plane (in repeats), meeting itself every `period` repeats when given
pub(crate) fn value(kind: ProceduralKind, look: &PatternLook, point: Vec2, seed: u32, period: Option<u32>) -> f32 {
    match *look {
        PatternLook::Clouds { disorder } => clouds::value(kind, disordered(point, disorder, seed, period), seed, period),
    }
}

/// `point` pushed up to `disorder` × [`DISORDER_REACH`] by a wave of one cycle per repeat, so the pattern still tiles
fn disordered(point: Vec2, disorder: f32, seed: u32, period: Option<u32>) -> Vec2 {
    if disorder <= 0.0 {
        return point;
    }

    // Two independent waves, one per axis
    const ACROSS_SALT: u32 = 0x6A09_E667;
    const DOWN_SALT: u32 = 0xBB67_AE85;
    let wave = |salt: u32| noise::tiled_gradient(point.to_array(), period, seed ^ salt) * 2.0 - 1.0;
    point + Vec2::new(wave(ACROSS_SALT), wave(DOWN_SALT)) * disorder * DISORDER_REACH
}
