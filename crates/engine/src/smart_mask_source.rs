//! Which smart mask a command puts on a layer: a built-in one or a user's file

use serde_json::Value;
use texturecraft_core::LayerId;

use crate::commands::{bad, strp};
use crate::session::{APPLY_SMART_MASK_TEMPLATE, StackTarget, history_label};
use crate::smart_mask_file::SmartMaskFile;
use crate::smart_masks::{self, SmartMask};
use crate::{EngineError, Result, Session};

pub(crate) enum SmartMaskSource {
    BuiltIn(&'static SmartMask),
    File(Box<SmartMaskFile>),
}

impl SmartMaskSource {
    /// The `path` (a `.tcmask` file) or `name` (a built-in smart mask) of command `cmd`
    pub(crate) fn from_params(cmd: &str, p: &Value) -> Result<SmartMaskSource> {
        if let Some(path) = strp(p, "path") {
            return read_file(cmd, path);
        }

        Self::built_in(strp(p, "name").ok_or_else(|| bad(cmd, "`name` or `path` is required"))?)
    }

    pub(crate) fn built_in(name: &str) -> Result<SmartMaskSource> {
        smart_masks::find(name).map(SmartMaskSource::BuiltIn).ok_or_else(|| EngineError::Other(format!("unknown smart mask `{name}`")))
    }

    /// Replaces the mask of `layer` in one undo step
    pub(crate) fn apply(&self, s: &mut Session, layer: LayerId) -> Result<()> {
        let label = match self {
            SmartMaskSource::BuiltIn(preset) => history_label(APPLY_SMART_MASK_TEMPLATE, preset.label),
            SmartMaskSource::File(file) => format!("Apply smart mask {}", file.label),
        };
        s.edit(&label, |s| {
            self.put_on(s, layer)?;
            s.target = StackTarget::Mask;
            Ok(())
        })?;

        self.decode_images(s);
        Ok(())
    }

    /// Decodes the images a file brought, after the edit that put it on a layer
    pub(crate) fn decode_images(&self, s: &mut Session) {
        if matches!(self, SmartMaskSource::File(_)) {
            s.sync_images();
        }
    }

    /// Replaces the mask of `layer`, inside the caller's edit. [`SmartMaskSource::decode_images`] follows it
    pub(crate) fn put_on(&self, s: &mut Session, layer: LayerId) -> Result<()> {
        match self {
            SmartMaskSource::BuiltIn(preset) => {
                let mask = smart_masks::mask(&mut s.doc.project, preset.id, false)?;
                smart_masks::replace_mask(s, layer, mask)
            }
            SmartMaskSource::File(file) => file.put_on(s, layer),
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn read_file(cmd: &str, path: &str) -> Result<SmartMaskSource> {
    let file = texturecraft_formats::load_project(std::path::Path::new(path)).map_err(|error| bad(cmd, format!("cannot read {path}: {error}")))?;
    Ok(SmartMaskSource::File(Box::new(SmartMaskFile::read(file)?)))
}

#[cfg(target_arch = "wasm32")]
fn read_file(_: &str, _: &str) -> Result<SmartMaskSource> {
    Err(EngineError::Other("file paths are not available in the browser".into()))
}
