//! Clouds, Soft clouds and Dark clouds: fractal gradient noise that tiles, each summed and toned to its own look

use texturecraft_core::ProceduralKind;
use texturecraft_geom::glam::Vec2;

use crate::cloud_octaves::CloudOctaves;

// The octave and tone settings were fitted to each look's target spectrum (energy per octave band) and tone percentiles

/// Clouds: fine grain over octaves of nearly equal strength, with dark troughs
const CLOUDS: CloudOctaves =
    CloudOctaves { base_frequency: 6, octaves: 6, persistence: 0.95, gamma: 0.4, raised_mean: 0.7569, raised_spread: 0.0314, mean: 0.634, spread: 0.115 };

/// Soft clouds: broad bright billows with little fine detail
const SOFT_CLOUDS: CloudOctaves =
    CloudOctaves { base_frequency: 5, octaves: 6, persistence: 0.6, gamma: 0.55, raised_mean: 0.6815, raised_spread: 0.0502, mean: 0.688, spread: 0.118 };

/// Dark clouds: a dark ground with bright flecks
const DARK_CLOUDS: CloudOctaves =
    CloudOctaves { base_frequency: 5, octaves: 7, persistence: 0.7, gamma: 2.8, raised_mean: 0.1484, raised_spread: 0.0473, mean: 0.417, spread: 0.135 };

/// The Clouds family member `kind` at `point` (in repeats), meeting itself every `period` repeats when given
pub(crate) fn value(kind: ProceduralKind, point: Vec2, seed: u32, period: Option<u32>) -> f32 {
    octaves(kind).value(point, seed, period)
}

/// The octaves and tone of the Clouds family member `kind`
pub(crate) fn octaves(kind: ProceduralKind) -> &'static CloudOctaves {
    match kind {
        ProceduralKind::SoftClouds => &SOFT_CLOUDS,
        ProceduralKind::DarkClouds => &DARK_CLOUDS,
        _ => &CLOUDS,
    }
}
