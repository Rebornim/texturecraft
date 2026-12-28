//! A command run once on the session and taken back: what an agent's command makes of it, so that the window can do
//! the same by hand and be checked against it. The check compares the layer stack and its parameters, which layers'
//! pixels changed, and the session's view state; it never compares pixel values, which a hand-drawn stroke gives a
//! little differently from a scripted one.

use std::collections::{BTreeMap, VecDeque};

use serde_json::{Value, json};
use texturecraft_core::LayerId;

use crate::{Document, Session, StackTarget, ToolState, ViewMode};

/// Everything a command may change in the session, as it was before the trial run
#[derive(Clone)]
pub struct Trial {
    doc: Document,
    undo: VecDeque<(String, Document)>,
    redo: Vec<(String, Document)>,
    steps_added: u64,
    tool: ToolState,
    active_set: usize,
    selected: BTreeMap<usize, LayerId>,
    multi: BTreeMap<usize, crate::layer_selection::MultiSelection>,
    target: StackTarget,
    camera: texturecraft_geom::OrbitCamera,
    selected_camera_name: Option<String>,
    view: ViewMode,
    view_image: Option<String>,
    solo: Option<crate::Solo>,
    quick_mask: crate::quick_mask::QuickMask,
    clipboard: Option<(Document, LayerId)>,
    blending_clipboard: Option<crate::effect_blending_cmds::CopiedBlending>,
    mask_clipboard: Option<crate::copied_mask::CopiedMask>,
    modified: bool,
    save_revision: u64,
    log: crate::log::SessionLog,
    path_draft: Option<crate::path_draft::PathDraft>,
    path_steps: (VecDeque<crate::path_tool::PathState>, VecDeque<crate::path_tool::PathState>),
    path_cache: Option<crate::path_tool::PathCache>,
    viewport: texturecraft_geom::glam::Vec2,
}

impl Trial {
    /// The document as it was
    pub fn doc(&self) -> &Document {
        &self.doc
    }
}

impl Session {
    /// The session as it is now, to be put back with [`Session::take_back`]
    pub fn trial(&self) -> Trial {
        Trial {
            doc: self.doc.clone(),
            undo: self.undo.clone(),
            redo: self.redo.clone(),
            steps_added: self.steps_added,
            tool: self.tool.clone(),
            active_set: self.active_set,
            selected: self.selected.clone(),
            multi: self.multi.clone(),
            target: self.target,
            camera: self.camera,
            selected_camera_name: self.selected_camera_name.clone(),
            view: self.view,
            view_image: self.view_image.clone(),
            solo: self.solo,
            quick_mask: self.quick_mask.clone(),
            clipboard: self.clipboard.clone(),
            blending_clipboard: self.blending_clipboard.clone(),
            mask_clipboard: self.mask_clipboard.clone(),
            modified: self.modified,
            save_revision: self.save_revision,
            log: self.log.clone(),
            path_draft: self.path_draft.clone(),
            path_steps: self.path_steps.clone(),
            path_cache: self.path_cache.clone(),
            viewport: self.viewport,
        }
    }

    /// Puts the session back as `trial` found it; the display follows the document. Fails only when the document's
    /// caches cannot be rebuilt.
    pub fn take_back(&mut self, trial: Trial) -> crate::Result<()> {
        let changed = std::mem::replace(&mut self.doc, trial.doc);
        self.undo = trial.undo;
        self.redo = trial.redo;
        self.steps_added = trial.steps_added;
        self.tool = trial.tool;
        self.active_set = trial.active_set;
        self.selected = trial.selected;
        self.multi = trial.multi;
        self.target = trial.target;
        self.camera = trial.camera;
        self.selected_camera_name = trial.selected_camera_name;
        self.view = trial.view;
        self.view_image = trial.view_image;
        self.solo = trial.solo;
        self.quick_mask = trial.quick_mask;
        self.clipboard = trial.clipboard;
        self.blending_clipboard = trial.blending_clipboard;
        self.mask_clipboard = trial.mask_clipboard;
        self.log = trial.log;
        self.path_draft = trial.path_draft;
        self.path_steps = trial.path_steps;
        self.path_cache = trial.path_cache;
        self.viewport = trial.viewport;
        self.stroke = None;
        let result = self.try_invalidate_changed(&changed);
        self.modified = trial.modified;
        self.save_revision = trial.save_revision;
        self.revision = self.revision.wrapping_add(1);
        result
    }

    /// What an agent's command is checked by: the project's layers and parameters, which layers' and masks' pixels
    /// differ from `before`'s, and the selection, tool, view and camera
    pub fn trial_view(&self, before: &Document) -> Value {
        let mut painted: Vec<String> = self
            .doc
            .pixels
            .layers
            .iter()
            .filter(|(key, image)| before.pixels.layers.get(*key).is_none_or(|was| !was.same_tiles(image)))
            .map(|((id, channel), _)| format!("{}:{channel:?}", id.0))
            .chain(before.pixels.layers.keys().filter(|key| !self.doc.pixels.layers.contains_key(*key)).map(|(id, channel)| format!("{}:{channel:?}-", id.0)))
            .collect();
        painted.extend(
            self.doc
                .pixels
                .masks
                .iter()
                .filter(|(key, image)| before.pixels.masks.get(*key).is_none_or(|was| !was.same_tiles(image)))
                .map(|(id, _)| format!("{}:mask", id.0)),
        );
        painted.sort();
        let selected: BTreeMap<String, u64> = self.selected.iter().map(|(set, id)| (set.to_string(), id.0)).collect();
        json!({
            "project": serde_json::to_value(&self.doc.project).unwrap_or(Value::Null),
            "painted": painted,
            "resources": self.doc.resources.keys().collect::<Vec<_>>(),
            "selected": selected,
            "together": self.selected_layers().iter().map(|id| id.0).collect::<Vec<_>>(),
            "target": serde_json::to_value(self.target).unwrap_or(Value::Null),
            "activeSet": self.active_set,
            "tool": serde_json::to_value(&self.tool).unwrap_or(Value::Null),
            "camera": serde_json::to_value(self.camera).unwrap_or(Value::Null),
            "cameraName": self.selected_camera_name,
            "view": serde_json::to_value(self.view).unwrap_or(Value::Null),
            "solo": self.solo.map(|solo| json!([solo.layer.0, solo.ignore_mask])),
            "quickMask": [self.quick_mask.enabled, self.quick_mask.editing, self.quick_mask.inverted],
            "clipboard": self.clipboard.as_ref().map(|(_, id)| id.0),
            "blendingCopied": self.blending_clipboard.is_some(),
            "maskCopied": self.mask_clipboard.is_some(),
            "undo": self.undo.len(),
        })
    }
}

impl Session {
    /// The command's own values where the window's drags came a hair off them: the project, the tool and the camera of
    /// `after`, the session as the trial run left it
    pub fn settle_to(&mut self, after: &Trial) -> crate::Result<()> {
        self.tool = after.tool.clone();
        self.camera = after.camera;
        if self.doc.project == after.doc.project {
            return Ok(());
        }
        let before = self.doc.clone();
        self.doc.project = after.doc.project.clone();
        self.try_invalidate_changed(&before)
    }
}

impl Session {
    /// How many steps the history holds to undo and to redo: a change, an undo or a redo moves it
    pub fn history_depth(&self) -> (usize, usize) {
        (self.undo.len(), self.redo.len())
    }
}
