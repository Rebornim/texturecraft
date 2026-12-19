//! How TextureCraft's menus look; the shared components keep their own defaults for the other apps

use std::sync::{Arc, OnceLock};

use craft::theme::{AppSizes, SizeValue};
use craft::ui::contract::overlay::PopupExit;
use craft::ui::list::{ChosenOption, CommandHighlight};
use craft::ui::menu::{MenuHeadingLook, MenuRows, MenuTitleLook};
use craft::ui::pickers::PickListHeading;
use craft::ui::runtime::env::{RootEnv, with_env};
use egui::{Ui, UiBuilder};

/// Height of a menu's rows, in points: airier than a control, so a long menu is easy to scan
const MENU_ROW_HEIGHT: f32 = 28.0;

/// Size of a menu's text and its line's height, in points: a step over the panels' text
const MENU_TEXT: (f32, f32) = (13.0, 17.0);

/// Gives every menu its look: the grey hover tint on the open title and the row under the pointer, larger text in rows
/// [`MENU_ROW_HEIGHT`] high, headings in small capitals. Open lists title their groups in italics and tint the current
/// row, and a menu or list is gone as soon as it closes.
pub(crate) fn set_root(root: &mut RootEnv) {
    root.sizes = sizes();
    root.values.set(CommandHighlight::Hover);
    root.values.set(MenuTitleLook::Button);
    root.values.set(MenuHeadingLook::Overline);
    root.values.set(PickListHeading::ItalicCaption);
    root.values.set(MenuRows::Large);
    root.values.set(ChosenOption::Tint);
    root.values.set(PopupExit::AtOnce);
}

/// `body` with the menus it opens in rows as high as a panel's; a menu floats, so the scope takes no room beside its button
pub(crate) fn small_menus<R>(ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
    small_rows(&mut ui.new_child(UiBuilder::new()), body)
}

/// `body`, the rows of a menu that is already open, at the height of a panel's rows
pub(crate) fn small_rows<R>(ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
    with_env(
        ui,
        |overrides| {
            overrides.values.set(MenuRows::Item);
        },
        body,
    )
}

/// `body` with the headings of the menus it opens as written, for a heading that is a sentence rather than a title
pub(crate) fn written_headings<R>(ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
    with_env(
        &mut ui.new_child(UiBuilder::new()),
        |overrides| {
            overrides.values.set(MenuHeadingLook::Caption);
        },
        body,
    )
}

/// The size overrides, built once because the root is set on every frame
fn sizes() -> Arc<AppSizes> {
    static SIZES: OnceLock<Arc<AppSizes>> = OnceLock::new();

    SIZES
        .get_or_init(|| {
            let mut sizes = AppSizes::default();
            let (text, line) = MENU_TEXT;
            for (token, value) in [("size.row.menu", MENU_ROW_HEIGHT), ("typography.body_large.size", text), ("typography.body_large.line_height", line)] {
                sizes.all.insert(token.into(), SizeValue::Number(value));
            }
            Arc::new(sizes)
        })
        .clone()
}
