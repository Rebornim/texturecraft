//! Hard-surface height alphas: screw and bolt heads, built from bevel ramps of signed distances (white is high)

use std::f32::consts::PI;

use super::shapes::box_distance;
use super::{AlphaControl, AlphaOption, Gen, HARD, LibraryAlphaParams, ShapeDef, len, ngon, smoothstep};

const DRIVE_SIZE: AlphaOption = AlphaOption::new(AlphaControl::Thickness, "Drive size", 0.5, 1.6, 1.0);

pub(super) const SHAPES: &[ShapeDef] = &[
    ("screw_round", "Round head", HARD, &[], |p| screw(p, false, no_drive)),
    ("screw_round_slot", "Round head, slot", HARD, &[DRIVE_SIZE], |p| screw(p, false, slot)),
    ("screw_round_cross", "Round head, cross", HARD, &[DRIVE_SIZE], |p| screw(p, false, cross)),
    ("screw_round_hex", "Round head, hex socket", HARD, &[DRIVE_SIZE], |p| screw(p, false, hex_socket)),
    ("screw_round_star", "Round head, star socket", HARD, &[DRIVE_SIZE], |p| screw(p, false, star_socket)),
    ("screw_round_square", "Round head, square socket", HARD, &[DRIVE_SIZE], |p| screw(p, false, square_socket)),
    ("screw_hex", "Hex head", HARD, &[], |p| screw(p, true, no_drive)),
    ("screw_hex_slot", "Hex head, slot", HARD, &[DRIVE_SIZE], |p| screw(p, true, slot)),
    ("screw_hex_cross", "Hex head, cross", HARD, &[DRIVE_SIZE], |p| screw(p, true, cross)),
    ("screw_hex_hex", "Hex head, hex socket", HARD, &[DRIVE_SIZE], |p| screw(p, true, hex_socket)),
    ("screw_hex_star", "Hex head, star socket", HARD, &[DRIVE_SIZE], |p| screw(p, true, star_socket)),
    ("screw_hex_square", "Hex head, square socket", HARD, &[DRIVE_SIZE], |p| screw(p, true, square_socket)),
];

/// Height rising straight from 0 at the edge to 1 at `width` inside (`d` is negative inside)
fn bevel(d: f32, width: f32) -> f32 {
    (-d / width).clamp(0.0, 1.0)
}

/// A rounded shoulder: a quarter circle rising over `width` inside the edge
fn round_bevel(d: f32, width: f32) -> f32 {
    let t = bevel(d, width);
    (1.0 - (1.0 - t) * (1.0 - t)).sqrt()
}

// Signed distances to the recess a driver fits into, `size` scaling it

fn no_drive(_: f32, _: f32, _: f32) -> f32 {
    f32::MAX
}

fn slot(x: f32, y: f32, size: f32) -> f32 {
    box_distance(x, y, 0.56, 0.065 * size)
}

fn cross(x: f32, y: f32, size: f32) -> f32 {
    box_distance(x, y, 0.42, 0.07 * size).min(box_distance(x, y, 0.07 * size, 0.42))
}

fn hex_socket(x: f32, y: f32, size: f32) -> f32 {
    ngon(x, y, 6, 0.2 * size, 0.0)
}

/// Six full lobes with round valleys between them
fn star_socket(x: f32, y: f32, size: f32) -> f32 {
    let c = (6.0 * y.atan2(x) + PI / 2.0).cos();
    (len(x, y) - size * (0.27 + 0.045 * c.signum() * c.abs().powf(0.6))) * 0.85
}

fn square_socket(x: f32, y: f32, size: f32) -> f32 {
    box_distance(x, y, 0.15 * size, 0.15 * size)
}

/// A round or hex screw head: a rounded rim chamfer, a face set a little below the rim crest (domed on round heads) and the drive recess cut in with short bevelled walls
fn screw(params: &LibraryAlphaParams, hex: bool, drive: fn(f32, f32, f32) -> f32) -> Gen {
    let size = DRIVE_SIZE.value(params);
    Box::new(move |x, y| {
        let (edge, face) = if hex { (ngon(x, y, 6, 0.84, PI / 2.0), ngon(x, y, 6, 0.71, PI / 2.0)) } else { (len(x, y) - 0.93, len(x, y) - 0.8) };
        if edge >= 0.0 {
            return 0.0;
        }

        let rim = 0.75 * round_bevel(edge, 0.09) - 0.1 + 0.1 * (1.0 - smoothstep(-0.02, 0.0, face));
        let dome = if !hex && face < 0.0 { 0.12 * (1.0 - (len(x, y) / 0.8).powi(2)).max(0.0) } else { 0.0 };
        (rim.max(0.0) + dome - 0.42 * bevel(drive(x, y, size), 0.03)).clamp(0.0, 1.0)
    })
}

#[cfg(test)]
mod tests {
    use super::super::{find, shelf};

    fn at(id: &str, x: f32, y: f32) -> f32 {
        find(id).unwrap_or_else(|| panic!("{id}")).image().sample(0, x, y)
    }

    #[test]
    fn a_head_is_raised_inside_its_rim_and_its_drive_is_cut_into_the_face() {
        for head in ["round", "hex"] {
            let plain = format!("screw_{head}");
            assert!(at(&plain, 0.0, 0.0) >= at(&plain, 0.45, 0.4) - 0.01 && at(&plain, 0.45, 0.4) > 0.5, "{plain} has a full face");
            assert!(at(&plain, 0.0, 0.97) < 0.05, "{plain} ends at its rim");
            for drive in ["slot", "cross", "hex", "star", "square"] {
                let id = format!("screw_{head}_{drive}");
                assert!(at(&id, 0.0, 0.0) < at(&id, 0.45, 0.4) - 0.3, "{id}: the drive sits below the face");
            }
        }
        let on_shelf = |id: &str| shelf().any(|alpha| alpha.id == id);
        assert!(["rivet", "bolt_head", "screw_slot", "screw_cross"].iter().all(|id| !on_shelf(id) && find(id).is_some()));
    }
}
