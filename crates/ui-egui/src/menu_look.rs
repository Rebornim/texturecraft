//! How TextureCraft's menus look; the shared components keep their own defaults for the other apps

use std::sync::{Arc, OnceLock};

use craft::theme::{AppSizes, SizeValue};
use craft::ui::list::CommandHighlight;
use craft::ui::menu::{MenuHeadingLook, MenuTitleLook};
use craft::ui::pickers::PickListHeading;
use craft::ui::runtime::env::RootEnv;

/// Height of a menu's rows, in points: airier than a control, so a long menu is easy to scan
const MENU_ROW_HEIGHT: f32 = 28.0;

/// Gives every menu the grey hover tint on its open title and the row under the pointer, rows [`MENU_ROW_HEIGHT`] high and
/// headings in small capitals, and every open list italic group titles
pub(crate) fn set_root(root: &mut RootEnv) {
    root.sizes = sizes();
    root.values.set(CommandHighlight::Hover);
    root.values.set(MenuTitleLook::Button);
    root.values.set(MenuHeadingLook::Overline);
    root.values.set(PickListHeading::ItalicCaption);
}

/// The size overrides, built once because the root is set on every frame
fn sizes() -> Arc<AppSizes> {
    static SIZES: OnceLock<Arc<AppSizes>> = OnceLock::new();

    SIZES
        .get_or_init(|| {
            let mut sizes = AppSizes::default();
            sizes.all.insert("size.row.menu".into(), SizeValue::Number(MENU_ROW_HEIGHT));
            Arc::new(sizes)
        })
        .clone()
}
