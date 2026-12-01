//! A field of folds, one around each jittered lattice point, as Crumpled foil draws it at each of its sizes

use texturecraft_geom::glam::Vec2;
use texturecraft_texel::noise;

use crate::pattern_look::wrap;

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
        let (column, row) = (point.x.floor() as i32, point.y.floor() as i32);

        let random = |lattice_column: i32, lattice_row: i32, salt: i32| {
            noise::cell_hash(wrap(lattice_column, lattice_period), wrap(lattice_row, lattice_period), salt, seed)
        };
        let offset_to = |lattice_column: i32, lattice_row: i32| {
            Vec2::new(lattice_column as f32 + random(lattice_column, lattice_row, 0), lattice_row as f32 + random(lattice_column, lattice_row, 1)) - point
        };

        // The nearest point lies in the 3 × 3 cells around; its creases can be with points two cells farther from it
        let mut nearest = (column, row, Vec2::splat(f32::MAX));
        for down in -1..=1 {
            for across in -1..=1 {
                let (lattice_column, lattice_row) = (column.wrapping_add(across), row.wrapping_add(down));
                let offset = offset_to(lattice_column, lattice_row);
                if offset.length_squared() < nearest.2.length_squared() {
                    nearest = (lattice_column, lattice_row, offset);
                }
            }
        }

        // Each crease is where a neighbour's point is as near as the nearest's: the distance to it is along the line between the two points
        let (mut crease, mut own, mut weights) = (f32::MAX, 0.0, 0.0);
        for down in -2..=2 {
            for across in -2..=2 {
                let (lattice_column, lattice_row) = (nearest.0.wrapping_add(across), nearest.1.wrapping_add(down));
                let (offset, height) = (offset_to(lattice_column, lattice_row), random(lattice_column, lattice_row, HEIGHT_SALT));
                let distance = if across == 0 && down == 0 {
                    0.0
                } else {
                    let length = (offset - nearest.2).length().max(1e-6);
                    let distance = (offset.length_squared() - nearest.2.length_squared()) / (2.0 * length);
                    crease = crease.min(distance);
                    distance
                };
                let weight = (-distance / BLEND).exp();
                own += weight * height;
                weights += weight;
            }
        }
        CrumpledFold { crease, own: own / weights }
    }
}
