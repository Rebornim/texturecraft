//! Basic shape alphas from straight-edged signed distances: stars, outlines, arrows and soft height profiles; the parent's helpers are only read here

use std::f32::consts::PI;

use super::{AlphaControl, AlphaOption, BASIC, Gen, LibraryAlphaParams, ShapeDef, THICKNESS, fill, len, ngon, seg};

const POINTS: AlphaOption = AlphaOption::new(AlphaControl::Count, "Points", 3.0, 12.0, 5.0);

pub(super) const SHAPES: &[ShapeDef] = &[
    ("star_pointed", "Pointed star", BASIC, &[POINTS, THICKNESS], |p| star(p, false)),
    ("star_faceted", "Faceted star", BASIC, &[POINTS, THICKNESS], |p| star(p, true)),
    ("outline_circle", "Circle outline", BASIC, &[THICKNESS], |p| outline(p, 0.25, |x, y| len(x, y) - 0.92)),
    ("outline_square", "Square outline", BASIC, &[THICKNESS], |p| outline(p, 0.24, |x, y| x.abs().max(y.abs()) - 0.92)),
    ("outline_triangle", "Triangle outline", BASIC, &[THICKNESS], |p| outline(p, 0.11, |x, y| ngon(x, y + 0.2, 3, 0.47, -PI / 2.0))),
    ("outline_cross", "Cross outline", BASIC, &[THICKNESS], |p| {
        outline(p, 0.06, |x, y| (x.abs() - 0.3).max(y.abs() - 0.92).min((x.abs() - 0.92).max(y.abs() - 0.3)))
    }),
];

/// The plane folded into half a ray of a star with `points` rays (one up): the ray runs along +y, the valley beside it at angle pi / points
fn star_fold(x: f32, y: f32, points: f32) -> [f32; 2] {
    let half = PI / points;
    let angle = half - (x.atan2(y).rem_euclid(2.0 * half) - half).abs();
    let r = len(x, y);
    [r * angle.sin(), r * angle.cos()]
}

/// Signed distance to a straight-edged star, measured in the folded half ray to the edge from the tip to the `valley`
fn star_distance(q: [f32; 2], valley: [f32; 2], outer: f32) -> f32 {
    let d = seg(q[0], q[1], [0.0, outer], valley).0;
    let outside = (q[0] - valley[0]) * (outer - valley[1]) + q[1] * valley[0] - valley[1] * valley[0] > 0.0;
    if outside { d } else { -d }
}

/// A star with `Points` rays; a faceted star is two flat faces per ray, each a triangle from the tip and the inner corner up to one sharp point at the centre
fn star(params: &LibraryAlphaParams, faceted: bool) -> Gen {
    let points = POINTS.value(params);
    let depth = match points as u32 {
        5 => 0.42,
        6 => 0.55,
        _ => 0.5,
    };
    let (inner, outer) = ((depth * THICKNESS.value(params)).min(0.95), 0.96);
    let half = PI / points;
    let valley = [inner * half.sin(), inner * half.cos()];
    // Odd stars sit centred on their bounding box
    let lift = if points as u32 % 2 == 1 { 0.06 } else { 0.0 };
    // The face's plane is 1 at the centre and 0 along the edge from the tip to the valley; a height from the distance to the edge would round into a cone at each inner corner
    let slope = [(1.0 - valley[1] / outer) / valley[0].max(1e-6), 1.0 / outer];
    Box::new(move |x, y| {
        let q = star_fold(x, y + lift, points);
        let shape = fill(star_distance(q, valley, outer));
        if faceted { shape * (1.0 - slope[0] * q[0] - slope[1] * q[1]).clamp(0.0, 1.0) } else { shape }
    })
}

/// The rim of a filled shape of signed distance `shape`: the outer edge stays put while `Thickness` grows the band of width `band` inwards, so inner corners stay sharp
fn outline(params: &LibraryAlphaParams, band: f32, shape: fn(f32, f32) -> f32) -> Gen {
    let band = band * THICKNESS.value(params);
    Box::new(move |x, y| {
        let d = shape(x, y);
        fill(d.max(-(d + band)))
    })
}

#[cfg(test)]
mod tests {
    use super::super::{AlphaControl, find, shelf};

    fn at(id: &str, x: f32, y: f32) -> f32 {
        find(id).unwrap_or_else(|| panic!("{id}")).image().sample(0, x, y)
    }

    #[test]
    fn stars_have_pointed_rays_and_replace_the_old_stars() {
        // A ray tip is covered, the gap beside it is not
        assert!(at("star_pointed", 0.0, 0.8) > 0.9 && at("star_pointed", 0.3, 0.75) < 0.1);
        assert!(at("star_pointed", 0.0, 0.0) > 0.99 && at("star_pointed", 0.0, 0.6) > 0.99, "a flat star is solid inside");
        assert!(at("star_faceted", 0.0, -0.06) > at("star_faceted", 0.0, 0.7) + 0.3, "a faceted star rises towards its centre");
        // The facets meet in a point: no flat top around the centre
        let (top, step) = (at("star_faceted", 0.0, -0.06), 0.04);
        assert!((0..8).map(|i| i as f32 * std::f32::consts::TAU / 8.0).all(|a| at("star_faceted", a.sin() * step, a.cos() * step - 0.06) < top - 0.02));

        let on_shelf = |id: &str| shelf().any(|alpha| alpha.id == id);
        assert!(on_shelf("star_pointed") && !on_shelf("star_5") && !on_shelf("star_6"));
    }

    #[test]
    fn a_faceted_star_face_is_flat_right_up_to_its_inner_corner() {
        // One face of the upward ray: centre, tip and the valley on its right
        let half = std::f32::consts::PI / 5.0;
        let (centre, tip, valley) = ([0.0, -0.06], [0.0, 0.9], [0.42 * half.sin(), 0.42 * half.cos() - 0.06]);
        let point = |w: [f32; 3]| {
            let mix = |i: usize| w[0] * centre[i] + w[1] * tip[i] + w[2] * valley[i];
            [mix(0), mix(1)]
        };
        let slope_angle = |p: [f32; 2]| {
            let e = 0.03;
            let dx = at("star_faceted", p[0] + e, p[1]) - at("star_faceted", p[0] - e, p[1]);
            let dy = at("star_faceted", p[0], p[1] + e) - at("star_faceted", p[0], p[1] - e);
            dy.atan2(dx).to_degrees()
        };
        // A flat face lights evenly: its slope points the same way beside the crease to the inner corner as in its middle
        let middle = slope_angle(point([0.6, 0.2, 0.2]));
        for w in [[0.2, 0.6, 0.2], [0.2, 0.2, 0.6], [0.35, 0.1, 0.55], [0.5, 0.1, 0.4]] {
            assert!((slope_angle(point(w)) - middle).abs() < 3.0, "the face turns at {w:?}");
        }
    }

    #[test]
    fn the_points_control_sets_the_number_of_rays() {
        let alpha = find("star_pointed").unwrap_or_else(|| panic!("star"));
        for points in [4.0f32, 7.0] {
            let image = alpha.configured_image(&[(AlphaControl::Count, points)].into_iter().collect());
            let lift = if points as u32 % 2 == 1 { 0.06 } else { 0.0 };
            // Walk a circle through the rays and count the entries into them
            let in_ray = |i: usize| {
                let a = i as f32 / 720.0 * std::f32::consts::TAU;
                image.sample(0, a.sin() * 0.75, a.cos() * 0.75 - lift) > 0.5
            };
            let entries = (0..720).filter(|&i| in_ray(i) && !in_ray((i + 719) % 720)).count();
            assert_eq!(entries, points as usize);
        }
    }

    #[test]
    fn outlines_are_empty_inside_and_keep_their_outer_edge_as_they_thicken() {
        for (id, rim) in [("outline_circle", [0.0, 0.85]), ("outline_square", [0.85, 0.85]), ("outline_triangle", [0.0, -0.6]), ("outline_cross", [0.0, 0.88])]
        {
            assert!(at(id, 0.0, 0.0) < 0.05, "{id} is open in the middle");
            assert!(at(id, rim[0], rim[1]) > 0.9, "{id} draws its rim");
            let alpha = find(id).unwrap_or_else(|| panic!("{id}"));
            let thick = alpha.configured_image(&[(AlphaControl::Thickness, 2.0)].into_iter().collect());
            let covered = |image: &super::super::AlphaImage| {
                (0..64 * 64).map(|i| image.sample(0, (i % 64) as f32 / 32.0 - 1.0, (i / 64) as f32 / 32.0 - 1.0)).sum::<f32>()
            };
            assert!(covered(&thick) > covered(alpha.image()) * 1.3, "{id} thickens");
            assert!(thick.sample(0, 0.0, 0.0) < 0.05, "{id} thickens inwards, not over its middle");
        }
    }
}
