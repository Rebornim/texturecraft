//! How menus, open lists and dropdown buttons look, as they did before TextureCraft moved onto the shared components.
//! The shared components keep their defaults for other apps.

use std::sync::{Arc, OnceLock};

use craft::theme::{AppSizes, SizeValue};
use craft::ui::buttons::ActiveLook;
use craft::ui::controls::disclosure::DropdownArrow;
use craft::ui::list::{CommandHighlight, PopupRows};
use craft::ui::menu::{MenuHeadingLook, MenuTitleLook};
use craft::ui::pickers::PickListHeading;
use craft::ui::runtime::env::{RootEnv, with_env};
use egui::Ui;

/// Menu and list rows 28 points high in 13 point type
fn sizes() -> Arc<AppSizes> {
    static SIZES: OnceLock<Arc<AppSizes>> = OnceLock::new();
    SIZES
        .get_or_init(|| {
            let mut sizes = AppSizes::default();
            for (path, value) in [("size.row.menu", 28.0), ("typography.body_large.size", 13.0), ("typography.body_large.line_height", 17.0)] {
                sizes.all.insert(path.into(), SizeValue::Number(value));
            }
            Arc::new(sizes)
        })
        .clone()
}

/// The looks every menu and open list takes
pub(crate) fn set_root(root: &mut RootEnv) {
    root.sizes = sizes();
    root.values.set(CommandHighlight::Hover);
    root.values.set(MenuTitleLook::Button);
    root.values.set(MenuHeadingLook::Overline);
    root.values.set(PickListHeading::ItalicCaption);
    root.values.set(PopupRows::Large);
    root.values.set(DropdownArrow::Triangle);
}

/// `body` with fine chevrons on its dropdowns and menu buttons, and menus and lists at a panel's row height
pub(crate) fn chevrons<R>(ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
    with_env(
        ui,
        |overrides| {
            overrides.values.set(DropdownArrow::Chevron).set(PopupRows::Regular);
        },
        body,
    )
}

/// The button a menu hangs from: dark, not accent, while its menu is open
pub(crate) fn menu_button<R>(ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
    with_env(
        ui,
        |overrides| {
            overrides.values.set(ActiveLook::Sunken);
        },
        body,
    )
}

/// `body` with its open lists at a panel's row height
pub(crate) fn panel_rows<R>(ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
    with_env(
        ui,
        |overrides| {
            overrides.values.set(PopupRows::Regular);
        },
        body,
    )
}
