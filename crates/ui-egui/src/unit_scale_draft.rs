use serde_json::{Value, json};
use texturecraft_engine::unit_scale::UNIT_SCALE_CM_RANGE;

/// The unit scale as the Physical size section edits it: the mesh file's own, or a custom one that may still be untyped
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UnitScaleDraft {
    pub custom: bool,
    /// The typed size of one unit, kept while the mesh file's own scale is chosen
    pub cm: Option<f64>,
}

impl UnitScaleDraft {
    /// The draft of a project whose custom scale is `saved`
    pub(crate) fn of_project(saved: Option<f32>) -> Self {
        // The shortest text of the stored number is the one the user typed
        let cm = saved.and_then(|cm| cm.to_string().parse().ok());
        UnitScaleDraft { custom: saved.is_some(), cm }
    }

    /// Whether the draft can be applied: a custom scale needs a size
    pub(crate) fn is_complete(&self) -> bool {
        !self.custom || self.cm.is_some()
    }

    /// The custom scale in centimetres; `None` is the mesh file's own
    pub(crate) fn custom_cm(&self) -> Option<f64> {
        self.cm.filter(|_| self.custom)
    }

    /// The draft as automation reads and sets it: `"file"`, or `{"cm": number or null}` for a custom scale
    pub(crate) fn to_json(self) -> Value {
        if self.custom { json!({ "cm": self.cm }) } else { json!("file") }
    }

    /// Takes a value [`Self::to_json`] gives; false, changing nothing, for any other
    pub(crate) fn set_json(&mut self, given: &Value) -> bool {
        if given == "file" {
            self.custom = false;
            return true;
        }

        let cm = match given.get("cm") {
            Some(Value::Null) => None,
            Some(cm) => match cm.as_f64().filter(|cm| UNIT_SCALE_CM_RANGE.contains(&(*cm as f32))) {
                Some(cm) => Some(cm),
                None => return false,
            },
            None => return false,
        };
        *self = UnitScaleDraft { custom: true, cm };
        true
    }
}
