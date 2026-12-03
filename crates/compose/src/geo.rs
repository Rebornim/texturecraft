//! Tiles, Bricks, Random tiles, Hexagons and Tread plate: shapes laid on a lattice of whole cells per repeat, so each still tiles

use texturecraft_geom::glam::Vec2;
use texturecraft_texel::noise;

use crate::pattern_look::{lattice_cell, lattice_feature};

/// The narrowest soft edge drawn as a ramp: below it an edge is a sharp step, so the GPU and the CPU never disagree across a sliver of a ramp
const NARROWEST_RAMP: f32 = 1.5e-2;

/// √3, and the row spacing of hexagons one cell wide (√3 / 2)
const SQRT_3: f32 = 1.732_050_8;
const HEXAGON_ROW: f32 = SQRT_3 * 0.5;

/// Random tiles: the chance a piece is split at each depth, how much longer one side must be than the other to choose the cut, and where a cut may fall
const SPLIT_CHANCES: [f32; 4] = [0.9, 0.6, 0.35, 0.3];
const LONGER_SIDE: f32 = 1.3;
const CUT_FROM: f32 = 0.3;
const CUT_SPREAD: f32 = 0.4;

/// Random tiles' seed offsets for the cuts and the tones, and the feature index step that keeps a tile's tone apart from its cuts
const CUT_SALT: u32 = 101;
const TONE_SALT: u32 = 202;
const TONE_INDEX: u32 = 7919;

/// Tread plate: the spacing of side-by-side bars (in bar widths), the farthest a bar reaches from the cell's middle along it, the room kept from the cell's corner, and the shortest bar
const BAR_SPACING: f32 = 2.2;
const BAR_REACH: f32 = 0.7;
const BAR_MARGIN: f32 = 0.06;
const SHORTEST_BAR: f32 = 0.05;

/// Tread plate: two cells per repeat each way (the turning diagonal repeats every two), and the plate's mottling, four times finer than a repeat
const TREAD_CELLS: f32 = 2.0;
const PLATE_GRAIN_CELLS: u32 = 4;

/// 0 below `at`, 1 above it, or across `width` centred on it an S-curve when `width` is a ramp wide enough
pub(crate) fn soft_step(at: f32, width: f32) -> f32 {
    if width >= NARROWEST_RAMP {
        let t = ((at + width * 0.5) / width).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    } else {
        step(at)
    }
}

/// 0 at `edge` and below, rising to 1 across `width` when it's a ramp wide enough, else a sharp step
fn ramp_up(edge: f32, width: f32) -> f32 {
    if width >= NARROWEST_RAMP { (edge / width).clamp(0.0, 1.0) } else { step(edge) }
}

/// 1 where `edge` is above 0, else 0
fn step(edge: f32) -> f32 {
    if edge > 0.0 { 1.0 } else { 0.0 }
}

/// `period` times `factor`, None when the lattice never repeats
pub(crate) fn times(period: Option<u32>, factor: u32) -> Option<u32> {
    period.map(|repeats| repeats.saturating_mul(factor))
}

/// Tiles at `point` (in repeats): one square tile per repeat, covering `size` of it, its edges `softness` wide, its brightness off by up to `variation`
pub(crate) fn tiles(point: Vec2, size: f32, softness: f32, variation: f32, seed: u32, period: Option<u32>) -> f32 {
    let (ix, fx) = lattice_cell(point.x);
    let (iy, fy) = lattice_cell(point.y);
    let half = size * 0.5;
    let tile = soft_step(half - (fx - 0.5).abs(), softness) * soft_step(half - (fy - 0.5).abs(), softness);
    if variation <= 0.0 {
        return tile;
    }

    let [tone, _, _] = lattice_feature([ix, iy], seed, [period, period], 0);
    tile * (1.0 - variation * tone)
}

/// Bricks at `point` (in repeats): one brick per repeat across, two rows per repeat down, every other row shifted by `offset`, in mortar `mortar` wide
pub(crate) fn bricks(point: Vec2, mortar: f32, offset: f32, bevel: f32, variation: f32, seed: u32, period: Option<u32>) -> f32 {
    let (iy, fy) = lattice_cell(point.y * 2.0);
    let shift = if iy.rem_euclid(2) == 1 { offset } else { 0.0 };
    let (ix, fx) = lattice_cell(point.x + shift);
    let edge = fx.min(1.0 - fx).min(fy.min(1.0 - fy) * 0.5) - mortar * 0.5;
    let brick = ramp_up(edge, bevel);
    if variation <= 0.0 {
        return brick;
    }

    let [tone, _, _] = lattice_feature([ix, iy], seed, [period, times(period, 2)], 0);
    brick * (1.0 - variation * tone)
}

/// Random tiles at `point` (in repeats): one square cell per repeat, each row shifted at random, each cell split in two up to `splits` times across its longer side
pub(crate) fn random_tiles(point: Vec2, splits: u32, gap: f32, bevel: f32, variation: f32, seed: u32, period: Option<u32>) -> f32 {
    let periods = [period, period];
    let (iy, fy) = lattice_cell(point.y);
    let [row_shift, _, _] = lattice_feature([0, iy], seed, periods, 0);
    let (ix, fx) = lattice_cell(point.x + row_shift);

    // Walk down the cuts to the piece holding the point, numbering pieces as a binary tree
    let (mut left, mut right, mut top, mut bottom) = (0.0_f32, 1.0_f32, 0.0_f32, 1.0_f32);
    let mut node = 1_u32;
    let cut_seed = seed.wrapping_add(CUT_SALT);
    for chance in SPLIT_CHANCES.iter().take(splits as usize) {
        let [split, axis, at] = lattice_feature([ix, iy], cut_seed, periods, node);
        let (width, height) = (right - left, bottom - top);
        let across = if width > height * LONGER_SIDE {
            true
        } else if height > width * LONGER_SIDE {
            false
        } else {
            axis < 0.5
        };
        let t = CUT_FROM + CUT_SPREAD * at;
        let (cut_x, cut_y) = (left + width * t, top + height * t);
        let (before_x, before_y) = (fx < cut_x, fy < cut_y);
        if split < *chance {
            if across {
                if before_x { right = cut_x } else { left = cut_x }
            } else if before_y {
                bottom = cut_y
            } else {
                top = cut_y
            }
            node = node.wrapping_mul(2).wrapping_add(u32::from(if across { before_x } else { before_y }));
        } else {
            node = node.wrapping_mul(2);
        }
    }

    let edge = (fx - left).min(right - fx).min((fy - top).min(bottom - fy)) - gap * 0.5;
    let tile = ramp_up(edge, bevel);
    if variation <= 0.0 {
        return tile;
    }

    let [tone, _, _] = lattice_feature([ix, iy], seed.wrapping_add(TONE_SALT), periods, node.wrapping_add(TONE_INDEX));
    tile * (1.0 - variation * tone)
}

/// The rows of hexagons per repeat: whole and even so a repeat holds whole rows, None when the lattice never repeats
fn hexagon_rows(period: Option<u32>) -> Option<u32> {
    period.map(|repeats| (((repeats as f32 / SQRT_3).round() as u32) * 2).max(2))
}

/// Hexagons at `point` (in repeats): pointy-topped hexagons one repeat wide, their rows squashed a little so a repeat holds whole rows; outlines `outline` wide with `gap` cut off each end, over a fill `fill` bright in the middle
pub(crate) fn hexagons(point: Vec2, outline: f32, gap: f32, fill: f32, variation: f32, seed: u32, period: Option<u32>) -> f32 {
    let rows = hexagon_rows(period);
    let x = point.x;
    let y = match (period, rows) {
        (Some(repeats), Some(rows)) => point.y * (rows as f32 / repeats as f32) * HEXAGON_ROW,
        _ => point.y,
    };

    // Two lattices of centres, the second shifted half a hexagon across and one row down: the nearer centre is this hexagon's
    let pair_height = 2.0 * HEXAGON_ROW;
    let (ax, ay) = ((x + 0.5).floor(), (y / pair_height + 0.5).floor());
    let (bx, by) = (x.floor() + 0.5, (y / pair_height).floor() + 0.5);
    let (a_dx, a_dy) = (x - ax, y - ay * pair_height);
    let (b_dx, b_dy) = (x - bx, y - by * pair_height);
    let on_b = b_dx * b_dx + b_dy * b_dy < a_dx * a_dx + a_dy * a_dy;
    let (dx, dy) = if on_b { (b_dx, b_dy) } else { (a_dx, a_dy) };

    // Distance to the three pairs of edges, and how far along the nearest edge the point lies
    let across = [dx, dx * 0.5 + dy * HEXAGON_ROW, dx * 0.5 - dy * HEXAGON_ROW];
    let along = [dy, -dx * HEXAGON_ROW + dy * 0.5, dx * HEXAGON_ROW + dy * 0.5];
    let (mut nearest, mut position) = if across[1].abs() > across[0].abs() { (across[1].abs(), along[1]) } else { (across[0].abs(), along[0]) };
    if across[2].abs() > nearest {
        (nearest, position) = (across[2].abs(), along[2]);
    }

    let half_edge = 0.5 / SQRT_3;
    let on_bar = 0.5 - nearest - outline * 0.5 < 0.0 && position.abs() - (half_edge - gap) < 0.0;
    if on_bar && outline > 0.0 {
        return 1.0;
    }

    let shade = (1.0 - nearest / 0.5).clamp(0.0, 1.0) * fill;
    if variation <= 0.0 {
        return shade;
    }

    let (centre_x, centre_y) = if on_b { (bx, by * 2.0) } else { (ax, ay * 2.0) };
    let cell = [(centre_x * 2.0).round() as i32, centre_y.round() as i32];
    let [tone, _, _] = lattice_feature(cell, seed, [times(period, 2), rows], 0);
    shade * (1.0 - variation * tone)
}

/// Tread plate at `point` (in repeats): two cells per repeat each way, each holding `bars` raised rounded bars `bar` (length, width) along its diagonal, the diagonal turning cell to cell
pub(crate) fn tread_plate(point: Vec2, bars: u32, bar: [f32; 2], base: f32, grain: f32, seed: u32, period: Option<u32>) -> f32 {
    let [length, width] = bar;
    let (ix, fx) = lattice_cell(point.x * TREAD_CELLS);
    let (iy, fy) = lattice_cell(point.y * TREAD_CELLS);
    let (u, v) = (fx - 0.5, fy - 0.5);
    let turned = ix.wrapping_add(iy).rem_euclid(2) == 1;
    let half_root = std::f32::consts::FRAC_1_SQRT_2;
    let along = (if turned { u - v } else { u + v }) * half_root;
    let across = (if turned { u + v } else { v - u }) * half_root;

    let spacing = BAR_SPACING * width;
    let middle = (bars as f32 - 1.0) * 0.5;
    let mut height = 0.0_f32;
    for bar in 0..bars {
        let off = (bar as f32 - middle) * spacing;
        let mut reach = length.max(SHORTEST_BAR);
        if bars > 1 {
            reach = reach.min(BAR_REACH - off.abs() - BAR_MARGIN);
        }
        if reach.abs() < f32::EPSILON {
            continue;
        }

        let (a, b) = (along / reach, (across - off) / width);
        let dome = (1.0 - (a * a + b * b)).clamp(0.0, 1.0);
        height = height.max(dome.sqrt());
    }

    let mut plate = base + (1.0 - base) * height;
    if grain > 0.0 {
        let fine = PLATE_GRAIN_CELLS as f32;
        let mottling = noise::tiled_gradient([point.x * fine, point.y * fine], times(period, PLATE_GRAIN_CELLS), seed) - 0.5;
        plate += grain * mottling * (1.0 - height);
    }
    plate.clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `look` sampled on a side × side grid over `repeats` repeats
    fn grid(side: usize, repeats: u32, look: impl Fn(Vec2, Option<u32>) -> f32) -> Vec<f32> {
        (0..side * side)
            .map(|index| {
                let at = |i: usize| (i as f32 + 0.5) / side as f32 * repeats as f32;
                look(Vec2::new(at(index % side), at(index / side)), Some(repeats))
            })
            .collect()
    }

    fn mean(values: &[f32]) -> f32 {
        values.iter().sum::<f32>() / values.len() as f32
    }

    #[test]
    fn wider_joints_darken_every_tile_look() {
        let narrow = [
            mean(&grid(64, 4, |p, period| tiles(p, 0.9, 0.0, 0.0, 7, period))),
            mean(&grid(64, 4, |p, period| bricks(p, 0.02, 0.5, 0.0, 0.0, 7, period))),
            mean(&grid(64, 4, |p, period| random_tiles(p, 3, 0.01, 0.0, 0.0, 7, period))),
        ];
        let wide = [
            mean(&grid(64, 4, |p, period| tiles(p, 0.6, 0.0, 0.0, 7, period))),
            mean(&grid(64, 4, |p, period| bricks(p, 0.15, 0.5, 0.0, 0.0, 7, period))),
            mean(&grid(64, 4, |p, period| random_tiles(p, 3, 0.08, 0.0, 0.0, 7, period))),
        ];
        for (narrow, wide) in narrow.into_iter().zip(wide) {
            assert!(wide < narrow, "wider joints {wide} should darken {narrow}");
        }
    }

    #[test]
    fn random_tiles_split_cells_into_more_joints() {
        // Joint texels (exactly 0): more splits, more joints
        let joints = |splits| grid(256, 2, |p, period| random_tiles(p, splits, 0.02, 0.0, 0.0, 11, period)).iter().filter(|v| **v == 0.0).count();
        assert!(joints(4) > joints(0), "splits add joints");
    }

    #[test]
    fn hexagon_outlines_and_fill_show_where_asked() {
        let outlines = mean(&grid(64, 5, |p, period| hexagons(p, 0.1, 0.0, 0.0, 0.0, 3, period)));
        let none = mean(&grid(64, 5, |p, period| hexagons(p, 0.0, 0.0, 0.0, 0.0, 3, period)));
        let gapped = mean(&grid(64, 5, |p, period| hexagons(p, 0.1, 0.2, 0.0, 0.0, 3, period)));
        let filled = mean(&grid(64, 5, |p, period| hexagons(p, 0.0, 0.0, 1.0, 0.0, 3, period)));
        assert!(none == 0.0 && outlines > 0.05, "outlines draw bright bars on black");
        assert!(gapped < outlines, "corner gaps cut the bars");
        assert!(filled > outlines, "the fill brightens the inside");
    }

    #[test]
    fn tread_plate_bars_rise_off_the_base() {
        let plate = grid(64, 4, |p, period| tread_plate(p, 1, [0.46, 0.13], 0.12, 0.0, 5, period));
        let low = plate.iter().filter(|v| (**v - 0.12).abs() < 1e-6).count();
        assert!(low > plate.len() / 2, "most of the plate sits at its base");
        assert!(plate.iter().any(|v| *v > 0.9), "the bars rise to the top");
    }

    #[test]
    fn every_tile_look_meets_itself_across_a_repeat() {
        let looks: [&dyn Fn(Vec2, Option<u32>) -> f32; 5] = [
            &|p, period| tiles(p, 0.765, 0.235, 0.5, 9, period),
            &|p, period| bricks(p, 0.031, 0.5, 0.05, 0.5, 9, period),
            &|p, period| random_tiles(p, 3, 0.008, 0.05, 0.5, 9, period),
            &|p, period| hexagons(p, 0.095, 0.056, 0.5, 0.5, 9, period),
            &|p, period| tread_plate(p, 3, [0.4, 0.08], 0.12, 0.3, 9, period),
        ];
        for (index, look) in looks.iter().enumerate() {
            for t in [0.13_f32, 0.61, 1.37, 2.9] {
                let a = look(Vec2::new(t, 0.0 + 0.031), Some(3));
                let b = look(Vec2::new(t, 3.0 + 0.031), Some(3));
                let c = look(Vec2::new(0.047, t), Some(3));
                let d = look(Vec2::new(3.047, t), Some(3));
                assert!((a - b).abs() < 1e-3 && (c - d).abs() < 1e-3, "look {index} tiles at {t}");
            }
        }
    }
}
