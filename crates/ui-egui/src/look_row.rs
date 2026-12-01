//! One row of a pattern look's controls

/// One row of a look's controls, as [`crate::pattern_panel::look_rows`] asks its caller to draw it
pub(crate) enum LookRow<'a> {
    /// A slider with this many decimals
    Slider { label: &'a str, value: &'a mut f32, range: std::ops::RangeInclusive<f32>, decimals: usize },
    /// A switch, on or off
    Toggle { label: &'a str, on: &'a mut bool },
}
