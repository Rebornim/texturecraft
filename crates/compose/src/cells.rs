//! Cells, Cell outlines, Faint cells and Cell patches: one cell around each jittered point of a lattice, cells across per repeat

use texturecraft_geom::glam::Vec2;
use texturecraft_texel::noise;

use crate::organic::smoothstep;
use crate::pattern_look::wrap;

/// How fast Cells darken away from their point: 1 − FALLOFF × distance^FALLOFF_POWER (distance in cells)
const FALLOFF: f32 = 0.7;
const FALLOFF_POWER: f32 = 2.5;

/// The half width (in cells) of an outline at Width 0, and how much each step of Width adds
const OUTLINE_HALF_WIDTH: f32 = 0.0142;
const OUTLINE_HALF_WIDTH_PER_STEP: f32 = 0.061;

/// How far (in cells) an outline's edge fades either side, so it doesn't break into steps when drawn coarsely
const OUTLINE_SOFTNESS: f32 = 0.008;

/// The tone in the middle of a faint line at Darkness 0, fading to white over 1.5 times an outline's half width (about a texel at the default resolution and scale, so it doesn't break into dots); Darkness 1 takes the middle to black
const FAINT_LINE_TONE: f32 = 0.75;

/// How much lighter than that a faint line can be, at random per edge; none at Darkness 1, where every line is black
const FAINT_LINE_LIGHTENING: f32 = 0.8;

/// Salt of each edge's random lightening
const EDGE_SALT: i32 = 3;

/// Salt of each cell's random tone, apart from its point's
const PATCH_TONE_SALT: i32 = 2;

/// What a look draws from its cells
pub(crate) enum CellsLook {
    /// Bright round cells, darker where they meet
    Round,
    /// White cells with black outlines `width` steps wide
    Outlines { width: f32 },
    /// White cells with thin lines, `darkness` 0 (light grey) to 1 (black)
    Faint { darkness: f32 },
    /// A flat random tone per cell
    Patches,
}

impl CellsLook {
    /// The look at `point` (in cells, one per repeat), meeting itself every `period` cells when given
    pub(crate) fn value(&self, point: Vec2, seed: u32, period: Option<u32>) -> f32 {
        let nearest = Nearest::find(point, seed, period);
        match *self {
            CellsLook::Round => (1.0 - FALLOFF * nearest.offset.length().powf(FALLOFF_POWER)).clamp(0.0, 1.0),
            CellsLook::Outlines { width } => {
                let edge = OUTLINE_HALF_WIDTH + OUTLINE_HALF_WIDTH_PER_STEP * width;
                smoothstep(edge - OUTLINE_SOFTNESS, edge + OUTLINE_SOFTNESS, nearest.edge(point, seed, period).distance)
            }
            CellsLook::Faint { darkness } => {
                let edge = nearest.edge(point, seed, period);
                let lightening = FAINT_LINE_LIGHTENING * (1.0 - darkness) * edge.random(seed);
                let line = 1.0 - (1.0 - FAINT_LINE_TONE * (1.0 - darkness)) * (1.0 - lightening);
                line + (1.0 - line) * smoothstep(0.0, OUTLINE_HALF_WIDTH * 1.5, edge.distance)
            }
            CellsLook::Patches => noise::cell_hash(nearest.cell.0, nearest.cell.1, PATCH_TONE_SALT, seed),
        }
    }
}

/// The lattice cell holding the point nearest a point being drawn
struct Nearest {
    /// Its lattice position, unwrapped
    lattice: (i32, i32),
    /// Its lattice position brought into the period, which names its random values
    cell: (i32, i32),
    /// From the point being drawn to the cell's point, in cells
    offset: Vec2,
}

impl Nearest {
    fn find(point: Vec2, seed: u32, period: Option<u32>) -> Nearest {
        let (column, row) = (point.x.floor() as i32, point.y.floor() as i32);
        let mut nearest = Nearest { lattice: (column, row), cell: (wrap(column, period), wrap(row, period)), offset: Vec2::splat(f32::MAX) };
        for down in -1..=1 {
            for across in -1..=1 {
                let lattice = (column.wrapping_add(across), row.wrapping_add(down));
                let offset = cell_point(lattice, seed, period) - point;
                if offset.length_squared() < nearest.offset.length_squared() {
                    nearest = Nearest { lattice, cell: (wrap(lattice.0, period), wrap(lattice.1, period)), offset };
                }
            }
        }
        nearest
    }

    /// The nearest edge of this cell to the point being drawn, where its point and a neighbour's are equally near
    fn edge(&self, point: Vec2, seed: u32, period: Option<u32>) -> Edge {
        let mut nearest = Edge { distance: f32::MAX, cells: [self.cell; 2] };
        for down in -2..=2 {
            for across in -2..=2 {
                let lattice = (self.lattice.0.wrapping_add(across), self.lattice.1.wrapping_add(down));
                if lattice == self.lattice {
                    continue;
                }
                let offset = cell_point(lattice, seed, period) - point;
                let between = offset - self.offset;
                if let Some(direction) = between.try_normalize() {
                    let distance = (0.5 * (self.offset + offset)).dot(direction);
                    if distance < nearest.distance {
                        nearest = Edge { distance, cells: [self.cell, (wrap(lattice.0, period), wrap(lattice.1, period))] };
                    }
                }
            }
        }
        nearest
    }
}

/// An edge between two cells
struct Edge {
    /// From the point being drawn, in cells
    distance: f32,
    /// The two cells it parts, brought into the period
    cells: [(i32, i32); 2],
}

impl Edge {
    /// A random value 0..1 of the edge, the same from either cell
    fn random(&self, seed: u32) -> f32 {
        let [first, second] = self.cells;
        let (low, high) = if first <= second { (first, second) } else { (second, first) };
        noise::cell_hash(low.0.wrapping_mul(0x01F3).wrapping_add(high.0), low.1.wrapping_mul(0x01F3).wrapping_add(high.1), EDGE_SALT, seed)
    }
}

/// The jittered point of the lattice cell at `lattice`, anywhere inside it
fn cell_point(lattice: (i32, i32), seed: u32, period: Option<u32>) -> Vec2 {
    let (column, row) = (wrap(lattice.0, period), wrap(lattice.1, period));
    Vec2::new(lattice.0 as f32 + noise::cell_hash(column, row, 0, seed), lattice.1 as f32 + noise::cell_hash(column, row, 1, seed))
}
