//! Where the tooltip of a reset icon at a panel's right edge goes: back over the panel, never past the window

use craft::ui::contract::{TooltipAt, TooltipSpec};

/// `text` above a band's or card's reset, flush with its right edge; none while there is nothing to reset
pub(crate) fn on_band(text: &str) -> TooltipSpec {
    TooltipSpec::new(text.to_owned()).disabled_text("").at(TooltipAt::AboveEnd)
}

/// `text` left of a section title's reset, on the title's line, so it covers no value; none while there is nothing to reset
pub(crate) fn on_title(text: &str) -> TooltipSpec {
    TooltipSpec::new(text.to_owned()).disabled_text("").at(TooltipAt::Before)
}
