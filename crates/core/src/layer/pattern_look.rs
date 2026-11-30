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
}

impl PatternLook {
    /// The scales of the Clouds family (repeats per projection unit)
    const CLOUDS_SCALES: RangeInclusive<u32> = 1..=8;

    /// The look a pattern of `kind` starts with, or None when the kind has none
    pub fn default_for(kind: ProceduralKind) -> Option<PatternLook> {
        match kind {
            ProceduralKind::Clouds | ProceduralKind::SoftClouds | ProceduralKind::DarkClouds => Some(PatternLook::Clouds { disorder: 0.0 }),
            _ => None,
        }
    }

    /// Whether `kind` only exists with a look: kinds added with their look have no earlier drawing to keep
    pub fn required_by(kind: ProceduralKind) -> bool {
        matches!(kind, ProceduralKind::SoftClouds | ProceduralKind::DarkClouds)
    }

    /// The whole-number scales a pattern of `kind` takes with its look, None when the kind has no look
    pub fn scales(kind: ProceduralKind) -> Option<RangeInclusive<u32>> {
        PatternLook::default_for(kind).map(|look| match look {
            PatternLook::Clouds { .. } => PatternLook::CLOUDS_SCALES,
        })
    }

    /// The scale a pattern of `kind` starts at with its look: the smallest it takes
    pub fn default_scale(kind: ProceduralKind) -> Option<u32> {
        PatternLook::scales(kind).map(|scales| *scales.start())
    }

    /// Whether this look holds the controls of `kind`
    pub fn fits(&self, kind: ProceduralKind) -> bool {
        PatternLook::default_for(kind).is_some_and(|default| std::mem::discriminant(&default) == std::mem::discriminant(self))
    }

    /// This look with every control in range (a saved project is hostile input)
    pub fn clamped(&self) -> PatternLook {
        let unit = |value: f32| if value.is_finite() { value.clamp(0.0, 1.0) } else { 0.0 };
        match *self {
            PatternLook::Clouds { disorder } => PatternLook::Clouds { disorder: unit(disorder) },
        }
    }
}
