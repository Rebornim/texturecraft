//! The nearest cell border of a jittered lattice, which cracks and dried splash creases are drawn along

use texturecraft_texel::noise;

use super::super::len;
use super::FAR;

/// The nearest cell border of a jittered lattice at a point
pub(super) struct CrackBorder {
    /// Distance to the border, in cells
    pub(super) distance: f32,
    /// The point's cell
    pub(super) cell: [i32; 2],
    /// The offset from the point to its cell's site
    pub(super) to_site: [f32; 2],
    /// The cell across the nearest border
    neighbour: [i32; 2],
    /// Distance to the cell's own site, in cells
    pub(super) site_distance: f32,
}

impl CrackBorder {
    /// The nearest site over the 3x3 cells round (px, py), then the nearest bisector to it over the 5x5 cells round that site
    pub(super) fn nearest(px: f32, py: f32, seed: u32) -> Self {
        let (ix, iy) = (px.floor() as i32, py.floor() as i32);
        let (fx, fy) = (px - ix as f32, py - iy as f32);

        let (mut best, mut cell, mut to_site) = (FAR, [ix, iy], [0.0f32, 0.0f32]);
        for dj in -1..=1 {
            for di in -1..=1 {
                let candidate = [ix + di, iy + dj];
                let candidate_site = site(candidate, seed);
                let offset = [di as f32 + candidate_site[0] - fx, dj as f32 + candidate_site[1] - fy];
                let squared_distance = offset[0] * offset[0] + offset[1] * offset[1];
                if squared_distance < best {
                    (best, cell, to_site) = (squared_distance, candidate, offset);
                }
            }
        }

        let (mut distance, mut neighbour) = (FAR, cell);
        for dj in -2..=2 {
            for di in -2..=2 {
                if di == 0 && dj == 0 {
                    continue;
                }

                let other = [cell[0] + di, cell[1] + dj];
                let other_site = site(other, seed);
                let offset = [(other[0] - ix) as f32 + other_site[0] - fx, (other[1] - iy) as f32 + other_site[1] - fy];
                let between = [offset[0] - to_site[0], offset[1] - to_site[1]];
                // The distance from the point to the bisector between the two sites
                let bisector_distance =
                    ((to_site[0] + offset[0]) * 0.5 * between[0] + (to_site[1] + offset[1]) * 0.5 * between[1]) / (len(between[0], between[1]) + 1e-9);
                if bisector_distance < distance {
                    (distance, neighbour) = (bisector_distance, other);
                }
            }
        }

        CrackBorder { distance, cell, to_site, neighbour, site_distance: best.sqrt() }
    }

    /// A hash both cells of the border share
    pub(super) fn shared_hash(&self, k: i32, seed: u32) -> f32 {
        let (cell, neighbour) = (self.cell, self.neighbour);
        // Symmetric in the two cells; 3 and 5 tell most directions between them apart, and 100 keeps clear of the per-cell hash slots
        let pair = (cell[0] - neighbour[0]) * 3 + (cell[1] - neighbour[1]) * 5;
        noise::cell_hash(cell[0] + neighbour[0], cell[1] + neighbour[1], 100 + k + pair * pair, seed)
    }
}

/// The jittered site of `cell`, as an offset inside it
fn site(cell: [i32; 2], seed: u32) -> [f32; 2] {
    [noise::cell_hash(cell[0], cell[1], 0, seed), noise::cell_hash(cell[0], cell[1], 1, seed)]
}
