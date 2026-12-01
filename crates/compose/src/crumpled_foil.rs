//! Crumpled foil: soft dark creases at three sizes, each fold rising from its creases to a ridge, under broad light and shade

use texturecraft_geom::glam::Vec2;
use texturecraft_texel::noise;

use crate::crumpled_fold::CrumpledFold;
use crate::organic::smoothstep;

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

/// The lowest a fold stands (of 1)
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
        let fold = CrumpledFold::at(if index == 0 { bent } else { finer }, cells, seed ^ FOLD_SALTS[index], period);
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
