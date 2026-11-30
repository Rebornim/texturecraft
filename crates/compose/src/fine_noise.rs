//! Fine noise: soft round blots of tone, one gradient-noise cell per repeat, toned dark with brighter blots

use texturecraft_geom::glam::Vec2;
use texturecraft_texel::noise;

// One octave of gradient noise matched the target spectrum best: a blurred random tone per cell leaves square plateaus

/// The noise's mean and standard deviation over many seeds, so the tone lands where it should
const NOISE_MEAN: f32 = 0.5;
const NOISE_SPREAD: f32 = 0.1253;

/// The look's mean tone and standard deviation
const MEAN: f32 = 0.318;
const SPREAD: f32 = 0.123;

/// Fine noise at `point` (in cells: one cell per repeat), meeting itself every `period` cells when given
pub(crate) fn value(point: Vec2, seed: u32, period: Option<u32>) -> f32 {
    let noise = noise::tiled_gradient(point.to_array(), period, seed);
    (MEAN + (noise - NOISE_MEAN) / NOISE_SPREAD * SPREAD).clamp(0.0, 1.0)
}
