//! Smooth noise: layers of tiling gradient noise, each twice as fine as the last and squashed down a whole number of times more, so it still tiles

use texturecraft_core::PatternLook;
use texturecraft_geom::glam::Vec2;
use texturecraft_texel::noise;

/// Each layer's weight against the one before
const ROUGHNESS: f32 = 0.5;

/// How far the summed noise spreads around mid grey (fitted to the reference's tone spread at 24 noise cells across)
const GAIN: f32 = 1.3;

/// The most a layer is squashed: past it, a layer's streaks are finer than a texel at any useful scale
const MOST_SQUASHED: u32 = 128;

/// The seed step between layers, so their lattices don't line up
const LAYER_SEED_STRIDE: u32 = 31;

/// Smooth noise at `point` (in noise cells: one per repeat) with `detail` layers, each squashed `stretch` times more than the last (coarse blots, fine streaks), meeting itself every `period` cells when given
pub(crate) fn value(point: Vec2, detail: u32, stretch: u32, seed: u32, period: Option<u32>) -> f32 {
    let counts = PatternLook::SMOOTH_NOISE_COUNTS;
    let (detail, stretch) = (detail.clamp(*counts.start(), *counts.end()), stretch.clamp(*counts.start(), *counts.end()));

    let (mut sum, mut amplitude, mut total, mut squash) = (0.0, 1.0, 0.0, 1);
    for layer in 0..detail {
        squash = (squash * stretch).min(MOST_SQUASHED);
        let across = 1u32 << layer;
        let down = across * squash;
        let periods = [period.map(|cells| cells.saturating_mul(across)), period.map(|cells| cells.saturating_mul(down))];
        let at = [point.x * across as f32, point.y * down as f32];
        sum += amplitude * (noise::tiled_gradient_by_axis(at, periods, seed.wrapping_add(layer * LAYER_SEED_STRIDE)) - 0.5);
        total += amplitude;
        amplitude *= ROUGHNESS;
    }

    (sum / total * GAIN + 0.5).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How much faster the noise changes down than across: the mean change over a small step down divided by the mean change over the same step across
    fn streakiness(detail: u32, stretch: u32) -> f32 {
        let (step, side) = (1e-3, 64);
        let (mut down, mut across) = (0.0, 0.0);
        for y in 0..side {
            for x in 0..side {
                let point = Vec2::new(x as f32 + 0.31, y as f32 + 0.17) / side as f32 * 4.0;
                let here = value(point, detail, stretch, 5, Some(4));
                down += (value(point + Vec2::new(0.0, step), detail, stretch, 5, Some(4)) - here).abs();
                across += (value(point + Vec2::new(step, 0.0), detail, stretch, 5, Some(4)) - here).abs();
            }
        }
        down / across
    }

    #[test]
    fn stretch_draws_the_finer_layers_in_longer_streaks() {
        // The coarse layer stays a blot; each finer layer is squashed more, so more layers streak harder
        assert!(streakiness(4, 3) > 2.0 * streakiness(1, 3), "{} vs {}", streakiness(4, 3), streakiness(1, 3));
    }
}
