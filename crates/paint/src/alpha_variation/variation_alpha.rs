use serde::{Deserialize, Serialize};

use crate::brush::BrushAlpha;

/// One listed alpha
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VariationAlpha {
    /// A built-in shape
    Shape(BrushAlpha),
    /// A library alpha by id, at its default settings
    Library(String),
    /// An image resource by name
    Image(String),
}
