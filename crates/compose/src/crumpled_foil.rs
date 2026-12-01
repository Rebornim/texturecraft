//! Crumpled foil: soft dark creases at three sizes, each fold rising from its creases to a ridge, under broad light and shade

use texturecraft_geom::glam::Vec2;
use texturecraft_texel::noise;

use crate::organic::smoothstep;
use crate::pattern_look::wrap;

/// How far (in repeats) a wave of WARP_CELLS per repeat bends the whole fold field, and how far one of FINE_WARP_CELLS bends the finer folds
const WARP_CELLS: u32 = 3;
const WARP: f32 = 0.08;
const FINE_WARP_CELLS: u32 = 7;
const FINE_WARP: f32 = 0.07;

/// The three sizes of fold: cells per repeat and weight. The largest two rise straight from their creases; the finest only rounds its creases
const FOLDS: [(u32, f32); 3] = [(4, 1.0), (7, 0.6), (15, 0.24)];

/// The largest folds drop a little more right at their creases, over this distance (cells)
const LIP: f32 = 0.08;
const LIP_WIDTH: f32 = 0.07;

/// The finest folds' crease: its half width (cells) and how high the fold around it stands
const SOFT_WIDTH: f32 = 0.2;
const SOFT_HEIGHT: f32 = 0.6;

/// How softly a fold's own height blends into its neighbour's across a crease (cells), and the lowest a fold stands (of 1)
const BLEND: f32 = 0.05;
const LOWEST_FOLD: f32 = 0.25;

/// The finer folds come and go with a wave of MASK_CELLS per repeat: never below MASK_FLOOR, fully there above MASK_RANGE's end
const MASK_CELLS: u32 = 4;
const MASK_FLOOR: f32 = 0.2;
const MASK_RANGE: [f32; 2] = [0.35, 0.65];

/// Broad light and shade from a wave of SHADE_CELLS per repeat: the height times (1 − SHADE) + 2 × SHADE × wave
const SHADE_CELLS: u32 = 2;
const SHADE: f32 = 0.85;

/// The tone: TONE_SCALE × height^TONE_CURVE, fitted over many seeds to a mean of 0.21 and a spread of 0.159
const TONE_SCALE: f32 = 1.7017;
const TONE_CURVE: f32 = 1.3462;

const WARP_ACROSS_SALT: u32 = 0x3C6E_F372;
const WARP_DOWN_SALT: u32 = 0xA54F_F53A;
const FINE_WARP_ACROSS_SALT: u32 = 0x510E_527F;
const FINE_WARP_DOWN_SALT: u32 = 0x9B05_688C;
const SHADE_SALT: u32 = 0x1F83_D9AB;
const FOLD_SALTS: [u32; 3] = [0, 0x5BE0_CD19, 0x6A09_E667];
const MASK_SALTS: [u32; 3] = [0, 0xBB67_AE85, 0x3C6E_F373];

/// Crumpled foil at `point` (in repeats), meeting itself every `period` repeats when given
pub(crate) fn value(point: Vec2, seed: u32, period: Option<u32>) -> f32 {
    let bend =
        |cells: u32, across: u32, down: u32| Vec2::new(wave(point, cells, seed ^ across, period), wave(point, cells, seed ^ down, period)) - Vec2::splat(0.5);
    let bent = point + bend(WARP_CELLS, WARP_ACROSS_SALT, WARP_DOWN_SALT) * WARP;
    let finer = bent + bend(FINE_WARP_CELLS, FINE_WARP_ACROSS_SALT, FINE_WARP_DOWN_SALT) * FINE_WARP;

    let mut height = 0.0;
    for (index, (cells, weight)) in FOLDS.into_iter().enumerate() {
        let fold = Fold::at(if index == 0 { bent } else { finer }, cells, seed ^ FOLD_SALTS[index], period);
        let mut stands = LOWEST_FOLD + (1.0 - LOWEST_FOLD) * fold.own;
        if index > 0 {
            let showing = smoothstep(MASK_RANGE[0], MASK_RANGE[1], wave(point, MASK_CELLS, seed ^ MASK_SALTS[index], period));
            stands *= MASK_FLOOR + (1.0 - MASK_FLOOR) * showing;
        }
        height += weight
            * stands
            * match index {
                0 => fold.crease + LIP * (1.0 - (-fold.crease / LIP_WIDTH).exp()),
                1 => fold.crease,
                _ => SOFT_HEIGHT * (1.0 - (-(fold.crease / SOFT_WIDTH).powi(2)).exp()),
            };
    }
    let height = (height * (1.0 - SHADE + 2.0 * SHADE * wave(point, SHADE_CELLS, seed ^ SHADE_SALT, period))).max(0.0);
    (TONE_SCALE * height.powf(TONE_CURVE)).min(1.0)
}

/// Gradient noise of `cells` per repeat at `point` (in repeats), about 0..1
fn wave(point: Vec2, cells: u32, seed: u32, period: Option<u32>) -> f32 {
    noise::tiled_gradient((point * cells as f32).to_array(), period.map(|repeats| repeats.saturating_mul(cells)), seed)
}

/// What a field of folds (one around each jittered lattice point) gives a point
struct Fold {
    /// How far (in cells) the point is from the nearest crease, where two folds meet
    crease: f32,
    /// The fold's own random height 0..1, blended softly into its neighbours' across the creases
    own: f32,
}

impl Fold {
    fn at(point: Vec2, cells: u32, seed: u32, period: Option<u32>) -> Fold {
        let lattice_period = period.map(|repeats| repeats.saturating_mul(cells));
        let point = point * cells as f32;
        let (column, row) = (point.x.floor() as i32, point.y.floor() as i32);

        let point_at = |lattice_column: i32, lattice_row: i32| {
            let (cell_column, cell_row) = (wrap(lattice_column, lattice_period), wrap(lattice_row, lattice_period));
            let random = |salt: i32| noise::cell_hash(cell_column, cell_row, salt, seed);
            (Vec2::new(lattice_column as f32 + random(0), lattice_row as f32 + random(1)) - point, random(2))
        };

        // The nearest point lies in the 3 × 3 cells around; its creases can be with points two cells farther from it
        let mut nearest = (column, row, Vec2::splat(f32::MAX));
        for down in -1..=1 {
            for across in -1..=1 {
                let (lattice_column, lattice_row) = (column.wrapping_add(across), row.wrapping_add(down));
                let (offset, _) = point_at(lattice_column, lattice_row);
                if offset.length_squared() < nearest.2.length_squared() {
                    nearest = (lattice_column, lattice_row, offset);
                }
            }
        }

        // Each crease is where a neighbour's point is as near as the nearest's: the distance to it is along the line between the two points
        let (mut crease, mut own, mut weights) = (f32::MAX, 0.0, 0.0);
        for down in -2..=2 {
            for across in -2..=2 {
                let (offset, height) = point_at(nearest.0.wrapping_add(across), nearest.1.wrapping_add(down));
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
        Fold { crease, own: own / weights }
    }
}
