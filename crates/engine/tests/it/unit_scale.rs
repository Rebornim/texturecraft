//! The project's unit scale: `project.settings {unitScaleCm}`, `file.new {unitScaleCm}` and what they save

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use texturecraft_engine::core::Project;
use texturecraft_engine::geom::primitives;
use texturecraft_engine::{Session, execute};

const QUAD: &str = "v -1 -1 0\nv 1 -1 0\nv 1 1 0\nv -1 1 0\nvt 0 0\nvt 1 0\nvt 1 1\nvt 0 1\nf 1/1 2/2 3/3 4/4\n";
const INCH_CM: f64 = 2.54;

/// `unitScaleCm` values every command refuses
const REFUSED: [fn() -> Value; 7] = [|| json!(0), || json!(-1), || json!(1e-9), || json!(1e30), || json!("2.54"), || json!([2.54]), || json!(true)];

fn cube_session() -> Session {
    Session::new_project("hero", primitives::cube(2.0), "builtin:cube", None, 128).unwrap()
}

/// What `project.inspect` reports: the custom scale, if any, and the centimetres in one mesh unit
fn unit_scale(session: &mut Session) -> (Option<f64>, f64) {
    let inspected = execute(session, "project.inspect", &json!({})).unwrap();
    let scale = &inspected["unitScale"];
    (scale["cm"].as_f64(), scale["cmPerMeshUnit"].as_f64().expect("the inspection reports the unit scale"))
}

fn assert_near(actual: f64, expected: f64) {
    assert!((actual / expected - 1.0).abs() < 1e-5, "{actual} is not {expected}");
}

fn temp_dir(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tc-unit-scale-{test}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_quad(dir: &Path) -> String {
    let mesh = dir.join("quad.obj");
    std::fs::write(&mesh, QUAD).unwrap();
    mesh.display().to_string()
}

#[test]
fn project_settings_sets_and_clears_the_unit_scale_in_single_undo_steps() {
    let mut session = cube_session();
    let (no_scale, default_cm) = unit_scale(&mut session);
    assert_eq!(no_scale, None);

    execute(&mut session, "project.settings", &json!({"unitScaleCm": INCH_CM})).unwrap();

    let (cm, cm_per_mesh_unit) = unit_scale(&mut session);
    assert_near(cm.unwrap(), INCH_CM);
    assert_near(cm_per_mesh_unit, INCH_CM);
    assert_eq!(session.history_labels().len(), 1);

    execute(&mut session, "project.settings", &json!({"unitScaleCm": INCH_CM})).unwrap();
    assert_eq!(session.history_labels().len(), 1, "the same scale is not a step");

    execute(&mut session, "project.settings", &json!({"unitScaleCm": null})).unwrap();
    assert_eq!(unit_scale(&mut session), (None, default_cm));

    execute(&mut session, "edit.undo", &json!({})).unwrap();
    assert_near(unit_scale(&mut session).1, INCH_CM);

    execute(&mut session, "edit.undo", &json!({})).unwrap();
    assert_eq!(unit_scale(&mut session), (None, default_cm));
}

#[test]
fn project_settings_refuses_an_unusable_unit_scale() {
    let mut session = cube_session();
    execute(&mut session, "project.settings", &json!({"unitScaleCm": INCH_CM})).unwrap();
    let before = session.doc.project.clone();

    for given in REFUSED {
        assert!(execute(&mut session, "project.settings", &json!({"unitScaleCm": given()})).is_err(), "{}", given());
    }
    assert!(execute(&mut session, "project.settings", &json!({"unitScale": 5})).is_err(), "an unknown setting is not ignored");

    assert!(session.doc.project == before);
    assert_eq!(session.history_labels().len(), 1);
}

#[test]
fn file_new_takes_a_unit_scale() {
    let dir = temp_dir("new");
    let mesh = write_quad(&dir);
    let mut session = cube_session();
    execute(&mut session, "project.settings", &json!({"unitScaleCm": 7.0})).unwrap();

    for given in REFUSED {
        let refused = execute(&mut session, "file.new", &json!({"mesh": "no such file.obj", "unitScaleCm": given()})).unwrap_err().to_string();
        assert!(refused.contains("unitScaleCm"), "refused before the file is read: {refused}");
    }
    assert!(execute(&mut session, "file.new", &json!({"mesh": "no such file.obj", "unitScaleCm": 3.0})).is_err());
    assert_near(unit_scale(&mut session).1, 7.0);

    execute(&mut session, "file.new", &json!({"mesh": mesh, "resolution": 128, "unitScaleCm": INCH_CM})).unwrap();

    assert_near(unit_scale(&mut session).1, INCH_CM);
    assert!(!session.can_undo(), "the new project starts with its scale");

    execute(&mut session, "file.new", &json!({"mesh": mesh, "resolution": 128})).unwrap();
    assert_eq!(unit_scale(&mut session).0, None, "the scale belongs to the project it was set in");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_unit_scale_survives_saving_and_reimporting() {
    let dir = temp_dir("saved");
    let mesh = write_quad(&dir);
    let mut session = cube_session();
    execute(&mut session, "file.new", &json!({"mesh": mesh, "resolution": 128, "unitScaleCm": INCH_CM})).unwrap();

    let mut reopened = Session::from_project_bytes(&session.to_project_bytes().unwrap()).unwrap();
    assert_near(unit_scale(&mut reopened).1, INCH_CM);

    execute(&mut reopened, "file.reimportMesh", &json!({"path": mesh})).unwrap();
    assert_near(unit_scale(&mut reopened).1, INCH_CM);
    let _ = std::fs::remove_dir_all(&dir);
}

/// An FBX triangle that says one of its units is `unit_cm` centimetres
fn fbx_triangle(unit_cm: f64) -> String {
    format!(
        r#"FBXHeaderExtension: {{ FBXVersion: 7400 }}
GlobalSettings: {{ Properties70: {{ P: "UnitScaleFactor", "double", "Number", "",{unit_cm} }} }}
Objects: {{
 Geometry: 1, "Geometry::G", "Mesh" {{
  Vertices: 0,0,0,4,0,0,0,4,0
  PolygonVertexIndex: 0,1,-3
 }}
 Model: 2, "Model::M", "Mesh" {{ }}
}}
Connections: {{
 C: "OO",1,2
 C: "OO",2,0
}}
"#
    )
}

#[test]
fn a_custom_scale_is_the_size_of_one_unit_of_the_file() {
    let dir = temp_dir("file-unit");
    let in_cm = dir.join("cm.fbx").display().to_string();
    let in_inches = dir.join("inches.fbx").display().to_string();
    std::fs::write(&in_cm, fbx_triangle(1.0)).unwrap();
    std::fs::write(&in_inches, fbx_triangle(INCH_CM)).unwrap();
    let mut session = cube_session();

    execute(&mut session, "file.new", &json!({"mesh": in_cm, "resolution": 128})).unwrap();
    let (_, own_scale) = unit_scale(&mut session);

    // A mesh unit is a metre, which is 100 units of a centimetre file
    execute(&mut session, "project.settings", &json!({"unitScaleCm": INCH_CM})).unwrap();
    assert_near(unit_scale(&mut session).1, INCH_CM * 100.0);

    let mut reopened = Session::from_project_bytes(&session.to_project_bytes().unwrap()).unwrap();
    assert_near(unit_scale(&mut reopened).1, INCH_CM * 100.0);

    // The scale the new file states anyway measures its mesh as the file does
    execute(&mut reopened, "file.changeMesh", &json!({"path": in_inches})).unwrap();
    let (cm, cm_per_mesh_unit) = unit_scale(&mut reopened);
    assert_near(cm.unwrap(), INCH_CM);
    assert_near(cm_per_mesh_unit, own_scale);

    execute(&mut reopened, "file.reimportMesh", &json!({})).unwrap();
    assert_near(unit_scale(&mut reopened).1, own_scale);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_project_file_without_a_usable_unit_scale_opens_with_the_default() {
    let mut session = cube_session();
    let default_scale = unit_scale(&mut session);
    let saved = serde_json::to_value(&session.doc.project).unwrap();
    assert!(saved.get("unit_scale_cm").is_none(), "projects without a scale save what they did before");

    for cm in [json!(0), json!(-2.54), json!(1e30), json!(null)] {
        let mut edited = saved.clone();
        edited["unit_scale_cm"] = cm;
        session.doc.project = serde_json::from_value::<Project>(edited).unwrap();

        assert_eq!(unit_scale(&mut session), default_scale);
    }
}
