//! Hammered: round dents packed edge to edge, each a dish with a rounded floor and even walls around a point of a staggered lattice, meeting the next at a crisp ridge

use texturecraft_geom::glam::Vec2;
use texturecraft_texel::noise;

use crate::pattern_look::{wrap, wrapped_run};

/// Dents across one repeat; even, so the staggered rows meet themselves across the repeat's edge
const DENTS: u32 = 48;

/// The rows and columns searched for dents either side of the point being drawn, and the side of that square
const SEARCH_REACH: i32 = 2;
const SEARCH_SIDE: usize = 2 * SEARCH_REACH as usize + 1;

/// How far a dent's point strays from the middle of its lattice cell, as a share of the cell
const JITTER: f32 = 0.5;

/// The squared distance (in cells) from a dent's point where its bowl reaches the ridge; the few farther points sit on the ridge
const RIM: f32 = 0.6;

/// A dent's wall rises at an even slope from a floor rounded over about this distance (cells), so it reads as a struck dish, not a flat facet
const FLOOR: f32 = 0.3;

/// How far apart (in height, of 1) two walls can be and still round the ridge between them: a few hundredths of a cell either side
const RIDGE_ROUNDING: f32 = 0.15;

/// Hammered at `point` (in repeats), with dents `depth` deep (0 flat at 1, 1 down to 0), meeting itself every `period` repeats when given
pub(crate) fn value(point: Vec2, depth: f32, seed: u32, period: Option<u32>) -> f32 {
    let lattice_period = period.map(|repeats| repeats.saturating_mul(DENTS));
    let point = point * DENTS as f32;
    let row = point.y.floor() as i32;

    // The dent points around, from the point being drawn (odd rows sit half a cell across), two rows and columns out so every wall that can be lowest is among them
    let mut dents = [Vec2::ZERO; SEARCH_SIDE * SEARCH_SIDE];
    for (row_offset, row_dents) in (-SEARCH_REACH..=SEARCH_REACH).zip(dents.chunks_exact_mut(SEARCH_SIDE)) {
        let lattice_row = row.wrapping_add(row_offset);
        let shift = if lattice_row.rem_euclid(2) == 1 { 0.5 } else { 0.0 };
        let first_column = ((point.x - shift).floor() as i32).wrapping_sub(SEARCH_REACH);
        let cell_row = wrap(lattice_row, lattice_period);
        let cell_columns = wrapped_run::<SEARCH_SIDE>(first_column, lattice_period);
        for ((column_offset, slot), cell_column) in (0..).zip(row_dents.iter_mut()).zip(cell_columns) {
            let lattice_column = first_column.wrapping_add(column_offset);
            let stray = |salt: i32| (noise::cell_hash(cell_column, cell_row, salt, seed) - 0.5) * JITTER + 0.5;
            *slot = Vec2::new(lattice_column as f32 + shift + stray(0), lattice_row as f32 + stray(1)) - point;
        }
    }

    // The surface is the lowest dent wall at each point, so two walls meet at a ridge; a smooth minimum rounds its crest the same from both sides
    let rise = |squared: f32| (squared + FLOOR * FLOOR).sqrt() - FLOOR;
    let rim = rise(RIM);
    let surface = dents.iter().map(|dent| rise(dent.length_squared()) / rim).fold(f32::MAX, |lowest, wall| {
        let overlap = (RIDGE_ROUNDING - (lowest - wall).abs()).max(0.0) / RIDGE_ROUNDING;
        lowest.min(wall) - overlap * overlap * RIDGE_ROUNDING / 4.0
    });
    1.0 - depth * (1.0 - surface.clamp(0.0, 1.0))
}
