//! The nearest facet point of one of Crumpled foil's facet sizes

use texturecraft_geom::glam::Vec2;

use crate::pattern_look::{lattice_cell, lattice_feature};

/// The facet point nearest a point: its distance, the second nearest point's distance, its random value and the offset to it (cells)
pub(crate) struct CrumpledFoilFacet {
    pub(crate) first: f32,
    pub(crate) second: f32,
    pub(crate) random: f32,
    pub(crate) offset: Vec2,
}

impl CrumpledFoilFacet {
    /// The nearest of the jittered points of `cells` per repeat to `point` (in repeats)
    pub(crate) fn nearest(point: Vec2, cells: u32, seed: u32, period: Option<u32>) -> CrumpledFoilFacet {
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
        CrumpledFoilFacet { first: first.max(0.0).sqrt(), second: second.max(0.0).sqrt(), random, offset }
    }
}
