//! Skin pores and Moss: scattered blobs of their own size and tone on a jittered lattice, over layers of tiling gradient noise, so both still tile

use texturecraft_geom::glam::Vec2;
use texturecraft_texel::noise;

use crate::pattern_look::{lattice_cell, lattice_feature};

/// The seed step between noise layers, so their lattices don't line up
const LAYER_SEED_STRIDE: u32 = 31;

/// The seed offsets of a warp's two waves and of fine grain, so they don't repeat the noise they sit on
const WARP_ACROSS_SALT: u32 = 1001;
const WARP_DOWN_SALT: u32 = 2002;
const GRAIN_SALT: u32 = 9001;

/// How far a blob's point strays from its cell's middle, 0 (a grid) to 1 (anywhere in the cell)
const BLOB_JITTER: f32 = 0.8;

/// A cell feature's third random value read three more ways: whether the cell has a blob, how large it is, and its tone
const PRESENCE_SPREAD: f32 = 7.0;
const SIZE_SPREAD: f32 = 13.0;
const TONE_SPREAD: f32 = 29.0;

/// Gradient noise at `frequency` cells per repeat (`squash` times as many down), meeting itself every `period` repeats when given
fn layer(point: Vec2, frequency: u32, squash: u32, period: Option<u32>, seed: u32) -> f32 {
    let (across, down) = (frequency, frequency.saturating_mul(squash));
    let periods = [period.map(|repeats| repeats.saturating_mul(across)), period.map(|repeats| repeats.saturating_mul(down))];
    noise::tiled_gradient_by_axis([point.x * across as f32, point.y * down as f32], periods, seed)
}

/// `octaves` noise layers from `frequency` on, each twice as fine and `roughness` as strong as the last, around mid grey
fn layers(point: Vec2, period: Option<u32>, seed: u32, octaves: u32, frequency: u32, roughness: f32, squash: u32) -> f32 {
    let (mut sum, mut amplitude, mut total) = (0.0, 1.0, 0.0);
    for octave in 0..octaves {
        let octave_seed = seed.wrapping_add(octave.wrapping_mul(LAYER_SEED_STRIDE));
        sum += amplitude * (layer(point, frequency << octave, squash, period, octave_seed) - 0.5);
        total += amplitude;
        amplitude *= roughness;
    }

    sum / total + 0.5
}

/// How far fine grain is moved off its lattice, in cells of its first layer: gradient noise is mid grey on its lattice points, so a grid of samples landing on them (a whole number of texels per cell) would see no grain
const GRAIN_SHIFT: f32 = 0.25;

/// Fine grain: noise layers from `frequency` on, a little rougher than [`layers`]
fn grain(point: Vec2, period: Option<u32>, seed: u32, frequency: u32, octaves: u32) -> f32 {
    const ROUGHNESS: f32 = 0.6;
    let shifted = point + Vec2::splat(GRAIN_SHIFT / frequency as f32);
    layers(shifted, period, seed.wrapping_add(GRAIN_SALT), octaves, frequency, ROUGHNESS, 1)
}

/// One blob as [`blobs`] hands it to its profile
struct Blob {
    /// The distance from the blob's middle over its radius, nudged by the ragged edge
    reach: f32,
    /// The blob's own tone, 0..1
    tone: f32,
    /// The blob's radius, in cells
    radius: f32,
    /// How far the blob's middle lies below the point (cells): positive when the point is above it
    above: f32,
}

/// The sizes of a layer of blobs, in cells, and how their size is spread between the two
#[derive(Clone, Copy)]
struct BlobSizes {
    smallest: f32,
    largest: f32,
    /// The power on a cell's random size: above 1, most blobs stay small
    skew: f32,
}

/// The brightest of the nine nearby cells' blobs at `point` (in repeats) on `lattice` (cells per repeat, and the repeats after which the pattern meets itself), each cell holding one with chance `density`; `ragged` nudges every blob's reach so its outline tears
fn blobs(point: Vec2, lattice: (u32, Option<u32>), seed: u32, density: f32, sizes: BlobSizes, ragged: f32, profile: impl Fn(&Blob) -> f32) -> f32 {
    let (frequency, period) = lattice;
    let at = point * frequency as f32;
    let ((ix, fx), (iy, fy)) = (lattice_cell(at.x), lattice_cell(at.y));
    let lattice_period = period.map(|repeats| repeats.saturating_mul(frequency));

    let mut brightest: f32 = 0.0;
    for dy in -1..=1 {
        for dx in -1..=1 {
            let [a, b, c] = lattice_feature([ix.wrapping_add(dx), iy.wrapping_add(dy)], seed, [lattice_period, lattice_period], 0);
            if (c * PRESENCE_SPREAD).fract() >= density {
                continue;
            }

            let offset_x = dx as f32 + 0.5 + (a - 0.5) * BLOB_JITTER - fx;
            let offset_y = dy as f32 + 0.5 + (b - 0.5) * BLOB_JITTER - fy;
            let radius = sizes.smallest + (sizes.largest - sizes.smallest) * (c * SIZE_SPREAD).fract().powf(sizes.skew);
            let reach = (offset_x * offset_x + offset_y * offset_y).sqrt() / radius + ragged;
            brightest = brightest.max(profile(&Blob { reach, tone: (c * TONE_SPREAD).fract(), radius, above: offset_y }));
        }
    }

    brightest
}

/// The distances to the nearest and second nearest point of a jittered lattice at `point` (in cells), meeting itself every `period` cells when given
fn nearest_two(point: Vec2, period: Option<u32>, seed: u32) -> (f32, f32) {
    const JITTER: f32 = 0.9;
    let ((ix, fx), (iy, fy)) = (lattice_cell(point.x), lattice_cell(point.y));

    let (mut first, mut second) = (f32::MAX, f32::MAX);
    for dy in -1..=1 {
        for dx in -1..=1 {
            let [a, b, _] = lattice_feature([ix.wrapping_add(dx), iy.wrapping_add(dy)], seed, [period, period], 0);
            let offset_x = dx as f32 + 0.5 + (a - 0.5) * JITTER - fx;
            let offset_y = dy as f32 + 0.5 + (b - 0.5) * JITTER - fy;
            let squared = offset_x * offset_x + offset_y * offset_y;
            if squared < first {
                second = first;
                first = squared;
            } else {
                second = second.min(squared);
            }
        }
    }

    (first.max(0.0).sqrt(), second.max(0.0).sqrt())
}

/// Skin pores' crease networks: cells per repeat, how wide a crease is (in cells) and how deep it cuts
const CREASE_NETWORKS: [(u32, f32, f32); 3] = [(10, 0.12, 1.0), (18, 0.13, 0.8), (30, 0.14, 0.5)];

/// The power on a crease's profile: higher draws a thinner line with soft sides
const CREASE_POWER: f32 = 2.5;

/// The deepest the crossing creases add up to, so a junction of three is no pit
const DEEPEST_CREASES: f32 = 1.4;

/// The slow wave that bends the creases: its reach (repeats), cells per repeat and layers
const CREASE_WARP: f32 = 0.05;
const CREASE_WARP_CELLS: u32 = 4;
const CREASE_WARP_LAYERS: u32 = 2;

/// The pores: cells per repeat, their radii at Pore size 1 (cells) and how their sizes spread
const PORE_CELLS: u32 = 16;
const PORE_SIZES: BlobSizes = BlobSizes { smallest: 0.12, largest: 0.28, skew: 1.5 };

/// The skin's tone: its middle, how far mottling and grain move it, how deep creases and pores cut, and how much grain breaks the creases up
const SKIN_MIDDLE: f32 = 0.6;
const SKIN_MOTTLING: f32 = 0.3;
const SKIN_GRAIN: f32 = 0.3;
const SKIN_CREASE_DEPTH: f32 = 0.32;
const SKIN_PORE_DEPTH: f32 = 0.2;
const CREASE_BREAKUP_FLOOR: f32 = 0.6;
const CREASE_BREAKUP: f32 = 0.8;

/// The skin's grain: cells per repeat of its first layer, and layers
const SKIN_GRAIN_CELLS: u32 = 256;
const SKIN_GRAIN_LAYERS: u32 = 2;

/// The seed offsets of the skin's parts
const CREASE_WARP_SALT: u32 = 5;
const MOTTLING_SALT: u32 = 9;
const SKIN_GRAIN_SALT: u32 = 7;
const PORES_SALT: u32 = 101;

/// Skin pores at `point` (in repeats): a height, soft skin crossed by three networks of fine creases with small round pores scattered over it, `pores` the share of cells holding one, `pore_size` their size, `creases` how deep the creases cut
pub(crate) fn skin_pores(point: Vec2, pores: f32, pore_size: f32, creases: f32, seed: u32, period: Option<u32>) -> f32 {
    let bend = |salt: u32| layers(point, period, seed.wrapping_add(CREASE_WARP_SALT).wrapping_add(salt), CREASE_WARP_LAYERS, CREASE_WARP_CELLS, 0.5, 1) - 0.5;
    let warped = point + Vec2::new(bend(WARP_ACROSS_SALT), bend(WARP_DOWN_SALT)) * CREASE_WARP;

    let mut crease = 0.0;
    for (index, (cells, width, depth)) in CREASE_NETWORKS.into_iter().enumerate() {
        let network_seed = seed.wrapping_add(index as u32 * LAYER_SEED_STRIDE);
        let (first, second) = nearest_two(warped * cells as f32, period.map(|repeats| repeats.saturating_mul(cells)), network_seed);
        let edge = ((second - first) / width).clamp(0.0, 1.0);
        crease += depth * (1.0 - edge).powf(CREASE_POWER);
    }
    let crease = crease.min(DEEPEST_CREASES);

    let sizes = BlobSizes { smallest: PORE_SIZES.smallest * pore_size, largest: PORE_SIZES.largest * pore_size, ..PORE_SIZES };
    let pits = blobs(point, (PORE_CELLS, period), seed.wrapping_add(PORES_SALT), pores, sizes, 0.0, |blob| {
        // A smooth bowl, deepest in its middle
        let t = blob.reach.clamp(0.0, 1.0);
        (1.0 - t * t).powi(2) * (0.6 + 0.4 * blob.tone)
    });
    let mottling = layers(point, period, seed.wrapping_add(MOTTLING_SALT), 2, 1, 0.5, 1);
    let fine = grain(point, period, seed.wrapping_add(SKIN_GRAIN_SALT), SKIN_GRAIN_CELLS, SKIN_GRAIN_LAYERS);

    let height = SKIN_MIDDLE + SKIN_MOTTLING * (mottling - 0.5) + SKIN_GRAIN * (fine - 0.5)
        - SKIN_CREASE_DEPTH * creases * crease * (CREASE_BREAKUP_FLOOR + CREASE_BREAKUP * fine)
        - SKIN_PORE_DEPTH * pits;
    height.clamp(0.0, 1.0)
}

/// Moss's clump layers: cells per repeat, the share of cells holding a clump, the radii at Clump size 1 (cells), and how much dimmer each layer is than the last
const CLUMP_LAYERS: [(u32, f32, f32, f32); 3] = [(4, 0.9, 0.35, 0.7), (8, 0.9, 0.35, 0.65), (16, 0.85, 0.3, 0.6)];
const CLUMP_SKEW: f32 = 1.2;
const CLUMP_LAYER_DIMMING: f32 = 0.12;

/// The torn edge of every clump: its cells per repeat, layers and how far it moves a clump's outline (share of the radius)
const TEAR_CELLS: u32 = 32;
const TEAR: f32 = 0.9;

/// The light from above: a clump's top at full light, its underside at this share
const UNDERSIDE: f32 = 0.55;

/// The clumps' own tones span this share of full brightness
const CLUMP_DARKEST: f32 = 0.45;

/// Where the foliage masses sit: a field of layers squashed down twice (the masses grow in bands across), its cells per repeat, layers, and how hard and how far Coverage moves its cut
const MASS_CELLS: u32 = 2;
const MASS_LAYERS: u32 = 6;
const MASS_SQUASH: u32 = 2;
const MASS_HARDNESS: f32 = 30.0;
const MASS_COVERAGE_REACH: f32 = 3.0;

/// The fine texture: grain (cells per repeat, layers, strength at Grain 1), bright specks and dark holes in the crust
const MOSS_GRAIN_CELLS: u32 = 64;
const MOSS_GRAIN: f32 = 1.2;
const SPECK_CELLS: u32 = 256;
const SPECK_FROM: f32 = 0.6;
const SPECK_HARDNESS: f32 = 8.0;
const SPECK_TONE: f32 = 0.3;
const SPECK_BARE: f32 = 0.2;
const HOLE_CELLS: u32 = 128;
const HOLE_BELOW: f32 = 0.45;
const HOLE_HARDNESS: f32 = 10.0;
const HOLE_DEPTH: f32 = 0.9;

/// Moss's tone: the dark ground, the ground's grain, a clump's dimmest light and how much its height brightens it
const MOSS_GROUND: f32 = 0.03;
const MOSS_GROUND_GRAIN: f32 = 0.14;
const CLUMP_FLOOR: f32 = 0.15;
const CLUMP_LIGHT: f32 = 1.9;

/// The seed offsets of Moss's parts
const MASS_SALT: u32 = 5;
const TEAR_SALT: u32 = 3;
const CLUMP_SALT: u32 = 101;
const MOSS_GRAIN_SALT: u32 = 7;
const SPECK_SALT: u32 = 8;
const HOLE_SALT: u32 = 9;

/// Moss at `point` (in repeats): domed clumps at three sizes lit from above, with torn edges, gathered into masses with dark gaps between; `coverage` how much is covered, `clump_size` the clumps' size, `grain` the fine flecks and grain
pub(crate) fn moss(point: Vec2, coverage: f32, clump_size: f32, grain_amount: f32, seed: u32, period: Option<u32>) -> f32 {
    let field = layers(point, period, seed.wrapping_add(MASS_SALT), MASS_LAYERS, MASS_CELLS, 0.6, MASS_SQUASH);
    let mass = ((field - 0.5) * MASS_HARDNESS + (coverage - 0.5) * MASS_COVERAGE_REACH + 0.5).clamp(0.0, 1.0);
    let tear = (layers(point, period, seed.wrapping_add(TEAR_SALT), 2, TEAR_CELLS, 0.6, 1) - 0.5) * TEAR;

    let mut clumps: f32 = 0.0;
    for (index, (cells, density, smallest, largest)) in CLUMP_LAYERS.into_iter().enumerate() {
        let sizes = BlobSizes { smallest: smallest * clump_size, largest: largest * clump_size, skew: CLUMP_SKEW };
        let layer_seed = seed.wrapping_add(CLUMP_SALT * index as u32);
        let lit = blobs(point, (cells, period), layer_seed, density, sizes, tear, |blob| {
            let t = blob.reach.clamp(0.0, 1.0);
            let top = (UNDERSIDE + (1.0 - UNDERSIDE) * blob.above / blob.radius).clamp(0.0, 1.0);
            (1.0 - t * t).sqrt() * top * (CLUMP_DARKEST + (1.0 - CLUMP_DARKEST) * blob.tone)
        });
        clumps = clumps.max(lit * (1.0 - CLUMP_LAYER_DIMMING * index as f32));
    }

    let fine = grain(point, period, seed.wrapping_add(MOSS_GRAIN_SALT), MOSS_GRAIN_CELLS, 2);
    let speck = ((grain(point, period, seed.wrapping_add(SPECK_SALT), SPECK_CELLS, 1) - SPECK_FROM) * SPECK_HARDNESS).clamp(0.0, 1.0) * grain_amount;
    let holes = ((HOLE_BELOW - grain(point, period, seed.wrapping_add(HOLE_SALT), HOLE_CELLS, 2)) * HOLE_HARDNESS).clamp(0.0, 1.0);
    let grained = 1.0 + (fine - 0.5) * MOSS_GRAIN * grain_amount;
    let lit = (CLUMP_FLOOR + CLUMP_LIGHT * clumps * clumps) * mass * grained * (1.0 - HOLE_DEPTH * holes);
    (MOSS_GROUND + MOSS_GROUND_GRAIN * fine * fine + lit + speck * SPECK_TONE * (SPECK_BARE + mass)).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `look` sampled over `repeats` × `repeats` repeats on a `side` × `side` grid, meeting itself every `repeats`
    fn grid(side: usize, repeats: u32, look: impl Fn(Vec2, Option<u32>) -> f32) -> Vec<f32> {
        (0..side * side)
            .map(|index| look(Vec2::new((index % side) as f32 + 0.5, (index / side) as f32 + 0.5) / side as f32 * repeats as f32, Some(repeats)))
            .collect()
    }

    /// The share of `values` darker than `below`
    fn share_below(values: &[f32], below: f32) -> f32 {
        values.iter().filter(|value| **value < below).count() as f32 / values.len() as f32
    }

    #[test]
    fn skin_pores_creases_are_thin_dark_lines_that_creases_deepens() {
        let skin = |pores: f32, creases: f32| grid(256, 1, |point, period| skin_pores(point, pores, 1.0, creases, 3, period));
        let (smooth, creased) = (skin(0.0, 0.0), skin(0.0, 1.0));

        // Creases darken a thin share of the skin, not whole patches
        let dark = 0.45;
        let crease_share = share_below(&creased, dark) - share_below(&smooth, dark);
        assert!((0.03..0.4).contains(&crease_share), "creases darken {crease_share} of the skin");

        // Pores sink more of the skin the more places hold one
        let pitted = skin(1.0, 0.0);
        let mean = |values: &[f32]| values.iter().sum::<f32>() / values.len() as f32;
        assert!(mean(&pitted) < mean(&smooth) - 0.003, "{} vs {}", mean(&pitted), mean(&smooth));
    }

    #[test]
    fn moss_covers_more_ground_with_more_coverage() {
        let lit_share = |coverage: f32| {
            let values = grid(192, 2, |point, period| moss(point, coverage, 1.0, 0.7, 3, period));
            1.0 - share_below(&values, 0.2)
        };
        let (bare, default, covered) = (lit_share(0.0), lit_share(0.5), lit_share(1.0));

        // Masses of lit clumps over dark ground: coverage moves how much of it they take
        assert!(bare < default - 0.1 && default < covered - 0.1, "{bare} {default} {covered}");
        assert!(bare > 0.0 && covered < 1.0, "{bare} {covered}");
    }
}
