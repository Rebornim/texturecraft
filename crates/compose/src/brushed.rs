//! Brushed: fine hairlines along the brushing, each a little lighter or darker than the metal, rooted in a lattice of rows; long lines come from long lattice cells, never from searching farther

use texturecraft_geom::glam::Vec2;
use texturecraft_texel::noise;

use crate::pattern_look::{lattice_cell, lattice_feature};

/// Hairlines rooted in each lattice cell
const LINES_PER_CELL: u32 = 3;

/// How much shorter than its cell a hairline may be, as a share of the cell
const LENGTH_SPREAD: f32 = 0.5;

/// A hairline's half width (in rows) and how much wider each one may be
const HALF_WIDTH: f32 = 0.25;
const WIDTH_SPREAD: f32 = 0.35;

/// The share of a hairline's length over which it fades in at its head and out at its tail
const FADE: f32 = 0.3;

/// How far the hairlines and the slow tone of the rows move the tone around mid grey
const CONTRAST: f32 = 0.9;
const ROW_TONE: f32 = 0.5;

/// Rows per wave of the slow tone that runs across the rows, so long hairlines carry
const ROWS_PER_TONE_WAVE: u32 = 4;

/// Salts of each hairline's second three random values and of the rows' slow tone
const SHAPE_SALT: u32 = 0x3A;
const ROW_TONE_SALT: u32 = 0x61;

/// The settings of Brushed's look (see [`texturecraft_core::PatternLook::Brushed`])
pub(crate) struct Brushed {
    pub length: f32,
    pub rows: u32,
    pub vertical: bool,
}

impl Brushed {
    /// Brushed at `point` (in repeats), meeting itself every `period` repeats when given
    pub(crate) fn value(&self, point: Vec2, seed: u32, period: Option<u32>) -> f32 {
        let point = if self.vertical { Vec2::new(point.y, point.x) } else { point };
        let rows = self.rows.max(1);

        // Whole lattice cells per repeat along the brushing, each as long as a hairline may be, rounded half up as the WGSL does
        let cells_along = (1.0 / self.length.max(f32::MIN_POSITIVE) + 0.5).floor().clamp(1.0, u16::MAX as f32) as u32;
        let periods = [period.map(|repeats| repeats.saturating_mul(rows)), period.map(|repeats| repeats.saturating_mul(cells_along))];
        let ((ia, fa), (ib, fb)) = (lattice_cell(point.y * rows as f32), lattice_cell(point.x * cells_along as f32));

        // A hairline rooted in this cell or the one behind it along the brushing, in this row or the rows either side
        let mut lines = 0.0;
        for db in [0, -1] {
            for da in -1..=1 {
                let cell = [ia.wrapping_add(da), ib.wrapping_add(db)];
                for line in 1..=LINES_PER_CELL {
                    let [across, root, tone] = lattice_feature(cell, seed, periods, line);
                    let [shortness, _, width] = lattice_feature(cell, seed ^ SHAPE_SALT, periods, line);
                    let along = (fb - db as f32 - root) / (1.0 - LENGTH_SPREAD * shortness);
                    let off = da as f32 + across - fa;
                    lines += (tone - 0.5) * profile(off, HALF_WIDTH + WIDTH_SPREAD * width) * fade(along);
                }
            }
        }

        let row_waves = (rows / ROWS_PER_TONE_WAVE).max(1);
        let tone_periods = [period, period.map(|repeats| repeats.saturating_mul(row_waves))];
        let row_tone = noise::tiled_gradient_by_axis([point.x, point.y * row_waves as f32], tone_periods, seed ^ ROW_TONE_SALT) - 0.5;
        (0.5 + CONTRAST * (lines + ROW_TONE * row_tone)).clamp(0.0, 1.0)
    }
}

/// The quintic ease, flat at both ends
fn ease(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

/// Across a hairline: 1 on its centre line, easing to 0 at `half_width` rows either side
fn profile(off: f32, half_width: f32) -> f32 {
    ease((1.0 - off.abs() / half_width).clamp(0.0, 1.0))
}

/// Along a hairline: 0 outside 0..1, easing in over its head and out over its tail
fn fade(along: f32) -> f32 {
    ease((along / FADE).clamp(0.0, 1.0)) * ease(((1.0 - along) / FADE).clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The mean tone change over a small step along the brushing divided by the same step across it
    fn streakiness(length: f32) -> f32 {
        let brushed = Brushed { length, rows: 64, vertical: false };
        let (side, step) = (48, 0.25 / 64.0);
        let (mut along, mut across) = (0.0, 0.0);
        for index in 0..side * side {
            let point = Vec2::new((index % side) as f32 + 0.37, (index / side) as f32 + 0.61) / side as f32;
            let here = brushed.value(point, 3, Some(1));
            along += (brushed.value(point + Vec2::new(step, 0.0), 3, Some(1)) - here).abs();
            across += (brushed.value(point + Vec2::new(0.0, step), 3, Some(1)) - here).abs();
        }
        across / along
    }

    #[test]
    fn hairlines_run_along_the_brushing_longer_at_a_longer_length() {
        assert!(streakiness(1.0) > 4.0, "long hairlines: {}", streakiness(1.0));
        assert!(streakiness(1.0) > 2.0 * streakiness(0.05), "{} vs {}", streakiness(1.0), streakiness(0.05));
    }
}
