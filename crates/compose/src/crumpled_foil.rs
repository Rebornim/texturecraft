//! Crumpled foil: crushed flat facets at seven sizes, from a few large plates down to a grain of a few texels, each a tilted plane
//! that meets its neighbours in a sharp crease, the finest grain stronger in some patches than in others

use texturecraft_geom::glam::Vec2;
use texturecraft_texel::noise;

use crate::organic::smoothstep;
use crate::pattern_look::{lattice_cell, lattice_feature};

/// The facet sizes: cells per repeat, weight, how steeply a facet tilts, and how deep a dark line runs along its creases
const LAYERS: [(u32, f32, f32, f32); 7] =
    [(12, 0.15, 0.5, 0.0), (24, 0.6, 0.7, 0.3), (48, 1.0, 0.8, 0.3), (96, 1.0, 0.8, 0.0), (192, 0.9, 0.5, 0.0), (384, 1.0, 0.4, 0.0), (768, 2.2, 0.3, 0.0)];
const LAYER_SALTS: [u32; 7] = [0x68E3_1DA4, 0xB529_7A4D, 0x1B56_C4E9, 0x7FEB_352D, 0x846C_A68B, 0xE654_6B64, 0x2C1B_3C6D];

/// The facet sizes from this one on are the grain, scaled about the middle grey by the grain wave
const GRAIN_FROM: usize = 4;

/// The grain comes and goes with a wave of GRAIN_CELLS per repeat: never below GRAIN_FLOOR, fully there above GRAIN_RANGE's end
const GRAIN_CELLS: u32 = 10;
const GRAIN_FLOOR: f32 = 0.25;
const GRAIN_RANGE: [f32; 2] = [0.35, 0.65];
const GRAIN_SALT: u32 = 0x5BE0_CD19;

/// How fast a crease's dark line fades with the distance between the nearest two facet points (cells)
const CREASE_WIDTH: f32 = 0.06;

/// How far (in repeats) a wave of WARP_CELLS per repeat bends every facet edge, and how far one of FINE_WARP_CELLS bends them again
const WARP_CELLS: u32 = 6;
const WARP: f32 = 0.02;
const FINE_WARP_CELLS: u32 = 40;
const FINE_WARP: f32 = 0.004;
const WARP_SALTS: [u32; 4] = [0x3C6E_F372, 0xA54F_F53A, 0x510E_527F, 0x9B05_688C];

/// A facet's tilt direction: the fractions of its random value times these, spread over -1..1
const TILT_ACROSS: f32 = 97.0;
const TILT_DOWN: f32 = 61.0;

/// The tone: the facet sum's spread over many seeds (percentiles 0, 1, 3, 5, 10 … 90, 95, 97, 99, 100) drawn onto the reference foil's tones at the same percentiles
const RAW_KNOTS: [f32; 17] =
    [-0.08478, 0.22121, 0.27575, 0.30413, 0.34657, 0.39661, 0.4321, 0.46214, 0.49022, 0.51813, 0.54812, 0.5834, 0.63309, 0.67526, 0.70326, 0.75746, 1.03737];
const TONE_KNOTS: [f32; 17] = [0.0, 0.0941, 0.1765, 0.2275, 0.3059, 0.4118, 0.4902, 0.5608, 0.6275, 0.698, 0.7725, 0.8431, 0.898, 0.9255, 0.9412, 0.9725, 1.0];

/// Crumpled foil at `point` (in repeats), meeting itself every `period` repeats when given
pub(crate) fn value(point: Vec2, seed: u32, period: Option<u32>) -> f32 {
    let bend = |cells: u32, across: u32, down: u32| Vec2::new(wave(point, cells, seed ^ across, period), wave(point, cells, seed ^ down, period)) - 0.5;
    let bent = point + bend(WARP_CELLS, WARP_SALTS[0], WARP_SALTS[1]) * WARP;
    let bent = bent + bend(FINE_WARP_CELLS, WARP_SALTS[2], WARP_SALTS[3]) * FINE_WARP;
    let grain = GRAIN_FLOOR + (1.0 - GRAIN_FLOOR) * smoothstep(GRAIN_RANGE[0], GRAIN_RANGE[1], wave(point, GRAIN_CELLS, seed ^ GRAIN_SALT, period));

    let mut sum = 0.0;
    let mut weights = 0.0;
    for (index, (cells, weight, tilt, crease)) in LAYERS.into_iter().enumerate() {
        let facet = Facet::nearest(bent, cells, seed ^ LAYER_SALTS[index], period);
        let slope = Vec2::new(fraction(facet.random * TILT_ACROSS), fraction(facet.random * TILT_DOWN)) * 2.0 - 1.0;
        let mut height = facet.random + tilt * slope.dot(facet.offset);
        if crease > 0.0 {
            height -= crease * (-(facet.second - facet.first) / CREASE_WIDTH).exp();
        }
        sum += weight * if index >= GRAIN_FROM { (height - 0.5) * grain + 0.5 } else { height };
        weights += weight;
    }
    tone(sum / weights)
}

/// The facet point nearest a point: its distance, the second nearest point's distance, its random value and the offset to it (cells)
struct Facet {
    first: f32,
    second: f32,
    random: f32,
    offset: Vec2,
}

impl Facet {
    /// The nearest of the jittered points of `cells` per repeat to `point` (in repeats)
    fn nearest(point: Vec2, cells: u32, seed: u32, period: Option<u32>) -> Facet {
        let lattice_period = period.map(|repeats| repeats.saturating_mul(cells));
        let (column, across_cell) = lattice_cell(point.x * cells as f32);
        let (row, down_cell) = lattice_cell(point.y * cells as f32);
        let (mut first, mut second) = (f32::MAX, f32::MAX);
        let (mut random, mut offset) = (0.0, Vec2::ZERO);
        for down in -1..=1 {
            for across in -1..=1 {
                let [x, y, id] = lattice_feature([column.wrapping_add(across), row.wrapping_add(down)], seed, [lattice_period, lattice_period], 0);
                let to = Vec2::new(across as f32 + 0.5 + (x - 0.5) - across_cell, down as f32 + 0.5 + (y - 0.5) - down_cell);
                let squared = to.x * to.x + to.y * to.y;
                if squared < first {
                    second = first;
                    (first, random, offset) = (squared, id, to);
                } else {
                    second = second.min(squared);
                }
            }
        }
        Facet { first: first.max(0.0).sqrt(), second: second.max(0.0).sqrt(), random, offset }
    }
}

/// `value` less its floor
fn fraction(value: f32) -> f32 {
    value - value.floor()
}

/// The facet sum drawn through the tone knots
fn tone(raw: f32) -> f32 {
    let mut tone = TONE_KNOTS[0];
    for index in 0..RAW_KNOTS.len() - 1 {
        let along = ((raw - RAW_KNOTS[index]) / (RAW_KNOTS[index + 1] - RAW_KNOTS[index])).clamp(0.0, 1.0);
        tone += along * (TONE_KNOTS[index + 1] - TONE_KNOTS[index]);
    }
    tone.clamp(0.0, 1.0)
}

/// Gradient noise of `cells` per repeat at `point` (in repeats), about 0..1
fn wave(point: Vec2, cells: u32, seed: u32, period: Option<u32>) -> f32 {
    noise::tiled_gradient((point * cells as f32).to_array(), period.map(|repeats| repeats.saturating_mul(cells)), seed)
}
