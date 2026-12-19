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

/// The app's icon set; registered before the first pass so every `IconSpec` of these names draws.
pub(crate) static ICONS: AppIcons = AppIcons::new(
    "texturecraft",
    None,
    &[
        (EXPORT, include_bytes!("../assets/icons/export.svg")),
        (LOG, include_bytes!("../assets/icons/log.svg")),
        ("texturecraft_arrows_down_up", include_bytes!("../assets/icons/arrows-down-up.svg")),
        ("texturecraft_arrows_left_right", include_bytes!("../assets/icons/arrows-left-right.svg")),
        ("texturecraft_checkerboard", include_bytes!("../assets/icons/checkerboard.svg")),
        ("texturecraft_circle_half", include_bytes!("../assets/icons/circle-half.svg")),
        ("texturecraft_cube", include_bytes!("../assets/icons/cube.svg")),
        ("texturecraft_diamond", include_bytes!("../assets/icons/diamond.svg")),
        ("texturecraft_eyedropper", include_bytes!("../assets/icons/eyedropper.svg")),
        ("texturecraft_flip_horizontal", include_bytes!("../assets/icons/flip-horizontal.svg")),
        ("texturecraft_folder", include_bytes!("../assets/icons/folder.svg")),
        ("texturecraft_folder_simple", include_bytes!("../assets/icons/folder-simple.svg")),
        ("texturecraft_frame_corners", include_bytes!("../assets/icons/frame-corners.svg")),
        ("texturecraft_function", include_bytes!("../assets/icons/function.svg")),
        ("texturecraft_globe_hemisphere_west", include_bytes!("../assets/icons/globe-hemisphere-west.svg")),
        ("texturecraft_hand", include_bytes!("../assets/icons/hand.svg")),
        ("texturecraft_link", include_bytes!("../assets/icons/link.svg")),
        ("texturecraft_link_horizontal", include_bytes!("../assets/icons/link-simple-horizontal.svg")),
        ("texturecraft_list", include_bytes!("../assets/icons/list.svg")),
        ("texturecraft_magic_wand", include_bytes!("../assets/icons/magic-wand.svg")),
        ("texturecraft_mountains", include_bytes!("../assets/icons/mountains.svg")),
        ("texturecraft_paint_brush", include_bytes!("../assets/icons/paint-brush.svg")),
        ("texturecraft_paint_brush_broad", include_bytes!("../assets/icons/paint-brush-broad.svg")),
        ("texturecraft_paint_bucket", include_bytes!("../assets/icons/paint-bucket.svg")),
        ("texturecraft_pencil_simple", include_bytes!("../assets/icons/pencil-simple.svg")),
        ("texturecraft_sliders_horizontal", include_bytes!("../assets/icons/sliders-horizontal.svg")),
        ("texturecraft_sphere", include_bytes!("../assets/icons/sphere.svg")),
        ("texturecraft_square_half", include_bytes!("../assets/icons/square-half.svg")),
        ("texturecraft_stack", include_bytes!("../assets/icons/stack.svg")),
        ("texturecraft_subtract_square", include_bytes!("../assets/icons/subtract-square.svg")),
        ("texturecraft_trash", include_bytes!("../assets/icons/trash.svg")),
        ("texturecraft_video_camera", include_bytes!("../assets/icons/video-camera.svg")),
        (HISTORY, include_bytes!("../assets/icons/history.svg")),
    ],
);
