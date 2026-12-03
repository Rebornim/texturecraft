//! A field of folds, one around each jittered lattice point, as Crumpled foil draws it at each of its sizes

use texturecraft_geom::glam::Vec2;
use texturecraft_texel::noise;

use crate::nearest_cell::{NearestCell, cell_point};
use crate::pattern_look::wrapped_run;

/// How softly a fold's own height blends into its neighbour's across a crease (cells)
const BLEND: f32 = 0.05;

/// Salt of each fold's own random height, apart from its point's
const HEIGHT_SALT: i32 = 2;

/// What a field of folds (one around each jittered lattice point) gives a point
pub(crate) struct CrumpledFold {
    /// How far (in cells) the point is from the nearest crease, where two folds meet
    pub(crate) crease: f32,
    /// The fold's own random height 0..1, blended softly into its neighbours' across the creases
    pub(crate) own: f32,
}

impl CrumpledFold {
    /// The folds of `cells` per repeat at `point` (in repeats), meeting themselves every `period` repeats when given
    pub(crate) fn at(point: Vec2, cells: u32, seed: u32, period: Option<u32>) -> CrumpledFold {
        let lattice_period = period.map(|repeats| repeats.saturating_mul(cells));
        let point = point * cells as f32;
        let nearest = NearestCell::find(point, seed, lattice_period);
        let (columns, rows) =
            (wrapped_run::<5>(nearest.lattice.0.wrapping_sub(2), lattice_period), wrapped_run::<5>(nearest.lattice.1.wrapping_sub(2), lattice_period));

        // Each crease is where a neighbour's point is as near as the nearest's: the distance to it is along the line between the two points
        let (mut crease, mut own, mut weights) = (f32::MAX, 0.0, 0.0);
        for down in -2..=2 {
            for across in -2..=2 {
                let lattice = (nearest.lattice.0.wrapping_add(across), nearest.lattice.1.wrapping_add(down));
                let cell = (columns[(across + 2) as usize], rows[(down + 2) as usize]);
                let distance = if lattice == nearest.lattice {
                    0.0
                } else {
                    let offset = cell_point(lattice, cell, seed) - point;
                    let Some(direction) = (offset - nearest.offset).try_normalize() else { continue };
                    let distance = (0.5 * (nearest.offset + offset)).dot(direction);
                    crease = crease.min(distance);
                    distance
                };

                let height = noise::cell_hash(cell.0, cell.1, HEIGHT_SALT, seed);
                let weight = (-distance / BLEND).exp();
                own += weight * height;
                weights += weight;
            }
        }

        CrumpledFold { crease, own: own / weights }
    }
}
