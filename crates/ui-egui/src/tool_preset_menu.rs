//! The paint tools' Properties right-click menu: save the whole tool, its material or its brush as a preset, named in the menu before it is saved

use egui::{Key, Response, Sense, Ui};
use serde_json::json;

use crate::TextureCraftApp;
use crate::i18n::{n_, tr};
use crate::tool_extras;

/// Width of the menu's name field
const NAME_FIELD_WIDTH: f32 = 180.0;

/// The page's background: right-clicks no control takes
pub(crate) fn background(ui: &mut Ui) -> Response {
    ui.interact(ui.clip_rect(), ui.scope_id().with("tool_preset_menu"), Sense::click())
}

/// The menu on `background`: the three Create … preset… rows, then the picked one's name field with Save and Cancel
pub(crate) fn show(app: &mut TextureCraftApp, background: &Response) {
    let actions = [
        (tool_extras::KIND_TOOL, n_("Create tool preset…"), n_("Tool preset name")),
        (tool_extras::KIND_MATERIAL, n_("Create material preset…"), n_("Material preset name")),
        (tool_extras::KIND_BRUSH, n_("Create brush preset…"), n_("Brush preset name")),
    ];
    let ctx = background.ctx.clone();
    let naming_id = background.id.with("naming");
    let mut naming: Option<(usize, String)> = ctx.data(|data| data.get_temp(naming_id));

    // Every right-click opens the menu at its rows
    if background.secondary_clicked() {
        naming = None;
    }

    egui::Popup::context_menu(background).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| match naming.clone() {
        None => {
            for (kind, row, _) in actions {
                if ui.button(tr(row)).clicked() {
                    naming = Some((kind, String::new()));
                }
            }
        }
        Some((kind, mut name)) => {
            let title = actions.iter().find(|action| action.0 == kind).map_or("", |action| action.2);
            ui.label(tr(title));
            let field = ui.add(egui::TextEdit::singleline(&mut name).desired_width(NAME_FIELD_WIDTH));
            let entered = field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
            let mut cancel = ui.input(|input| input.key_pressed(Key::Escape));
            if !field.has_focus() && !entered && !cancel {
                field.request_focus();
            }
            let mut save = entered && !name.trim().is_empty();
            ui.horizontal(|ui| {
                save |= ui.add_enabled(!name.trim().is_empty(), egui::Button::new(tr("Save"))).clicked();
                cancel |= ui.button(tr("Cancel")).clicked();
            });

            if save && app.run("brush.preset.store", json!({"name": name.trim()})).is_some() {
                let saved = name.trim().to_owned();
                tool_extras::edit(&ctx, |extras| {
                    extras.kinds.insert(saved, kind);
                });
                naming = None;
                ui.close();
            } else if cancel {
                naming = None;
                ui.close();
            } else {
                naming = Some((kind, name));
            }
        }
    });

    ctx.data_mut(|data| match naming {
        Some(naming) => {
            data.insert_temp(naming_id, naming);
        }
        None => {
            data.remove_temp::<(usize, String)>(naming_id);
        }
    });
}
