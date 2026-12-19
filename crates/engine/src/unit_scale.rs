//! The project's unit scale: how many centimetres one unit of the mesh is, for sizes shown in real-world units

use std::ops::RangeInclusive;

use serde_json::{Value, json};

use crate::commands::{CommandSpec, always, bad};
use crate::{Result, Session, cmd};

/// Centimetres in one mesh unit while the project sets no scale of its own: meshes are read in metres
pub const DEFAULT_CM_PER_MESH_UNIT: f32 = 100.0;

/// The custom unit scales a project can have, in centimetres
pub const UNIT_SCALE_CM_RANGE: RangeInclusive<f32> = 0.001..=1_000_000.0;

const UNIT_SCALE_KEY: &str = "unitScaleCm";

pub(crate) fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "project.settings",
        "Project settings",
        [],
        None,
        "{unitScaleCm: centimetres in one unit of the mesh, 0.001-1000000, or null for the mesh file's own scale} → {unitScale: {cm, cmPerMeshUnit}}",
        always,
        settings
    )]
}

/// The `unitScaleCm` of `params`: `None` when it is not given, `Some(None)` for the mesh file's own scale
pub(crate) fn unit_scale_param(command: &str, params: &Value) -> Result<Option<Option<f32>>> {
    let cm = match params.get(UNIT_SCALE_KEY) {
        None => return Ok(None),
        Some(Value::Null) => return Ok(Some(None)),
        Some(given) => given.as_f64().map(|cm| cm as f32),
    };

    match cm.filter(|cm| UNIT_SCALE_CM_RANGE.contains(cm)) {
        Some(cm) => Ok(Some(Some(cm))),
        None => Err(bad(command, format!("`{UNIT_SCALE_KEY}` must be {} to {} centimetres, or null", UNIT_SCALE_CM_RANGE.start(), UNIT_SCALE_CM_RANGE.end()))),
    }
}

fn settings(session: &mut Session, params: &Value) -> Result<Value> {
    let unit_scale = unit_scale_param("project.settings", params)?.ok_or_else(|| bad("project.settings", format!("`{UNIT_SCALE_KEY}` is required")))?;

    // The same scale is not an undo step and leaves a saved project unmodified
    if unit_scale != session.unit_scale_cm() {
        session.edit("Project settings: Unit scale", |session| {
            session.doc.project.unit_scale_cm = unit_scale;
            Ok(())
        })?;
    }

    Ok(json!({ "unitScale": unit_scale_json(session) }))
}

/// The unit scale as the inspect commands report it: `cm` is null while the project uses the mesh file's own
pub(crate) fn unit_scale_json(session: &Session) -> Value {
    json!({ "cm": session.unit_scale_cm(), "cmPerMeshUnit": session.cm_per_mesh_unit() })
}

impl Session {
    /// The project's custom unit scale in centimetres. One a project file holds outside [`UNIT_SCALE_CM_RANGE`] is ignored
    pub fn unit_scale_cm(&self) -> Option<f32> {
        self.doc.project.unit_scale_cm.filter(|cm| UNIT_SCALE_CM_RANGE.contains(cm))
    }

    /// Centimetres in one unit of the session's mesh. A custom scale is that of the mesh file's unit, which reading may have converted to metres
    pub fn cm_per_mesh_unit(&self) -> f32 {
        let custom = self.unit_scale_cm().map(|cm| cm / self.mesh_unit_length);
        custom.filter(|cm| cm.is_finite() && *cm > 0.0).unwrap_or(DEFAULT_CM_PER_MESH_UNIT)
    }
}
