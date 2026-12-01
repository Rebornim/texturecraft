//! Cells, Cell outlines, Faint cells and Cell patches: one cell around each jittered point of a lattice, cells across per repeat

use texturecraft_geom::glam::Vec2;
use texturecraft_texel::noise;

use crate::nearest_cell::NearestCell;
use crate::organic::smoothstep;

/// How fast Cells darken away from their point: 1 − FALLOFF × distance^FALLOFF_POWER (distance in cells)
const FALLOFF: f32 = 0.7;
const FALLOFF_POWER: f32 = 2.5;

/// The half width (in cells) of an outline at Width 0, and how much each step of Width adds
const OUTLINE_HALF_WIDTH: f32 = 0.0142;
const OUTLINE_HALF_WIDTH_PER_STEP: f32 = 0.061;

/// How far (in cells) an outline's edge fades either side, so it doesn't break into steps when drawn coarsely
const OUTLINE_SOFTNESS: f32 = 0.008;

/// How dark a faint line is at Darkness ½, at random per edge: FAINT_LIGHTEST + FAINT_SPREAD × random^FAINT_CURVE, so most edges are light and a few dark
const FAINT_LIGHTEST: f32 = 0.04;
const FAINT_SPREAD: f32 = 0.34;
const FAINT_CURVE: f32 = 1.5;

/// A faint line also darkens and lightens along its length, by a wave of FAINT_WAVES per cell: × (1 − FAINT_WANDER + 2 × FAINT_WANDER × wave)
const FAINT_WAVES: u32 = 2;
const FAINT_WANDER: f32 = 0.6;

/// The half width (in cells) of a faint line, and how far its edge fades either side, so a light line stays a crisp thread
const FAINT_HALF_WIDTH: f32 = 0.0132;
const FAINT_SOFTNESS: f32 = 0.004;

/// Salt of each cell's random tone, apart from its point's
const PATCH_TONE_SALT: i32 = 2;

/// What a look draws from its cells
pub(crate) enum CellsLook {
    /// Bright round cells, darker where they meet
    Round,
    /// White cells with black outlines `width` steps wide
    Outlines { width: f32 },
    /// White cells with thin lines of random darkness per edge, `darkness` 0 (half as dark as at ½) to 1 (every line black)
    Faint { darkness: f32 },
    /// A flat random tone per cell
    Patches,
}

impl CellsLook {
    /// The look at `point` (in cells, one per repeat), meeting itself every `period` cells when given
    pub(crate) fn value(&self, point: Vec2, seed: u32, period: Option<u32>) -> f32 {
        let nearest = NearestCell::find(point, seed, period);
        match *self {
            CellsLook::Round => (1.0 - FALLOFF * nearest.offset.length().powf(FALLOFF_POWER)).clamp(0.0, 1.0),
            CellsLook::Outlines { width } => {
                let edge = OUTLINE_HALF_WIDTH + OUTLINE_HALF_WIDTH_PER_STEP * width;
                smoothstep(edge - OUTLINE_SOFTNESS, edge + OUTLINE_SOFTNESS, nearest.edge(point, seed, period).distance)
            }
            CellsLook::Faint { darkness } => {
                let edge = nearest.edge(point, seed, period);
                let wave = noise::tiled_gradient((point * FAINT_WAVES as f32).to_array(), period.map(|cells| cells.saturating_mul(FAINT_WAVES)), seed);
                let own = (FAINT_LIGHTEST + FAINT_SPREAD * edge.random(seed).powf(FAINT_CURVE)) * (1.0 - FAINT_WANDER + 2.0 * FAINT_WANDER * wave);
                let line = if darkness < 0.5 { own * (0.5 + darkness) } else { own + (1.0 - own) * (2.0 * darkness - 1.0) };
                1.0 - line * (1.0 - smoothstep(FAINT_HALF_WIDTH - FAINT_SOFTNESS, FAINT_HALF_WIDTH + FAINT_SOFTNESS, edge.distance))
            }
            CellsLook::Patches => noise::cell_hash(nearest.cell.0, nearest.cell.1, PATCH_TONE_SALT, seed),
        }
    }
}
