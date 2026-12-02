//! Fine noise: soft round blots of tone, one gradient-noise cell per repeat, toned dark with brighter blots

use texturecraft_geom::glam::Vec2;

use crate::cloud_octaves::CloudOctaves;

// One octave of gradient noise matched the target spectrum best: a blurred random tone per cell leaves square plateaus

/// One octave at one cycle per cell, unraised: the noise's mean and spread over many seeds, then the look's own
pub(crate) const FINE_NOISE: CloudOctaves =
    CloudOctaves { base_frequency: 1, octaves: 1, persistence: 1.0, gamma: 1.0, raised_mean: 0.5, raised_spread: 0.1253, mean: 0.32, spread: 0.123 };

/// Fine noise at `point` (in cells: one cell per repeat), meeting itself every `period` cells when given
pub(crate) fn value(point: Vec2, seed: u32, period: Option<u32>) -> f32 {
    FINE_NOISE.value(point, seed, period)
}
