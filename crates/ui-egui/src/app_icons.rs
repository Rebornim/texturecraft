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

/// Add effect's icon: Phosphor `magic-wand`, with the sparks the catalog's `wand` lacks.
pub(crate) const ADD_EFFECT: &str = "texturecraft_add_effect";

/// Add mask's icon: a square half filled corner to corner, drawn for TextureCraft.
pub(crate) const ADD_MASK: &str = "texturecraft_add_mask";

/// The icon of a list's own settings: Phosphor `list`, three plain lines.
pub(crate) const LIST_SETTINGS: &str = "texturecraft_list_settings";

/// Show only one texture set: Phosphor `number-circle-one`.
pub(crate) const SOLO: &str = "texturecraft_solo";

/// Turn every choice of a list round: Phosphor `swap`.
pub(crate) const INVERT: &str = "texturecraft_invert";

/// The app's icon set; registered before the first pass so every `IconSpec` of these names draws.
pub(crate) static ICONS: AppIcons = AppIcons::new(
    "texturecraft",
    None,
    &[
        (EXPORT, include_bytes!("../assets/icons/export.svg")),
        (LOG, include_bytes!("../assets/icons/log.svg")),
        (ADD_EFFECT, include_bytes!("../assets/icons/magic-wand.svg")),
        (ADD_MASK, include_bytes!("../assets/icons/mask-half.svg")),
        (LIST_SETTINGS, include_bytes!("../assets/icons/list.svg")),
        (SOLO, include_bytes!("../assets/icons/number-circle-one.svg")),
        (INVERT, include_bytes!("../assets/icons/swap.svg")),
        (HISTORY, include_bytes!("../assets/icons/history.svg")),
    ],
);
