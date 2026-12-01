//! Brushed: rows of random tone, each blended along its length from one tone to the next at its own random places

use texturecraft_geom::glam::Vec2;
use texturecraft_texel::noise;

use crate::pattern_look::wrap;

/// Salts of each step's tone and of each row's shift along its length
const TONE_SALT: i32 = 0;
const ROW_SHIFT_SALT: i32 = 1;

/// The settings of Brushed's look (see [`texturecraft_core::PatternLook::Brushed`])
pub(crate) struct Brushed {
    pub streaks: u32,
    pub rows: u32,
    pub smoothness: f32,
    pub easing: f32,
    pub vertical: bool,
}

impl Brushed {
    /// Brushed at `point` (in repeats), meeting itself every `period` repeats when given
    pub(crate) fn value(&self, point: Vec2, seed: u32, period: Option<u32>) -> f32 {
        let point = if self.vertical { Vec2::new(point.y, point.x) } else { point };
        let row_period = period.map(|repeats| repeats.saturating_mul(self.rows));
        let streak_period = period.map(|repeats| repeats.saturating_mul(self.streaks));
        let row = wrap((point.y * self.rows as f32).floor() as i32, row_period);

        // Tones sit at the middles of the steps along a row, each row's steps shifted by its own random share of a step; between two middles the row blends from one to the next
        let along = point.x * self.streaks as f32 - 0.5 - noise::cell_hash(0, row, ROW_SHIFT_SALT, seed);
        let step = along.floor();
        let between = along - step;
        let blend = if self.smoothness > 0.0 {
            ((between - 0.5) / self.smoothness + 0.5).clamp(0.0, 1.0)
        } else if between < 0.5 {
            0.0
        } else {
            1.0
        };

        // Easing 1 is the quintic curve, flat at both ends, the closest to the target's eased blend
        let curve = blend * blend * blend * (blend * (blend * 6.0 - 15.0) + 10.0);
        let eased = blend + (curve - blend) * self.easing;

        let tone = |offset: i32| noise::cell_hash(wrap((step as i32).wrapping_add(offset), streak_period), row, TONE_SALT, seed);

        // Exactly each tone at the ends of a blend, so a hard step holds one tone right up to the next
        tone(0) * (1.0 - eased) + tone(1) * eased
    }
}
