//! Material order, set names and layer ownership across mesh replacements.

use serde_json::json;
use texturecraft_engine::core::{BakedMap, Channel, MeshMapSlot, ResourceSource};
use texturecraft_engine::{Session, execute};
use texturecraft_formats::MeshFile;

/// Two disjoint triangles in the same UV space, listed in the requested material order
fn mesh(names: &[&str]) -> MeshFile {
    let mut obj = String::from("v 0 0 0\nv 1 0 0\nv 0 1 0\nv 2 0 0\nv 3 0 0\nv 2 1 0\nvt 0 0\nvt 1 0\nvt 0 1\n");
    for name in names {
        let face = if *name == "Red" { "1/1 2/2 3/3" } else { "4/1 5/2 6/3" };
        obj.push_str(&format!("usemtl {name}\nf {face}\n"));
    }
    MeshFile { name: "parts.obj".into(), bytes: obj.into_bytes(), warnings: Vec::new() }
}

fn project(names: &[&str]) -> Session {
    Session::from_mesh_bytes("parts.obj", &mesh(names).bytes, 128, "Parts").unwrap()
}

#[test]
fn reordered_materials_keep_their_layers_and_stroke_source_after_a_set_rename() {
    let mut session = project(&["Red", "Blue"]);
    execute(&mut session, "textureSet.rename", &json!({"ts": 0, "name": "Custom"})).unwrap();
    let red = session.doc.project.texture_sets[0].stack.clone();
    session.begin_stroke_uv([0.25, 0.75].into(), 1.0).unwrap();
    session.end_stroke().unwrap();

    let result = session.reimport_mesh(Some(mesh(&["Blue", "Red"])), true).unwrap();

    assert_eq!(session.mesh.materials[1], "Red");
    assert_eq!(session.texture_set_of_material(1), Some(0));
    assert_eq!(session.texture_set_of_material(0), Some(1));
    assert_eq!(session.doc.project.texture_sets[0].stack, red);
    assert_eq!(session.doc.project.texture_sets[0].name, "Custom");
    let paint = session.doc.pixels.layer(red[0], Channel::BaseColor).unwrap();
    assert!(paint.get(32, 96)[3] > 0);
    assert!(result["preserved"].as_u64().unwrap() > 0, "the old material is still found on the surface");
}

#[test]
fn removed_material_keeps_its_layers_through_save_and_reopen() {
    let mut session = project(&["Red", "Blue"]);
    let layers = session.doc.project.texture_sets[0].stack.clone();

    let result = session.reimport_mesh(Some(mesh(&["Blue"])), true).unwrap();
    assert_eq!(result["unassigned"], json!(["Red"]));
    let mut reopened = Session::from_project_bytes(&session.to_project_bytes().unwrap()).unwrap();

    assert_eq!(reopened.ts(), 1);
    assert_eq!(reopened.texture_set_of_material(0), Some(1));
    assert_eq!(reopened.doc.project.texture_sets[0].stack, layers);
    assert_eq!(execute(&mut reopened, "textureSet.list", &json!({})).unwrap()[0]["unused"], true);
    reopened.reimport_mesh(Some(mesh(&["Blue", "Red"])), false).unwrap();
    assert_eq!(reopened.texture_set_of_material(1), Some(0));
    assert_eq!(reopened.set_count(), 2);
}

#[test]
fn returning_material_takes_precedence_over_a_blank_positional_match() {
    let mut session = project(&["Red", "Blue"]);
    session.reimport_mesh(Some(mesh(&["Blue"])), false).unwrap();
    std::sync::Arc::make_mut(&mut session.mesh).materials[0].clear();

    session.reimport_mesh(Some(mesh(&["Red"])), false).unwrap();

    assert_eq!(session.texture_set_of_material(0), Some(0));
    assert!(session.doc.project.texture_sets[1].unused_material.is_some());
}

#[test]
fn deleting_the_active_set_clears_its_effect_target() {
    use texturecraft_engine::StackTarget;

    let mut session = project(&["Red", "Blue"]);
    session.reimport_mesh(Some(mesh(&["Red"])), false).unwrap();
    execute(&mut session, "effect.add.filter", &json!({"target": "content", "filter": "hsl"})).unwrap();
    assert!(matches!(session.target, StackTarget::Effect(_)));

    execute(&mut session, "textureSet.reassign", &json!({"sets": [1], "delete": [0]})).unwrap();

    assert_eq!(session.target, StackTarget::Content);
}

#[test]
fn added_material_starts_with_an_empty_stack() {
    let mut session = project(&["Red"]);
    session.reimport_mesh(Some(mesh(&["Red", "Blue"])), false).unwrap();

    let blue = session.texture_set_of_material(1).unwrap();
    assert!(session.doc.project.texture_sets[blue].stack.is_empty());
    execute(&mut session, "textureSet.select", &json!({"ts": blue})).unwrap();
    execute(&mut session, "layer.add.paint", &json!({})).unwrap();
    assert!(session.selected_layer().is_some());
}

#[test]
fn renamed_material_can_reuse_the_old_set_and_delete_the_placeholder() {
    let mut session = project(&["Red", "Blue"]);
    let original = session.doc.project.texture_sets[1].stack.clone();
    session.reimport_mesh(Some(mesh(&["Red", "Green"])), false).unwrap();
    assert_eq!(session.texture_set_of_material(1), Some(2));
    assert!(session.doc.project.texture_sets[2].stack.is_empty());

    execute(&mut session, "textureSet.reassign", &json!({"sets": [0, 1], "delete": [2]})).unwrap();

    assert_eq!(session.texture_set_of_material(1), Some(1));
    assert_eq!(session.doc.project.texture_sets[1].stack, original);
    assert_eq!(session.set_count(), 2);
    session.undo().unwrap();
    assert_eq!(session.texture_set_of_material(1), Some(2));
    session.redo().unwrap();
    assert_eq!(session.texture_set_of_material(1), Some(1));
}

#[test]
fn deleting_a_set_moves_mesh_map_sources_with_the_surviving_layers() {
    let mut session = project(&["Red", "Blue"]);
    session.reimport_mesh(Some(mesh(&["Blue"])), false).unwrap();
    for (texture_set, name) in ["red.png", "blue.png"].into_iter().enumerate() {
        let mesh_map = Some(MeshMapSlot { texture_set, map: BakedMap::Normal, tile: 1001 });
        session.doc.project.resource_sources.insert(name.into(), ResourceSource { path: name.into(), modified_ms: 0, mesh_map });
    }

    execute(&mut session, "textureSet.reassign", &json!({"sets": [1], "delete": [0]})).unwrap();

    let sources = &session.doc.project.resource_sources;
    assert!(sources["red.png"].mesh_map.is_none());
    assert_eq!(sources["blue.png"].mesh_map.unwrap().texture_set, 0);
    session.undo().unwrap();
    assert_eq!(session.doc.project.resource_sources["blue.png"].mesh_map.unwrap().texture_set, 1);
}

#[test]
fn pending_resize_cannot_target_a_different_set_after_deletion() {
    let mut session = project(&["Red", "Blue"]);
    session.reimport_mesh(Some(mesh(&["Blue", "Green"])), false).unwrap();
    let pending = session.resize_task(1, 256).unwrap();
    execute(&mut session, "textureSet.reassign", &json!({"sets": [1, 2], "delete": [0]})).unwrap();

    let output = pending.run(&texturecraft_engine::bake::Progress::new()).unwrap();

    assert!(session.apply_resize(output).is_err());
    assert_eq!(session.doc.project.texture_sets[1].resolution, 128);
}

#[test]
fn a_returning_material_does_not_take_a_set_the_user_put_aside() {
    let mut session = project(&["Red", "Blue"]);
    session.reimport_mesh(Some(mesh(&["Red"])), false).unwrap();
    execute(&mut session, "textureSet.reassign", &json!({"sets": [1]})).unwrap();
    session.reimport_mesh(Some(mesh(&["Green"])), false).unwrap();

    session.reimport_mesh(Some(mesh(&["Red"])), false).unwrap();

    assert_eq!(session.texture_set_of_material(0), Some(1));
}

#[test]
fn reassignment_swaps_sets_and_rejects_partial_or_conflicting_edits() {
    let mut session = project(&["Red", "Blue"]);
    execute(&mut session, "textureSet.reassign", &json!({"sets": [1, 0]})).unwrap();
    let history = session.history_labels();

    for invalid in [json!({"sets": [0]}), json!({"sets": [0, 0]}), json!({"sets": [1, 2]}), json!({"sets": [0, 1], "delete": [0]})] {
        assert!(execute(&mut session, "textureSet.reassign", &invalid).is_err());
        assert_eq!(session.texture_set_of_material(0), Some(1));
        assert_eq!(session.history_labels(), history);
    }

    let reopened = Session::from_project_bytes(&session.to_project_bytes().unwrap()).unwrap();
    assert_eq!(reopened.texture_set_of_material(0), Some(1));
}
