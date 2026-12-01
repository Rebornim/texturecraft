//! Patterns drawn with a look (see [`PatternLook`]): seamless at every whole-number scale, with their kind's own controls

use texturecraft_core::{PatternLook, ProceduralKind};
use texturecraft_geom::glam::Vec2;
use texturecraft_texel::noise;

use crate::brushed::Brushed;
use crate::cells::CellsLook;
use crate::weaves::Weave;
use crate::{clouds, crumpled_foil, fine_noise, hammered};

/// The farthest point (in repeats) a look is drawn at; beyond it a float holds no fraction of a cell, and the densest lattice stays inside `i32`
const FARTHEST: f32 = 1_048_576.0;

/// How far Disorder 1 pushes a point, in repeats of the pattern
const DISORDER_REACH: f32 = 0.05;

/// The value of `kind` drawn with `look` at `point` of its plane (in repeats), meeting itself every `period` repeats when given
pub(crate) fn value(kind: ProceduralKind, look: &PatternLook, point: Vec2, seed: u32, period: Option<u32>) -> f32 {
    // So far out a float can't tell one cell from the next (or isn't a number): every look draws it flat
    let farthest = point.abs().max_element();
    if farthest.is_nan() || farthest > FARTHEST {
        return 0.0;
    }

    match *look {
        PatternLook::Clouds { disorder } => clouds::value(kind, disordered(point, disorder, seed, period), seed, period),
        PatternLook::Noise { disorder } => fine_noise::value(disordered(point, disorder, seed, period), seed, period),
        PatternLook::Hammered { depth } => hammered::value(point, depth, seed, period),
        PatternLook::CrumpledFoil => crumpled_foil::value(point, seed, period),
        PatternLook::Cells => CellsLook::Round.value(point, seed, period),
        PatternLook::CellOutlines { width } => CellsLook::Outlines { width }.value(point, seed, period),
        PatternLook::FaintCells { darkness } => CellsLook::Faint { darkness }.value(point, seed, period),
        PatternLook::CellPatches => CellsLook::Patches.value(point, seed, period),
        PatternLook::Weave { diagonal } => Weave::Fabric.value(point, diagonal, seed, period),
        PatternLook::Twill { diagonal, disorder } => Weave::Twill { disorder }.value(point, diagonal, seed, period),
        PatternLook::StripWeave { diagonal } => Weave::Strips.value(point, diagonal, seed, period),
        PatternLook::BasketWeave { diagonal } => Weave::Basket.value(point, diagonal, seed, period),
        PatternLook::Brushed { streaks, rows, smoothness, easing, vertical } => {
            Brushed { streaks, rows, smoothness, easing, vertical }.value(point, seed, period)
        }
    }
}

/// `index` of a lattice brought into `0..period` when the lattice repeats every `period` cells
pub(crate) fn wrap(index: i32, period: Option<u32>) -> i32 {
    match period.and_then(|period| i32::try_from(period).ok()).filter(|period| *period > 0) {
        Some(period) => index.rem_euclid(period),
        None => index,
    }
}

/// `point` pushed up to `disorder` × [`DISORDER_REACH`] by a wave of one cycle per repeat, so the pattern still tiles
fn disordered(point: Vec2, disorder: f32, seed: u32, period: Option<u32>) -> Vec2 {
    if disorder <= 0.0 {
        return point;
    }

    // Two independent waves, one per axis
    const ACROSS_SALT: u32 = 0x6A09_E667;
    const DOWN_SALT: u32 = 0xBB67_AE85;
    let wave = |salt: u32| noise::tiled_gradient(point.to_array(), period, seed ^ salt) * 2.0 - 1.0;
    point + Vec2::new(wave(ACROSS_SALT), wave(DOWN_SALT)) * disorder * DISORDER_REACH
}
