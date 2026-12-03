//! Strip flooring and Herringbone: wooden boards in staggered rows or in a zig-zag, each showing the same wood grain from a place of its own, with its own tone and dark joints

use texturecraft_geom::glam::Vec2;
use texturecraft_texel::noise;

use crate::geo::times;
use crate::pattern_look::{lattice_cell, lattice_feature, wrap};

/// The wood grain: how far its slow wave bends the growth rings, how strong the fibres and the weathered patches are, and the tone under them
const RING_BEND: f32 = 0.132;
const FIBRES: f32 = 0.5;
const PATCHES: f32 = 0.15;
const UNDERTONE: f32 = 0.3;

/// The growth rings per repeat across a board of Strip flooring and a plank of Herringbone
const STRIP_RINGS: f32 = 40.0;
const HERRINGBONE_RINGS: f32 = 48.0;

/// How far a board's grain is moved from the next one's, across and along, in repeats
const GRAIN_SHIFT: [f32; 2] = [7.0, 5.0];

/// A board's brightness: the darkest wood, how much of the grain's range it spans, and how far Variation 1 moves one board's tone
const DARKEST_WOOD: f32 = 0.18;
const WOOD_RANGE: f32 = 0.95;
const TONE_SPREAD: f32 = 0.6;

/// The joints' brightness
const JOINT_TONE: f32 = 0.05;

/// Strip flooring: how far a board's end joint moves from the middle of its slot, in board lengths
const JOINT_JITTER: f32 = 0.3;

/// Seed offsets: the grain, each row's stagger, the end joints, the boards' grain places and tones (Herringbone keys its vertical planks apart from its horizontal ones)
const GRAIN_SALT: u32 = 17;
const STAGGER_SALT: u32 = 0x51;
const JOINT_SALT: u32 = 0x77;
const BOARD_SALT: u32 = 0x3C;
const PLANK_SALT: u32 = 0x2B;
const VERTICAL_PLANKS: i32 = 4096;

/// Strip flooring at `point` (in repeats): `rows` rows of boards per repeat, each row cut into `boards` boards whose end joints wander so they never line up, joints `gap` of a board's width wide, tones off by up to `variation`
pub(crate) fn strip_flooring(point: Vec2, rows: u32, boards: u32, gap: f32, variation: f32, seed: u32, period: Option<u32>) -> f32 {
    let (row, across) = lattice_cell(point.y * rows as f32);
    let row_period = times(period, rows);
    let [stagger, _, _] = lattice_feature([row, 0], seed ^ STAGGER_SALT, [row_period, None], 0);

    // Slot k runs from k + joint(k) to k + 1 + joint(k + 1), so a point near a slot's end may lie on the next board
    let board_period = times(period, boards);
    let joint = |slot: i32| (lattice_feature([slot, row], seed ^ JOINT_SALT, [board_period, row_period], 0)[0] - 0.5) * JOINT_JITTER;
    let along = point.x * boards as f32 + stagger;
    let (slot, into) = lattice_cell(along);
    let board = if into - joint(slot) < 0.0 {
        slot.wrapping_sub(1)
    } else if into - 1.0 - joint(slot.wrapping_add(1)) >= 0.0 {
        slot.wrapping_add(1)
    } else {
        slot
    };
    let start = joint(board);
    let length = 1.0 + joint(board.wrapping_add(1)) - start;
    let along = along - board as f32 - start;

    let [shift_across, shift_along, tone] = lattice_feature([board, row], seed ^ BOARD_SALT, [board_period, row_period], 0);
    let wood = grain(point.y + shift_across * GRAIN_SHIFT[0], point.x + shift_along * GRAIN_SHIFT[1], STRIP_RINGS, seed, period);

    // The joint along a row is as wide as the one between rows, measured in board lengths
    let half_gap = gap * 0.5;
    let half_end_gap = gap * boards as f32 / rows as f32 * 0.5;
    let joint = across - half_gap < 0.0 || 1.0 - across - half_gap < 0.0 || along - half_end_gap < 0.0 || length - along - half_end_gap < 0.0;
    board_tone(joint, wood, tone, variation)
}

/// Herringbone at `point` (in repeats): planks `length` widths long meeting at right angles in `zigzags` zig-zags per repeat, joints `gap` of a plank's width wide, tones off by up to `variation`
pub(crate) fn herringbone(point: Vec2, zigzags: u32, length: u32, gap: f32, variation: f32, seed: u32, period: Option<u32>) -> f32 {
    // On the plank-width grid a cell lies on a horizontal plank when (i - j) mod 2 × length < length: runs of `length` cells meeting at right angles
    let (length, zigzags) = (length.max(1), zigzags.max(1));
    let cycle = length.saturating_mul(2);
    let planks = cycle.saturating_mul(zigzags);
    let scaled = point * planks as f32;
    let (i, _) = lattice_cell(scaled.x);
    let (j, _) = lattice_cell(scaled.y);
    let diagonal = i.wrapping_sub(j);
    let cycle = cycle as i32;
    let step = diagonal.div_euclid(cycle);
    let horizontal = diagonal.rem_euclid(cycle) < length as i32;
    let (along, across) = if horizontal {
        (scaled.x - j.wrapping_add(cycle.wrapping_mul(step)) as f32, scaled.y - j as f32)
    } else {
        (scaled.y - (i.wrapping_sub(cycle.wrapping_mul(step)).wrapping_sub(cycle).wrapping_add(1)) as f32, scaled.x - i as f32)
    };

    let plank_period = times(period, planks);
    let key = if horizontal { wrap(j, plank_period) } else { wrap(i, plank_period).wrapping_add(VERTICAL_PLANKS) };
    let [shift_across, shift_along, tone] = lattice_feature([key, step], seed ^ PLANK_SALT, [None, times(period, zigzags)], 0);
    let (grain_across, grain_along) = if horizontal { (point.y, point.x) } else { (point.x, point.y) };
    let wood = grain(grain_across + shift_across * GRAIN_SHIFT[0], grain_along + shift_along * GRAIN_SHIFT[1], HERRINGBONE_RINGS, seed, period);

    let half_gap = gap * 0.5;
    let joint = across - half_gap < 0.0 || 1.0 - across - half_gap < 0.0 || along - half_gap < 0.0 || length as f32 - along - half_gap < 0.0;
    board_tone(joint, wood, tone, variation)
}

/// A board's brightness from its `wood` grain and its random `tone`, or the joint's
fn board_tone(joint: bool, wood: f32, tone: f32, variation: f32) -> f32 {
    if joint {
        return JOINT_TONE;
    }

    let shade = 1.0 + (tone - 0.5) * TONE_SPREAD * variation;
    ((DARKEST_WOOD + WOOD_RANGE * wood) * shade).clamp(0.0, 1.0)
}

/// The wood surface at (`across`, `along`) the grain (in repeats), 0..1, with `rings` growth rings per repeat: sawtooth rings bent by a slow wave, fibres and pore dashes along the grain, weathered patches and grit
fn grain(across: f32, along: f32, rings: f32, seed: u32, period: Option<u32>) -> f32 {
    let seed = seed.wrapping_add(GRAIN_SALT);
    // Gradient noise centred on 0 with `cells` lattice cells per repeat across and along, each layer its own seed
    let wave = |cells: [u32; 2], salt: u32| {
        let position = [across * cells[0] as f32, along * cells[1] as f32];
        noise::tiled_gradient_by_axis(position, [times(period, cells[0]), times(period, cells[1])], seed.wrapping_add(salt)) - 0.5
    };

    let bend = wave([4, 1], 1) + 0.5 * wave([12, 2], 2) + 0.25 * wave([24, 3], 3);
    let rise = across * rings + bend * RING_BEND * rings;
    let phase = rise - rise.floor();
    // A ring brightens to its latewood line, then drops at once
    let ring = phase * phase * phase;

    let fibres = wave([256, 24], 6) + 0.8 * wave([512, 40], 7) + 0.5 * wave([128, 8], 8);
    let fibre = (0.5 + 2.4 * FIBRES * fibres).clamp(0.0, 1.5);
    let pores = ramp(wave([300, 8], 9), 0.25, 0.05);
    let patches = wave([4, 1], 10) + 0.5 * wave([8, 2], 11) + 0.3 * wave([16, 3], 12) + 0.1 * fibres;
    let light = ramp(patches, 0.06, 0.06);
    let dark = 1.0 - ramp(patches, -0.3, 0.12);
    let grit = 0.7 + 1.2 * wave([768, 256], 13);

    let surface = UNDERTONE * (0.3 + 0.9 * fibre) + 0.75 * ring * (0.4 + 0.6 * fibre) + PATCHES * light * 0.7 * fibre;
    (surface * grit * (1.0 - 0.8 * pores) * (1.0 - 0.75 * PATCHES * dark)).clamp(0.0, 1.0)
}

/// 0 at `at`, rising to 1 across `width`
fn ramp(value: f32, at: f32, width: f32) -> f32 {
    ((value - at) / width).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The share of a 96² grid over one repeat that is joint
    fn joint_share(value: impl Fn(Vec2) -> f32) -> f32 {
        const STEPS: u32 = 96;
        let joints = (0..STEPS * STEPS)
            .filter(|index| {
                let point = Vec2::new((index % STEPS) as f32 + 0.5, (index / STEPS) as f32 + 0.5) / STEPS as f32;
                value(point) == JOINT_TONE
            })
            .count();
        joints as f32 / (STEPS * STEPS) as f32
    }

    #[test]
    fn wider_gaps_and_more_boards_draw_more_joint() {
        let strip = |boards: u32, gap: f32| joint_share(|point| strip_flooring(point, 12, boards, gap, 0.9, 3, Some(1)));
        let herringbone = |length: u32, gap: f32| joint_share(|point| herringbone(point, 2, length, gap, 0.8, 3, Some(1)));

        assert!(strip(2, 0.3) > strip(2, 0.03), "{} {}", strip(2, 0.3), strip(2, 0.03));
        assert!(strip(6, 0.1) > strip(1, 0.1));
        assert_eq!(strip(2, 0.0), 0.0);
        assert!(herringbone(4, 0.3) > herringbone(4, 0.03));
        assert!(herringbone(2, 0.1) > herringbone(6, 0.1));
    }

    #[test]
    fn herringbone_grain_turns_with_its_planks() {
        // Inside a plank the wood changes faster across the grain than along it: across is down on a horizontal plank, across the page on a vertical one
        const PLANKS: f32 = 16.0;
        const STEP: f32 = 0.02 / PLANKS;
        let value = |point: Vec2| herringbone(point, 2, 4, 0.0, 0.0, 9, Some(1));
        let (mut horizontal, mut vertical) = ([0.0; 2], [0.0; 2]);
        for index in 0..4000 {
            let point = Vec2::new((index as f32 * 0.6180).fract(), (index as f32 * 0.4142).fract());
            let changes = [(value(point + Vec2::X * STEP) - value(point)).abs(), (value(point + Vec2::Y * STEP) - value(point)).abs()];
            let (i, j) = ((point.x * PLANKS).floor() as i32, (point.y * PLANKS).floor() as i32);
            let sums = if (i - j).rem_euclid(8) < 4 { &mut horizontal } else { &mut vertical };
            sums[0] += changes[0];
            sums[1] += changes[1];
        }

        assert!(horizontal[1] > horizontal[0] * 1.5, "horizontal planks {horizontal:?}");
        assert!(vertical[0] > vertical[1] * 1.5, "vertical planks {vertical:?}");
    }

    #[test]
    fn every_board_tiles_with_its_repeat() {
        for period in [1, 3] {
            for index in 0..300 {
                let point = Vec2::new((index as f32 * 0.137).fract(), (index as f32 * 0.071).fract()) * period as f32;
                let next = point + Vec2::new(period as f32, -(period as f32));
                let strip = |p: Vec2| strip_flooring(p, 12, 2, 0.03, 0.9, 5, Some(period));
                let zigzag = |p: Vec2| herringbone(p, 2, 3, 0.03, 0.8, 5, Some(period));

                assert!((strip(point) - strip(next)).abs() < 2e-3, "strip at {point} period {period}");
                assert!((zigzag(point) - zigzag(next)).abs() < 2e-3, "herringbone at {point} period {period}");
            }
        }
    }

    #[test]
    fn variation_spreads_the_boards_tones() {
        let spread = |variation: f32| {
            let values: Vec<f32> = (0..400)
                .map(|index| strip_flooring(Vec2::new((index as f32 * 0.37).fract(), (index as f32 * 0.113).fract()), 12, 2, 0.0, variation, 2, Some(1)))
                .collect();
            let mean = values.iter().sum::<f32>() / values.len() as f32;
            values.iter().map(|value| (value - mean).powi(2)).sum::<f32>() / values.len() as f32
        };

        assert!(spread(1.0) > spread(0.0));
    }
}
