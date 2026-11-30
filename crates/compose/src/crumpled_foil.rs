//! Crumpled foil: flat facets each shaded along its own tilt, soft dark folds where they meet, a finer net of faint folds and broad light and shade

use texturecraft_geom::glam::Vec2;
use texturecraft_texel::noise;

use crate::pattern_look::wrap;

/// Facets across one repeat
const FACETS: u32 = 6;

/// The finer folds: this many times as many facets, darkening their middles by this share
const FINE_FACETS: u32 = 2;
const FINE_DARKENING: f32 = 0.15;

/// How far a facet's tone runs across it per cell, at the steepest
const TILT: f32 = 1.5;

/// How far (in cells, past the nearest facet's point) a neighbour's tone carries over a fold
const CARRY: f32 = 0.1;

/// A fold's width in cells on average; each fold is 0.5 to 1.5 times it
const FOLD_WIDTH: f32 = 0.32;
const FINE_FOLD_WIDTH: f32 = 0.4;

/// How much of the tone a fold takes at its middle, from the shallowest fold to the deepest
const FOLD_DEPTH: [f32; 2] = [0.7, 1.0];

/// How much the broad light and shade darkens, at its darkest
const SHADE: f32 = 0.7;

/// How far (in repeats) a broad wave pushes the facets, so their edges bend
const BEND: f32 = 0.06;

/// The raw tone's range over many seeds, then the curve that darkens it and the curved tone's mean and standard deviation, so the tone lands where it should
const RAW_RANGE: [f32; 2] = [-0.4, 1.2];
const CURVE: f32 = 1.4;
const CURVED_MEAN: f32 = 0.2778;
const CURVED_SPREAD: f32 = 0.1467;

/// The look's mean tone and standard deviation
const MEAN: f32 = 0.21;
const SPREAD: f32 = 0.159;

/// Seeds of the separate parts, so none repeats another
const BEND_ACROSS_SALT: u32 = 0x3C6E_F372;
const BEND_DOWN_SALT: u32 = 0xA54F_F53A;
const FINE_SALT: u32 = 0x510E_527F;
const SHADE_SALT: u32 = 0x9B05_688C;

/// Crumpled foil at `point` (in repeats), meeting itself every `period` repeats when given
pub(crate) fn value(point: Vec2, seed: u32, period: Option<u32>) -> f32 {
    let bend = Vec2::new(broad_wave(point, 3, seed ^ BEND_ACROSS_SALT, period), broad_wave(point, 3, seed ^ BEND_DOWN_SALT, period)) - Vec2::splat(0.5);
    let bent = point + bend * BEND;

    let facets = Facets { count: FACETS, fold_width: FOLD_WIDTH, fold_depth: FOLD_DEPTH }.value(bent, seed, period, true);
    let fine = Facets { count: FACETS * FINE_FACETS, fold_width: FINE_FOLD_WIDTH, fold_depth: [1.0, 1.0] }.value(bent, seed ^ FINE_SALT, period, false);
    let shade = 1.0 - SHADE + SHADE * broad_wave(point, 2, seed ^ SHADE_SALT, period);
    let raw = facets * (1.0 - FINE_DARKENING * (1.0 - fine)) * shade;

    let curved = ((raw.clamp(RAW_RANGE[0], RAW_RANGE[1]) - RAW_RANGE[0]) / (RAW_RANGE[1] - RAW_RANGE[0])).powf(CURVE);
    (MEAN + (curved - CURVED_MEAN) / CURVED_SPREAD * SPREAD).clamp(0.0, 1.0)
}

/// A field of facets around jittered lattice points, with folds along the edges between them
struct Facets {
    /// Facets across one repeat
    count: u32,
    fold_width: f32,
    fold_depth: [f32; 2],
}

/// What a facet near the point being drawn gives it
#[derive(Clone, Copy)]
struct Near {
    distance: f32,
    tone: f32,
    depth: f32,
    width: f32,
}

impl Facets {
    /// The facets' tone at `point` (in repeats) darkened by their folds, or only the folds' darkening (1 away from any fold) when not `shaded`
    fn value(&self, point: Vec2, seed: u32, period: Option<u32>, shaded: bool) -> f32 {
        let lattice_period = period.map(|repeats| repeats.saturating_mul(self.count));
        let point = point * self.count as f32;
        let (column, row) = (point.x.floor() as i32, point.y.floor() as i32);

        let mut near = [Near { distance: f32::MAX, tone: 0.0, depth: 0.0, width: 0.0 }; 9];
        for (index, slot) in near.iter_mut().enumerate() {
            let (lattice_column, lattice_row) = (column.wrapping_add(index as i32 % 3 - 1), row.wrapping_add(index as i32 / 3 - 1));
            let (cell_column, cell_row) = (wrap(lattice_column, lattice_period), wrap(lattice_row, lattice_period));
            let random = |salt: i32| noise::cell_hash(cell_column, cell_row, salt, seed);
            let offset = point - Vec2::new(lattice_column as f32 + random(0), lattice_row as f32 + random(1));
            let tilt = Vec2::new(random(3), random(4)) * (2.0 * TILT) - Vec2::splat(TILT);
            *slot = Near { distance: offset.length(), tone: random(2) + tilt.dot(offset), depth: random(5), width: random(6) };
        }

        // The two nearest facets: the fold between them is where they are equally near
        let (mut first, mut second) = (0, 1);
        if near[second].distance < near[first].distance {
            std::mem::swap(&mut first, &mut second);
        }
        for index in 2..near.len() {
            if near[index].distance < near[first].distance {
                second = first;
                first = index;
            } else if near[index].distance < near[second].distance {
                second = index;
            }
        }
        let (nearest, next) = (near[first], near[second]);

        let width = self.fold_width * (0.5 + 0.5 * (nearest.width + next.width));
        let across = ((next.distance - nearest.distance) / width).min(1.0);
        let across = across * across * (3.0 - 2.0 * across);
        let depth = self.fold_depth[0] + (self.fold_depth[1] - self.fold_depth[0]) * 0.5 * (nearest.depth + next.depth);
        let fold = 1.0 - depth * (1.0 - across);
        if !shaded {
            return fold;
        }

        // Each facet's tone, the nearest's most, carried a little over the fold so the facets don't meet at a step
        let (mut tone, mut weight) = (0.0, 0.0);
        for facet in &near {
            let carry = (-(facet.distance - nearest.distance) / CARRY).exp();
            tone += carry * facet.tone;
            weight += carry;
        }
        tone / weight * fold
    }
}

/// A smooth random wave of `cycles` and twice as many cycles per repeat, about 0..1
fn broad_wave(point: Vec2, cycles: u32, seed: u32, period: Option<u32>) -> f32 {
    0.6 * smooth_values(point, cycles, seed, period) + 0.4 * smooth_values(point, cycles * 2, seed.wrapping_add(1), period)
}

/// Random values at `cycles` lattice points per repeat, blended smoothly between them
fn smooth_values(point: Vec2, cycles: u32, seed: u32, period: Option<u32>) -> f32 {
    let lattice_period = period.map(|repeats| repeats.saturating_mul(cycles));
    let point = point * cycles as f32 - Vec2::splat(0.5);
    let (column, row) = (point.x.floor() as i32, point.y.floor() as i32);
    let ease = |share: f32| share * share * (3.0 - 2.0 * share);
    let (across, down) = (ease(point.x - column as f32), ease(point.y - row as f32));
    let corner = |step_across: i32, step_down: i32| {
        noise::cell_hash(wrap(column.wrapping_add(step_across), lattice_period), wrap(row.wrapping_add(step_down), lattice_period), 0, seed)
    };
    let top = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * across;
    let bottom = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * across;
    top + (bottom - top) * down
}
