//! Hammered: round dents packed edge to edge, each a dish with a rounded floor and even walls around a point of a staggered lattice, meeting the next at a crisp ridge

use texturecraft_geom::glam::Vec2;
use texturecraft_texel::noise;

use crate::pattern_look::wrap;

/// Dents across one repeat; even, so the staggered rows meet themselves across the repeat's edge
const DENTS: u32 = 48;

/// How far a dent's point strays from the middle of its lattice cell, as a share of the cell
const JITTER: f32 = 0.5;

/// The squared distance (in cells) from a dent's point where its bowl reaches the ridge; the few farther points sit on the ridge
const RIM: f32 = 0.6;

/// A dent's wall rises at an even slope from a floor rounded over about this distance (cells), so it reads as a struck dish, not a flat facet
const FLOOR: f32 = 0.3;

/// How far (in cells) either side of a ridge its crest is rounded over
const RIDGE_ROUNDING: f32 = 0.05;

/// Hammered at `point` (in repeats), with dents `depth` deep (0 flat at 1, 1 down to 0), meeting itself every `period` repeats when given
pub(crate) fn value(point: Vec2, depth: f32, seed: u32, period: Option<u32>) -> f32 {
    let lattice_period = period.map(|repeats| repeats.saturating_mul(DENTS));
    let point = point * DENTS as f32;
    let row = point.y.floor() as i32;

    // The dent points around, from the point being drawn: odd rows sit half a cell across. Two rows and columns out, so the ridge to
    // the nearest dent's every neighbour is among them
    let mut dents = [Vec2::ZERO; 25];
    for (index, slot) in dents.iter_mut().enumerate() {
        let lattice_row = row.wrapping_add(index as i32 / 5 - 2);
        let shift = if lattice_row.rem_euclid(2) == 1 { 0.5 } else { 0.0 };
        let lattice_column = ((point.x - shift).floor() as i32).wrapping_add(index as i32 % 5 - 2);
        let (cell_column, cell_row) = (wrap(lattice_column, lattice_period), wrap(lattice_row, lattice_period));
        let stray = |salt: i32| (noise::cell_hash(cell_column, cell_row, salt, seed) - 0.5) * JITTER + 0.5;
        *slot = Vec2::new(lattice_column as f32 + shift + stray(0), lattice_row as f32 + stray(1)) - point;
    }
    let nearest = dents.iter().copied().min_by(|a, b| a.length_squared().total_cmp(&b.length_squared())).unwrap_or(Vec2::ZERO);

    // How far the ridge is: where another dent's point is as near as the nearest's
    let ridge = dents
        .iter()
        .filter(|dent| **dent != nearest)
        .map(|dent| (dent.length_squared() - nearest.length_squared()) / (2.0 * (*dent - nearest).length().max(1e-6)))
        .fold(f32::MAX, f32::min);

    // The wall rises evenly from a rounded floor to the ridge, whose crest is rounded over RIDGE_ROUNDING cells instead of meeting
    // the next wall at a peak
    let squared = nearest.length_squared();
    let rise = |squared: f32| (squared + FLOOR * FLOOR).sqrt() - FLOOR;
    let wall = rise(squared) / rise(RIM);
    let slope = squared.sqrt() / (squared + FLOOR * FLOOR).sqrt() / rise(RIM);
    let rounding = if ridge < RIDGE_ROUNDING { slope * ((ridge * ridge / RIDGE_ROUNDING + RIDGE_ROUNDING) / 2.0 - ridge) } else { 0.0 };
    1.0 - depth * (1.0 - (wall - rounding).clamp(0.0, 1.0))
}
