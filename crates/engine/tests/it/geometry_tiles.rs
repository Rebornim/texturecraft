//! Geometry masks by UV tile: `layer.set {geometryMask: {uvTiles}}`, what it saves and how the Geometry mask tool treats it

use serde_json::{Value, json};
use texturecraft_engine::core::project::UV_TILE_MASK_VERSION;
use texturecraft_engine::core::{Channel, LayerId};
use texturecraft_engine::geom::glam::{Vec2, Vec3};
use texturecraft_engine::{Session, execute};

const RESOLUTION: u32 = 128;

/// Parts Lid on tile 1001 and Body on tile 1002, in one texture set
const TWO_TILES: &str = "o Lid\nv 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nvt 0 0\nvt 1 0\nvt 1 1\nvt 0 1\nf 1/1 2/2 3/3 4/4\n\
                         o Body\nv 2 0 0\nv 3 0 0\nv 3 1 0\nv 2 1 0\nvt 1 0\nvt 2 0\nvt 2 1\nvt 1 1\nf 5/5 6/6 7/7 8/8\n";

/// A red fill layer on the two-tile mesh, selected
fn session() -> (Session, LayerId) {
    let mut session = Session::from_mesh_bytes("tiles.obj", TWO_TILES.as_bytes(), RESOLUTION, "tiles").unwrap();
    execute(&mut session, "textureSet.uvTiles", &json!({"enabled": true})).unwrap();
    assert_eq!(session.doc.project.texture_sets[0].uv_tiles, [1001, 1002]);
    let added = execute(&mut session, "layer.add.fill", &json!({"color": [1, 0, 0]})).unwrap();
    let layer = LayerId(added["layer"].as_u64().unwrap());
    (session, layer)
}

/// Whether the fill shows on tiles 1001 and 1002
fn red_tiles(session: &mut Session) -> [bool; 2] {
    session.update();
    let composite = &session.caches[0].composite;
    [0, 1].map(|column| {
        let color = composite.value(Channel::BaseColor, column * RESOLUTION + RESOLUTION / 2, RESOLUTION / 2);
        color[0] > 0.9 && color[1] < 0.1
    })
}

fn set_mask(session: &mut Session, mask: Value) -> Result<Value, String> {
    execute(session, "layer.set", &json!({"geometryMask": mask})).map_err(|error| error.to_string())
}

/// The mask `project.inspect` reports for the layer, null for none
fn inspected_mask(session: &mut Session, layer: LayerId) -> Value {
    let project = execute(session, "project.inspect", &Value::Null).unwrap();
    let mut todo = vec![&project];
    while let Some(value) = todo.pop() {
        match value {
            Value::Object(fields) if fields.get("id") == Some(&json!(layer.0)) && fields.contains_key("colorTag") => return value["geometryMask"].clone(),
            Value::Object(fields) => todo.extend(fields.values()),
            Value::Array(values) => todo.extend(values),
            _ => {}
        }
    }
    panic!("the inspection lists no layer {}", layer.0);
}

#[test]
fn layer_set_limits_a_layer_to_uv_tiles() {
    let (mut session, layer) = session();
    assert_eq!(red_tiles(&mut session), [true, true]);

    let set = set_mask(&mut session, json!({"uvTiles": [1002, 1002]})).unwrap();
    assert_eq!(set["geometryMask"], json!({"uvTiles": [1002]}));
    assert_eq!(inspected_mask(&mut session, layer), json!({"uvTiles": [1002]}));
    assert_eq!(red_tiles(&mut session), [false, true]);

    execute(&mut session, "edit.undo", &Value::Null).unwrap();
    assert_eq!(red_tiles(&mut session), [true, true], "one undo step");

    set_mask(&mut session, json!({"uvTiles": []})).unwrap();
    assert_eq!(red_tiles(&mut session), [false, false]);
    set_mask(&mut session, json!(["Lid"])).unwrap();
    assert_eq!(red_tiles(&mut session), [true, false], "parts replace the tiles");
    set_mask(&mut session, Value::Null).unwrap();
    assert_eq!(red_tiles(&mut session), [true, true]);
}

#[test]
fn layer_set_refuses_tiles_the_set_does_not_have() {
    let (mut session, layer) = session();
    set_mask(&mut session, json!({"uvTiles": [1001]})).unwrap();

    let unknown = set_mask(&mut session, json!({"uvTiles": [1001, 1003]})).unwrap_err();
    assert!(unknown.contains("1003") && unknown.contains("1001, 1002"), "{unknown}");
    let beyond_u32 = u64::from(u32::MAX) + 1 + 1001;
    for mask in [json!({"uvTiles": 1001}), json!({"uvTiles": ["1001"]}), json!({"uvTiles": [beyond_u32]}), json!({}), json!({"uvTiles": [1001], "parts": []})] {
        assert!(set_mask(&mut session, mask.clone()).is_err(), "{mask}");
    }
    assert_eq!(inspected_mask(&mut session, layer), json!({"uvTiles": [1001]}), "a refused mask changes nothing");

    execute(&mut session, "textureSet.uvTiles", &json!({"enabled": false})).unwrap();
    assert!(set_mask(&mut session, json!({"uvTiles": [1001]})).is_err(), "a set without UV tiles has none to choose");
    assert_eq!(inspected_mask(&mut session, layer), json!({"uvTiles": [1001]}), "the layer keeps its tiles while the set has none");
}

#[test]
fn a_tile_mask_is_saved_copied_and_needs_a_newer_format() {
    let (mut session, _) = session();
    set_mask(&mut session, json!(["Body"])).unwrap();
    let parts_only = Session::from_project_bytes(&session.to_project_bytes().unwrap()).unwrap();
    assert!(parts_only.doc.project.format_version < UV_TILE_MASK_VERSION, "older versions still open masks by part");

    set_mask(&mut session, json!({"uvTiles": [1002]})).unwrap();
    let mut reopened = Session::from_project_bytes(&session.to_project_bytes().unwrap()).unwrap();
    assert_eq!(reopened.doc.project.format_version, UV_TILE_MASK_VERSION);
    assert_eq!(red_tiles(&mut reopened), [false, true]);

    execute(&mut session, "layer.duplicate", &Value::Null).unwrap();
    let copy = session.selected_layer().unwrap();
    assert_eq!(inspected_mask(&mut session, copy), json!({"uvTiles": [1002]}));
}

#[test]
fn the_tool_refuses_clicks_on_a_layer_limited_by_tiles() {
    let (mut session, layer) = session();
    session.viewport = Vec2::splat(400.0);
    (session.camera.yaw, session.camera.pitch) = (0.0, 0.0);
    let (low, high) = session.mesh.bounds();
    session.camera.frame(low, high);
    let at = session.camera.project(Vec3::new(0.5, 0.5, 0.0), 1.0).unwrap();
    let lid = json!({"x": (at.x + 1.0) * 200.0, "y": (1.0 - at.y) * 200.0});
    execute(&mut session, "tool.geometryMask", &Value::Null).unwrap();

    set_mask(&mut session, json!({"uvTiles": [1002]})).unwrap();
    let steps = session.history_labels().len();
    let refused = execute(&mut session, "tool.click", &lid).unwrap_err().to_string();
    assert!(refused.contains("UV tiles"), "{refused}");
    assert_eq!(inspected_mask(&mut session, layer), json!({"uvTiles": [1002]}));
    assert_eq!(session.history_labels().len(), steps);

    set_mask(&mut session, Value::Null).unwrap();
    execute(&mut session, "tool.click", &lid).unwrap();
    assert_eq!(inspected_mask(&mut session, layer), json!(["Body"]), "without tiles a click hides the part");
}
