//! Throwaway probe: what a filter on an unpainted Passthrough layer does to the stack below

use serde_json::json;
use texturecraft_engine::core::Channel;
use texturecraft_engine::{Session, execute};

fn colors(s: &mut Session) -> Vec<[f32; 3]> {
    s.update();
    let composite = &s.caches[0].composite;
    (0..composite.height).flat_map(|y| (0..composite.resolution).map(move |x| (x, y))).map(|(x, y)| composite.value(Channel::BaseColor, x, y)).collect()
}

fn changed(a: &[[f32; 3]], b: &[[f32; 3]]) -> usize {
    a.iter().zip(b).filter(|(a, b)| a.iter().zip(b.iter()).any(|(a, b)| (a - b).abs() > 1e-3)).count()
}

#[test]
fn probe() {
    for kind in ["paint", "fill", "group"] {
        for filter in ["invert", "blur"] {
            let mut s = texturecraft_engine::sample_session(128, 64).unwrap();
            execute(&mut s, "layer.add.fill", &json!({"color": [0.8, 0.1, 0.1]})).unwrap();
            let before = colors(&mut s);
            let layer = execute(&mut s, &format!("layer.add.{kind}"), &json!({})).unwrap()["layer"].as_u64().unwrap();
            execute(&mut s, "layer.blend", &json!({"layer": layer, "channel": "all", "mode": "passthrough"})).unwrap();
            let empty = colors(&mut s);
            let added = execute(&mut s, "effect.add.filter", &json!({"layer": layer, "filter": filter, "target": "content"}));
            let after = colors(&mut s);
            println!("PROBE {kind} {filter}: added={} texels={} changed by layer={} changed by filter={}", added.is_ok(), before.len(), changed(&before, &empty), changed(&empty, &after));
        }
    }

    // Control: the same filter on the fill layer itself
    let mut s = texturecraft_engine::sample_session(128, 64).unwrap();
    let fill = execute(&mut s, "layer.add.fill", &json!({"color": [0.8, 0.1, 0.1]})).unwrap()["layer"].as_u64().unwrap();
    let before = colors(&mut s);
    execute(&mut s, "effect.add.filter", &json!({"layer": fill, "filter": "invert", "target": "content"})).unwrap();
    let after = colors(&mut s);
    println!("PROBE control invert on the fill itself: changed={}", changed(&before, &after));
}
