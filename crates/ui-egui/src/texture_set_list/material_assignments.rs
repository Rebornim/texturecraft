//! A private draft until Apply, so Cancel and the dialog's undo never touch the project.

use std::collections::{BTreeSet, VecDeque};

use egui::{Button, Context, Id, Sense, Ui};
use serde_json::json;
use texturecraft_engine::Session;

use crate::TextureCraftApp;
use crate::i18n::{tr, trf};

type Mapping = (Vec<Option<usize>>, BTreeSet<usize>);

#[derive(Clone)]
pub(super) struct MaterialAssignments {
    mesh: u64,
    opener: Id,
    draft: Mapping,
    selected: Option<usize>,
    undo: VecDeque<Mapping>,
    redo: Vec<Mapping>,
}

impl MaterialAssignments {
    fn id() -> Id {
        Id::unique("material_assignments")
    }

    pub(super) fn open(app: &TextureCraftApp, ctx: &Context, opener: Id) {
        let session = &app.session;
        let sets = (0..session.mesh.materials.len().max(1)).map(|material| session.texture_set_of_material(material)).collect();
        let dialog = Self {
            mesh: session.mesh_id,
            opener,
            draft: (sets, BTreeSet::new()),
            selected: None,
            undo: VecDeque::new(),
            redo: Vec::new(),
        };
        ctx.data_mut(|data| data.insert_temp(Self::id(), Some(dialog)));
    }

    pub(super) fn show(app: &mut TextureCraftApp, ctx: &Context) {
        let id = Self::id();
        let Some(mut dialog) = ctx.data_mut(|data| data.remove_temp::<Option<Self>>(id).flatten()) else {
            if ctx.memory(|memory| memory.top_modal_layer().is_none())
                && let Some(opener) = ctx.data_mut(|data| data.remove_temp::<Option<Id>>(id.with("opener")).flatten())
            {
                ctx.memory_mut(|memory| memory.request_focus(opener));
            }
            return;
        };
        if dialog.mesh != app.session.mesh_id {
            return;
        }

        let opening = ctx.memory(|memory| memory.top_modal_layer().is_none());
        let modal = egui::Modal::new(id).show(ctx, |ui| {
            ui.heading(tr("Reassign Texture Sets"));
            ui.label(tr("Drag a texture set to a material, or select a set and then its destination."));
            ui.horizontal(|ui| {
                if ui.add_enabled(!dialog.undo.is_empty(), Button::new(tr("Undo"))).clicked()
                    && let Some(previous) = dialog.undo.pop_back()
                {
                    dialog.redo.push(std::mem::replace(&mut dialog.draft, previous));
                    dialog.selected = None;
                }
                if ui.add_enabled(!dialog.redo.is_empty(), Button::new(tr("Redo"))).clicked()
                    && let Some(next) = dialog.redo.pop()
                {
                    dialog.undo.push_back(std::mem::replace(&mut dialog.draft, next));
                    dialog.selected = None;
                }
            });

            let before = dialog.draft.clone();
            let room = ctx.content_rect().size() * 0.7;
            egui::ScrollArea::both().max_width(room.x).max_height(room.y).show(ui, |ui| dialog.rows(ui, &app.session));
            if before != dialog.draft {
                dialog.undo.push_back(before);
                let limit = texturecraft_engine::history_limit::history_steps() as usize;
                if limit > 0 && dialog.undo.len() > limit {
                    dialog.undo.pop_front();
                }
                dialog.redo.clear();
                dialog.selected = None;
            }

            ui.horizontal(|ui| {
                let cancel = ui.button(tr("Cancel"));
                if opening {
                    cancel.request_focus();
                }
                let complete = dialog.draft.0.iter().all(Option::is_some);
                let apply = ui.add_enabled(complete, Button::new(tr("Apply")));
                (apply.clicked(), cancel.clicked())
            }).inner
        });

        let (apply, cancel) = modal.inner;
        let applied = apply && app.run("textureSet.reassign", json!({"sets": dialog.draft.0, "delete": dialog.draft.1})).is_some();
        if applied || cancel || modal.should_close() {
            ctx.data_mut(|data| data.insert_temp(id.with("opener"), Some(dialog.opener)));
            ctx.request_repaint();
        } else {
            ctx.data_mut(|data| data.insert_temp(id, Some(dialog)));
        }
    }

    fn rows(&mut self, ui: &mut Ui, session: &Session) {
        let sets = &session.doc.project.texture_sets;
        egui::Grid::new("assignments").striped(true).show(ui, |ui| {
            ui.strong(tr("Material"));
            ui.strong(tr("Texture set"));
            ui.end_row();
            for material in 0..self.draft.0.len() {
                let name = session.mesh.materials.get(material).map_or("", String::as_str);
                let destination = ui.button(format!("{}  {name}", material + 1));
                let current = self.draft.0[material];
                let label = current.map_or_else(|| tr("Unassigned").to_owned(), |index| sets[index].name.clone());
                let source = ui.add(Button::selectable(current.is_some() && self.selected == current, &label).sense(Sense::click_and_drag()));
                if let Some(index) = current {
                    source.dnd_set_drag_payload(index);
                    if ui.button(tr("Set aside")).clicked() {
                        self.draft.0[material] = None;
                    }
                }

                let dropped = destination.dnd_release_payload::<usize>().or_else(|| source.dnd_release_payload::<usize>());
                if let Some(index) = dropped.as_deref().copied().or_else(|| (destination.clicked() || source.clicked()).then_some(self.selected).flatten()) {
                    if let Some(origin) = self.draft.0.iter().position(|set| *set == Some(index)) {
                        self.draft.0[origin] = current;
                    }
                    self.draft.0[material] = Some(index);
                    self.draft.1.remove(&index);
                    self.selected = None;
                } else if source.clicked() {
                    self.selected = current;
                }
                ui.end_row();
            }
        });

        for (index, set) in sets.iter().enumerate() {
            if self.draft.0.contains(&Some(index)) {
                continue;
            }
            ui.horizontal(|ui| {
                let label = trf("{name} (unused)", &[("name", &set.name)]);
                let source = ui.add(Button::selectable(self.selected == Some(index), label).sense(Sense::click_and_drag()));
                source.dnd_set_drag_payload(index);
                if source.clicked() {
                    self.selected = (self.selected != Some(index)).then_some(index);
                }
                let mut delete = self.draft.1.contains(&index);
                if ui.checkbox(&mut delete, tr("Delete on Apply")).changed() {
                    if delete {
                        self.draft.1.insert(index);
                    } else {
                        self.draft.1.remove(&index);
                    }
                }
            });
        }
    }
}
