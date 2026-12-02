//! Patterns drawn with a look (`PatternLook`) on the GPU: one opcode per look family in [`LOOK_OPCODES`], drawn by `composite_looks.wgsl`
//!
//! A look's operation keeps the shared pattern words of `source_operation` (seed, invert, contrast, balance, ramp, projection) with its whole repeats per projection unit in `uv[2]`, and holds the side-table offset of its record in `high[3]` (a float, exact below [`MAX_RECORD_OFFSET`], as the Tile Generator holds its settings). The record's words, read with `look_word` in WGSL:
//!
//! | Word | Holds |
//! |---|---|
//! | [`PERIOD_WORD`] | the repeats after which the look meets itself, 0 when it never does |
//! | [`FIRST_FAMILY_WORD`].. | the family's words: the hidden values of the kind drawn (read from compose's own tables, so both sides draw one preset), then the look's controls, f32 bits or counts in the order the family's WGSL reads them |
//!
//! A look whose family has no WGSL yet lowers to None, so its layer composites on the CPU rather than with its kind's earlier drawing

use std::ops::Range;

use texturecraft_compose::pattern::look_period;
use texturecraft_core::{PatternLook, Procedural, ProceduralKind, Projection};

use super::{Operation, ProceduralInputs};

/// The opcodes of the look families (`ids[1]`): above the extended patterns and the Tile Generator (48..=80), below the GPU port packages (128..)
pub(super) const LOOK_OPCODES: Range<u32> = 81..128;

/// Record word: the repeats after which the look meets itself, 0 when it never does
const PERIOD_WORD: usize = 0;
/// Record word: the family's first word
const FIRST_FAMILY_WORD: usize = 1;

/// The largest record offset `high[3]` holds exactly
const MAX_RECORD_OFFSET: u32 = 1 << 24;

/// How a look family draws one look on the GPU
struct LookLowering {
    /// The family's opcode, in [`LOOK_OPCODES`]
    opcode: u32,
    /// The family's words of the record
    words: Vec<u32>,
}

impl LookLowering {
    /// How `look` of `kind` draws on the GPU, None while its family has no WGSL
    fn of(_kind: ProceduralKind, look: &PatternLook) -> Option<LookLowering> {
        match look {
            PatternLook::Clouds { .. }
            | PatternLook::Noise { .. }
            | PatternLook::Hammered { .. }
            | PatternLook::CrumpledFoil
            | PatternLook::Cells
            | PatternLook::CellOutlines { .. }
            | PatternLook::FaintCells { .. }
            | PatternLook::CellPatches
            | PatternLook::Weave { .. }
            | PatternLook::Twill { .. }
            | PatternLook::StripWeave { .. }
            | PatternLook::BasketWeave { .. }
            | PatternLook::Brushed { .. } => None,
        }
    }

    /// The record's words for a look drawn through a projection that tiles every `period` repeats
    fn record(&self, period: Option<u32>) -> Vec<u32> {
        let mut record = vec![0; FIRST_FAMILY_WORD];
        record[PERIOD_WORD] = period.unwrap_or(0);
        record.extend_from_slice(&self.words);
        record
    }
}

/// Lowers `pattern`'s look into `op` after `source_operation` filled the shared pattern words: Some(false) without a look, Some(true) when the look draws on the GPU, None while its family has no WGSL or its record doesn't fit
pub(super) fn lower(pattern: &Procedural, projection: &Projection, op: &mut Operation, inputs: &mut ProceduralInputs) -> Option<bool> {
    let Some(look) = pattern.active_look() else { return Some(false) };
    let lowering = LookLowering::of(pattern.kind, &look)?;
    let repeats = pattern.look_repeats()?;
    let offset = inputs.pack_words(&lowering.record(look_period(Some(repeats), projection)))?;
    if offset >= MAX_RECORD_OFFSET {
        return None;
    }

    op.ids[1] = lowering.opcode;
    op.uv[2] = repeats as f32;
    op.high[3] = offset as f32;
    Some(true)
}

#[cfg(test)]
mod tests {
    use texturecraft_core::{ChannelKind, Sampling, Source};

    use super::*;

    #[test]
    fn a_pattern_with_a_look_never_composites_as_its_kinds_earlier_drawing() {
        let projections = [Projection::default(), Projection::triplanar()];
        for kind in ProceduralKind::ALL.into_iter().filter(|kind| PatternLook::default_for(*kind).is_some()) {
            for projection in &projections {
                let source = Source::Procedural { pattern: Procedural::with_look(kind), low: [0.0; 3], high: [1.0; 3], ramp: Vec::new() };
                let lowered = super::super::source_operation(
                    Some(&source),
                    projection,
                    Sampling::default(),
                    [0.0; 3],
                    ChannelKind::Color,
                    &mut ProceduralInputs::new(64),
                );

                // Drawn by its family's WGSL, or on the CPU until the family has one
                if let Some(op) = lowered {
                    assert!(LOOK_OPCODES.contains(&op.ids[1]), "{kind:?} through {projection:?} drew opcode {}", op.ids[1]);
                }
            }
        }
    }
}
