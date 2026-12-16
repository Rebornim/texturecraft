//! The alphas a stroke varies between (Alpha › Variation), ready to stamp, and which one each stamp takes

use texturecraft_compose::ImageStore;
use texturecraft_paint::alpha_variation::{AlphaVariation, MAX_VARIATION_SIDE, VariationAlpha};
use texturecraft_paint::alphas::{self, LibraryAlphaParams};
use texturecraft_paint::{AlphaParams, BrushAlpha, BrushSettings, Shape, StrokeTip};

/// A stroke's listed alphas and the order its stamps take them in
pub(crate) struct VariedAlphas {
    variation: AlphaVariation,
    /// The strokes painted before this one, which a per-stroke order picks by
    stroke: u32,
    tips: Vec<StrokeTip>,
}

impl VariedAlphas {
    /// The alphas `settings` varies between on a `set`, `stroke` being the stroke's number; None when the brush keeps one alpha. Every library alpha renders at one side, so a stroke never mixes sharpness. A listed image that is gone is skipped
    pub(crate) fn new(settings: &BrushSettings, images: &ImageStore, set: (u32, u32), stroke: u32) -> Option<VariedAlphas> {
        let mut variation = settings.alpha_variation.sanitized();
        variation.retain_images(|name| images.contains_key(name));
        if !variation.varies() {
            return None;
        }

        let side = settings.alpha_resolution.cpu_side(settings.size, set).min(MAX_VARIATION_SIDE) as usize;
        let tips = variation
            .alphas
            .iter()
            .map(|alpha| match alpha {
                VariationAlpha::Shape(shape) => StrokeTip::Shape(*shape),
                VariationAlpha::Library(id) => alphas::find(id)
                    .map_or(StrokeTip::Shape(BrushAlpha::Round), |alpha| StrokeTip::Library(alpha.configured_image(&LibraryAlphaParams::new(), side))),
                VariationAlpha::Image(name) => images.get(name).cloned().map_or(StrokeTip::Shape(BrushAlpha::Round), StrokeTip::Image),
            })
            .collect();
        Some(VariedAlphas { variation, stroke, tips })
    }

    /// The listed alphas in the list's order, for a device stroke to hold
    pub(crate) fn tips(&self) -> &[StrokeTip] {
        &self.tips
    }

    /// The shape the stamp with `seed` takes, under the brush's alpha `params`
    pub(crate) fn shape(&self, seed: u32, params: AlphaParams) -> Shape<'_> {
        match self.tips.get(self.variation.pick(self.stroke, seed)) {
            Some(StrokeTip::Shape(shape)) => Shape::new(*shape, None, None, params),
            Some(StrokeTip::Library(library)) => Shape::new(BrushAlpha::Round, None, Some(library), params),
            Some(StrokeTip::Image(image)) => Shape::new(BrushAlpha::Round, Some(image), None, params),
            None => Shape::new(BrushAlpha::Round, None, None, params),
        }
    }

    /// `stamps` in runs of consecutive stamps that take the same alpha (`seed` reads a stamp's seed), each with that alpha's index in [`Self::tips`]: painting run by run keeps the stamps' order
    pub(crate) fn indexed_runs<'s, T>(&'s self, stamps: &'s [T], seed: impl Fn(&T) -> u32 + Copy + 's) -> impl Iterator<Item = (usize, &'s [T])> {
        let index = move |stamp: &T| self.variation.pick(self.stroke, seed(stamp));
        stamps.chunk_by(move |a, b| index(a) == index(b)).filter_map(move |run| Some((index(run.first()?), run)))
    }

    /// [`Self::indexed_runs`] with each run's shape, under the brush's alpha `params`
    pub(crate) fn runs<'s, T>(
        &'s self,
        stamps: &'s [T],
        seed: impl Fn(&T) -> u32 + Copy + 's,
        params: AlphaParams,
    ) -> impl Iterator<Item = (Shape<'s>, &'s [T])> {
        self.indexed_runs(stamps, seed).filter_map(move |(_, run)| Some((self.shape(seed(run.first()?), params), run)))
    }
}
