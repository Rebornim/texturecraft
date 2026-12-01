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
const FLOOR: f32 = 0.15;

/// Hammered at `point` (in repeats), with dents `depth` deep (0 flat at 1, 1 down to 0), meeting itself every `period` repeats when given
pub(crate) fn value(point: Vec2, depth: f32, seed: u32, period: Option<u32>) -> f32 {
    let lattice_period = period.map(|repeats| repeats.saturating_mul(DENTS));
    let point = point * DENTS as f32;
    let row = point.y.floor() as i32;

    // The squared distance to the nearest dent point: odd rows sit half a cell across
    let mut nearest = f32::MAX;
    for down in -1..=1 {
        let lattice_row = row.wrapping_add(down);
        let across = point.x - if lattice_row.rem_euclid(2) == 1 { 0.5 } else { 0.0 };
        let column = across.floor() as i32;
        for step in -1..=1 {
            let lattice_column = column.wrapping_add(step);
            let (cell_column, cell_row) = (wrap(lattice_column, lattice_period), wrap(lattice_row, lattice_period));
            let stray = |salt: i32| (noise::cell_hash(cell_column, cell_row, salt, seed) - 0.5) * JITTER + 0.5;
            let dent = Vec2::new(lattice_column as f32 + stray(0), lattice_row as f32 + stray(1));
            nearest = nearest.min((dent - Vec2::new(across, point.y)).length_squared());
        }
    }

    let rise = |squared: f32| (squared + FLOOR * FLOOR).sqrt() - FLOOR;
    1.0 - depth * (1.0 - (rise(nearest) / rise(RIM)).min(1.0))
}
