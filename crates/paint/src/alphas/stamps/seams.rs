//! Seam stitches (height): hand-sewn overcast stitches over a seam, each its own. A stitch is a bowed thread between two
//! jittered needle holes, made of three plies twisted round each other with fibres along them; the cloth is two soft panels
//! butted at a wandering fold, bunched beside the thread and dimpled where the needle went in

use std::f32::consts::{PI, TAU};

use super::super::{
    AlphaControl, AlphaOption, BREAKUP, Gen, HARD, LibraryAlphaParams, SEED_OPTION, ShapeDef, THICKNESS, fbm, fill, len, random_seed, rnd, seg, smoothstep,
};
use super::{border, bounds, inside, value};

const STITCHES: AlphaOption = AlphaOption::new(AlphaControl::Count, "Stitch count", 1.0, 20.0, 7.0);

/// Points along each stitch's curve
const CURVE_POINTS: usize = 7;

pub(super) const SHAPES: &[ShapeDef] = &[("seam_stitches", "Seam stitches", HARD, &[SEED_OPTION, STITCHES, THICKNESS, BREAKUP], seam_stitches)];

struct Stitch {
    curve: [[f32; 2]; CURVE_POINTS],
    holes: [[f32; 2]; 2],
    /// Length of the thread between its holes
    length: f32,
    width: f32,
    tone: f32,
    /// Length of one full ply twist
    twist: f32,
    phase: f32,
    bounds: [f32; 4],
}

/// Hand-sewn stitches over a seam: every stitch its own spacing, lean, rise, bow, tension and twist (Breakup: how uneven)
fn seam_stitches(params: &LibraryAlphaParams) -> Gen {
    let seed = random_seed(params) + 301;
    let count = STITCHES.value(params) as u32;
    let thickness = THICKNESS.value(params);
    let breakup = BREAKUP.value(params);
    let span = 1.56;
    let pitch = span / count as f32;
    let w0 = (0.036 * thickness).min(pitch * 0.26);
    let slant = (0.075f32).min(pitch * 0.33);
    // The seam wanders a little
    let seam_y = move |x: f32| 0.025 * breakup * (fbm(x * 1.3, 0.5, 31.0, 2, seed) - 0.5) * 2.0;
    let stitches: Vec<Stitch> = (0..count)
        .map(|i| {
            let r = |k: u32| rnd(i, k, seed) - 0.5;
            let cx = -span / 2.0 + (i as f32 + 0.5) * pitch + r(0) * 0.24 * pitch * breakup;
            let cy = seam_y(cx);
            let lean = slant * (1.0 + r(2) * 0.32 * breakup * 3.0);
            let rise = 0.17 * (1.0 + r(3) * 0.2 * breakup);
            let a = [cx - lean + r(4) * 0.02 * breakup, cy - rise + r(5) * 0.02 * breakup];
            let b = [cx + lean + r(6) * 0.02 * breakup, cy + rise + r(7) * 0.02 * breakup];
            let length = len(b[0] - a[0], b[1] - a[1]);
            let normal = [-(b[1] - a[1]) / length, (b[0] - a[0]) / length];
            // The thread pulled into a slight curve
            let bow = r(8) * 0.07 * breakup;
            let m = [(a[0] + b[0]) / 2.0 + normal[0] * bow, (a[1] + b[1]) / 2.0 + normal[1] * bow];
            let curve = std::array::from_fn(|k| {
                let t = k as f32 / (CURVE_POINTS - 1) as f32;
                let (u, v, w) = ((1.0 - t) * (1.0 - t), 2.0 * (1.0 - t) * t, t * t);
                [u * a[0] + v * m[0] + w * b[0], u * a[1] + v * m[1] + w * b[1]]
            });
            let width = w0 * (1.0 + r(9) * 0.22 * breakup);
            Stitch {
                curve,
                holes: [a, b],
                length,
                width,
                tone: 1.0 + r(10) * 0.12 * breakup,
                twist: 3.6 * width * (1.0 + r(11) * 0.25),
                phase: rnd(i, 12, seed) * TAU,
                bounds: bounds(&curve, width * 2.2 + 0.02),
            }
        })
        .collect();
    Box::new(move |x, y| {
        let across = y - seam_y(x);
        // Two panels butted at a soft fold, their edges wavy, with a fine cloth tooth
        let edge = 0.3 + 0.03 * (fbm(x * 4.0, 1.5, 32.0, 2, seed) - 0.5) * 2.0;
        let band = (1.0 - smoothstep(edge - 0.12, edge + 0.03, across.abs()))
            * (1.0 - smoothstep(0.72, 0.93, x.abs() + 0.05 * (fbm(y * 5.0, 2.5, 37.0, 2, seed) - 0.5)));
        let fold = 1.0 - 0.55 * (-(across / 0.018).powi(2)).exp();
        let cloth = 0.012 * (value(x * 150.0, y * 150.0, 33.0, seed) - 0.5) + 0.03 * (fbm(x * 9.0, y * 9.0, 34.0, 2, seed) - 0.5);
        let mut fabric = (0.2 + cloth) * fold * band;
        let (mut thread, mut near) = (-1.0f32, 9.0f32);
        for (i, stitch) in stitches.iter().enumerate().filter(|(_, s)| inside(&s.bounds, x, y)) {
            // The nearest point on the curve: distance, where along it 0..1, and which side
            let (mut best, mut s, mut side) = (9.0f32, 0.0f32, 1.0f32);
            for (k, pair) in stitch.curve.windows(2).enumerate() {
                let (a, b) = (pair[0], pair[1]);
                let (d, t) = seg(x, y, a, b);
                if d < best {
                    best = d;
                    s = (k as f32 + t) / (CURVE_POINTS - 1) as f32;
                    side = if (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0]) >= 0.0 { 1.0 } else { -1.0 };
                }
            }
            // The thread thins and dives into the holes at both ends
            let dive = (PI * s.clamp(0.0, 1.0)).sin().max(0.0).powf(0.45);
            let ww = stitch.width * (0.6 + 0.4 * dive);
            let u = side * best / ww;
            let along = s * stitch.length * 1.02;
            let mut h = -1.0f32;
            for k in 0..3 {
                // Three plies on a helix: each swings across the thread and dips behind its neighbours
                let angle = TAU * along / stitch.twist + stitch.phase + k as f32 * TAU / 3.0;
                let ak = (u - 0.5 * angle.cos()) / 0.52;
                if ak.abs() < 1.0 {
                    let profile = (1.0 - ak * ak).max(0.0).sqrt();
                    let fibre = value(ak * 4.0 + k as f32 * 17.0 + i as f32 * 5.3, along / stitch.width * 0.8, 35.0, seed);
                    h = h.max(0.55 + 0.22 * angle.sin() + 0.3 * profile + 0.12 * (fibre - 0.5));
                }
            }
            let h = h * (0.55 + 0.45 * dive) * stitch.tone;
            let cover = fill(u.abs() * ww - ww);
            if cover > 0.0 {
                thread = thread.max(h * cover + fabric * (1.0 - cover));
            }
            near = near.min(best - ww);
            for hole in stitch.holes {
                fabric *= 1.0 - 0.7 * (-(len(x - hole[0], y - hole[1]) / (stitch.width * 0.9)).powi(2)).exp();
            }
        }
        // The cloth bunches beside the thread; stray fuzz fibres at its edges
        let bunch = 0.06 * (-near.max(0.0) / 0.02).exp() * band;
        let fz = value(x * 30.0 + y * 12.0, y * 30.0 - x * 12.0, 36.0, seed);
        let fuzz = if near > 0.0 { 0.06 * smoothstep(0.93, 0.98, 1.0 - (fz * 2.0 - 1.0).abs()) * (-near / 0.012).exp() } else { 0.0 };
        let base = fabric + bunch + fuzz;
        let out = if thread >= 0.0 { thread.max(base) } else { base };
        out.clamp(0.0, 1.0) * border(x, y)
    })
}
