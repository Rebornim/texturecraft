//! TextureCraft's own icons, drawn beside the framework's built-in catalog: the rail panels whose glyphs the catalog
//! lacks. The documents are Phosphor Icons (regular, MIT; ATTRIBUTION.md), filled in `currentColor`, so every part
//! takes the theme's ink. Names carry the app's prefix, because a name the catalog has is refused at registration.

use craft::ui::primitives::AppIcons;

/// The Export panel's icon: Phosphor `export`.
pub(crate) const EXPORT: &str = "texturecraft_export";

/// The Log panel's icon: Phosphor `file-text`.
pub(crate) const LOG: &str = "texturecraft_log";

/// The History panel's icon: Phosphor `clock-counter-clockwise` (the catalog's `clock` has no back arrow).
pub(crate) const HISTORY: &str = "texturecraft_history";

/// The Brush presets button's icon: Phosphor `list`.
pub(crate) const ROWS: &str = "texturecraft_rows";

/// The eyedropper beside a colour bar, TextureCraft's own drawing.
pub(crate) const PIPETTE: &str = "texturecraft_pipette";

/// The invert button of a gray ramp, TextureCraft's own drawing.
pub(crate) const INVERT: &str = "texturecraft_invert";

/// The app's icon set; registered before the first pass so every `IconSpec` of these names draws.
pub(crate) static ICONS: AppIcons = AppIcons::new(
    "texturecraft",
    None,
    &[
        (EXPORT, include_bytes!("../assets/icons/export.svg")),
        (LOG, include_bytes!("../assets/icons/log.svg")),
        (HISTORY, include_bytes!("../assets/icons/history.svg")),
        (ROWS, include_bytes!("../assets/icons/rows.svg")),
        (PIPETTE, include_bytes!("../assets/icons/pipette.svg")),
        (INVERT, include_bytes!("../assets/icons/invert.svg")),
    ],
);
