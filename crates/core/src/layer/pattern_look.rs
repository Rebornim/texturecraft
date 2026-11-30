use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

use super::ProceduralKind;

/// A pattern's own controls beyond the ones every pattern shares, for the kinds drawn to tile: their scale is a whole number of repeats, so they meet themselves seamlessly at the edges of every repeat
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum PatternLook {
    /// Clouds, Soft clouds and Dark clouds
    Clouds {
        /// How far a broad wave pushes the clouds around, 0 (none) to 1
        #[serde(default)]
        disorder: f32,
    },
    /// Fine noise: soft round blots of tone
    Noise {
        /// How far a broad wave pushes the blots around, 0 (none) to 1
        #[serde(default)]
        disorder: f32,
    },
    /// Hammered: round dents packed edge to edge
    Hammered {
        /// How deep the dents go, 0 (flat) to 1 (from the top of the range to the bottom)
        #[serde(default = "PatternLook::default_depth")]
        depth: f32,
    },
    /// Crumpled foil: no controls beyond the shared ones
    CrumpledFoil,
    /// Brushed: rows of random tone streaked along their length
    Brushed {
        /// Tone changes along each row per repeat
        #[serde(default = "PatternLook::default_streaks")]
        streaks: u32,
        /// Rows per repeat
        #[serde(default = "PatternLook::default_rows")]
        rows: u32,
        /// How much of each step along a row is blended, 0 (hard steps) to 1 (a blend from one tone's middle to the next)
        #[serde(default = "PatternLook::default_smoothness")]
        smoothness: f32,
        /// The blend's curve, 0 (straight) to 1 (eased at both ends)
        #[serde(default = "PatternLook::default_easing")]
        easing: f32,
        /// Runs the rows down instead of across
        #[serde(default)]
        vertical: bool,
    },
}

impl PatternLook {
    /// The scales of the Clouds family (repeats per projection unit)
    const CLOUDS_SCALES: RangeInclusive<u32> = 1..=8;

    /// The scales of Fine noise: one blot cell per repeat, so the scale is the count across
    const NOISE_SCALES: RangeInclusive<u32> = 1..=32;
    const NOISE_SCALE: u32 = 16;

    /// The scales of Brushed: whole repeats of its rows and streaks
    const BRUSHED_SCALES: RangeInclusive<u32> = 1..=16;

    /// The range of Brushed's streak and row counts
    pub const BRUSHED_COUNTS: RangeInclusive<u32> = 1..=512;

    /// The scales of Hammered: whole repeats of its dents
    const HAMMERED_SCALES: RangeInclusive<u32> = 1..=32;
    const HAMMERED_SCALE: u32 = 2;

    /// The scales of Crumpled foil: whole repeats of its facets
    const CRUMPLED_FOIL_SCALES: RangeInclusive<u32> = 1..=16;

    fn default_depth() -> f32 {
        0.5
    }

    fn default_streaks() -> u32 {
        4
    }

    fn default_rows() -> u32 {
        256
    }

    fn default_smoothness() -> f32 {
        1.0
    }

    fn default_easing() -> f32 {
        0.5
    }

    /// The look a pattern of `kind` starts with, or None when the kind has none
    pub fn default_for(kind: ProceduralKind) -> Option<PatternLook> {
        match kind {
            ProceduralKind::Clouds | ProceduralKind::SoftClouds | ProceduralKind::DarkClouds => Some(PatternLook::Clouds { disorder: 0.0 }),
            ProceduralKind::Noise => Some(PatternLook::Noise { disorder: 0.0 }),
            ProceduralKind::Hammered => Some(PatternLook::Hammered { depth: PatternLook::default_depth() }),
            ProceduralKind::CrumpledFoil => Some(PatternLook::CrumpledFoil),
            ProceduralKind::Brushed => Some(PatternLook::Brushed {
                streaks: PatternLook::default_streaks(),
                rows: PatternLook::default_rows(),
                smoothness: PatternLook::default_smoothness(),
                easing: PatternLook::default_easing(),
                vertical: false,
            }),
            _ => None,
        }
    }

    /// Whether `kind` only exists with a look: kinds added with their look have no earlier drawing to keep
    pub fn required_by(kind: ProceduralKind) -> bool {
        matches!(kind, ProceduralKind::SoftClouds | ProceduralKind::DarkClouds | ProceduralKind::CrumpledFoil)
    }

    /// The whole-number scales a pattern of `kind` takes with its look, None when the kind has no look
    pub fn scales(kind: ProceduralKind) -> Option<RangeInclusive<u32>> {
        PatternLook::default_for(kind).map(|look| match look {
            PatternLook::Clouds { .. } => PatternLook::CLOUDS_SCALES,
            PatternLook::Noise { .. } => PatternLook::NOISE_SCALES,
            PatternLook::Hammered { .. } => PatternLook::HAMMERED_SCALES,
            PatternLook::Brushed { .. } => PatternLook::BRUSHED_SCALES,
            PatternLook::CrumpledFoil => PatternLook::CRUMPLED_FOIL_SCALES,
        })
    }

    /// The scale a pattern of `kind` starts at with its look
    pub fn default_scale(kind: ProceduralKind) -> Option<u32> {
        PatternLook::default_for(kind).map(|look| match look {
            PatternLook::Clouds { .. } => *PatternLook::CLOUDS_SCALES.start(),
            PatternLook::Noise { .. } => PatternLook::NOISE_SCALE,
            PatternLook::Hammered { .. } => PatternLook::HAMMERED_SCALE,
            PatternLook::Brushed { .. } => *PatternLook::BRUSHED_SCALES.start(),
            PatternLook::CrumpledFoil => *PatternLook::CRUMPLED_FOIL_SCALES.start(),
        })
    }

    /// Whether this look holds the controls of `kind`
    pub fn fits(&self, kind: ProceduralKind) -> bool {
        PatternLook::default_for(kind).is_some_and(|default| std::mem::discriminant(&default) == std::mem::discriminant(self))
    }

    /// This look with every control in range (a saved project is hostile input)
    pub fn clamped(&self) -> PatternLook {
        let unit = |value: f32| if value.is_finite() { value.clamp(0.0, 1.0) } else { 0.0 };
        let count = |value: u32| value.clamp(*PatternLook::BRUSHED_COUNTS.start(), *PatternLook::BRUSHED_COUNTS.end());
        match *self {
            PatternLook::Clouds { disorder } => PatternLook::Clouds { disorder: unit(disorder) },
            PatternLook::Noise { disorder } => PatternLook::Noise { disorder: unit(disorder) },
            PatternLook::Hammered { depth } => PatternLook::Hammered { depth: unit(depth) },
            PatternLook::CrumpledFoil => PatternLook::CrumpledFoil,
            PatternLook::Brushed { streaks, rows, smoothness, easing, vertical } => {
                PatternLook::Brushed { streaks: count(streaks), rows: count(rows), smoothness: unit(smoothness), easing: unit(easing), vertical }
            }
        }
    }
}
