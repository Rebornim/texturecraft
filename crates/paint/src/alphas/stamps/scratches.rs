//! Scratch stamps, one per job: a dense worn field, a few deep gouges, a rubbed wear patch and sparse hairlines.
//! One generator reads a table of fixed settings per look. The dense looks hash a few scratches into each lattice cell
//! of the scratch frame and visit only the 5x5 cells round a pixel; the sparse ones lay a list out once from the seed

use std::f32::consts::PI;

use texturecraft_texel::noise;

use super::super::{
    AA, AlphaControl, AlphaOption, BREAKUP, DENSITY, GRUNGE, Gen, LibraryAlphaParams, SEED_OPTION, ShapeDef, THICKNESS, fbm, len, random_seed, rnd, smoothstep,
    soft_fill,
};
use super::{border, bounds, inside, value};

const GOUGES: AlphaOption = AlphaOption::new(AlphaControl::Count, "Gouge count", 1.0, 24.0, 9.0);
const HAIRLINES: AlphaOption = AlphaOption::new(AlphaControl::Count, "Line count", 1.0, 96.0, 46.0);

pub(super) const SHAPES: &[ShapeDef] = &[
    ("scratch_field", "Scratch field", GRUNGE, &[SEED_OPTION, DENSITY, THICKNESS, BREAKUP], scratch_field),
    ("deep_gouges", "Deep gouges", GRUNGE, &[SEED_OPTION, GOUGES, THICKNESS, BREAKUP], deep_gouges),
    ("rubbed_wear_patch", "Rubbed wear patch", GRUNGE, &[SEED_OPTION, DENSITY, THICKNESS, BREAKUP], rubbed_wear_patch),
    ("sparse_hairlines", "Sparse hairlines", GRUNGE, &[SEED_OPTION, HAIRLINES, THICKNESS, BREAKUP], sparse_hairlines),
];

/// A range a hashed 0..1 value spreads over, the value raised to `gamma` first
#[derive(Clone, Copy)]
struct Spread(f32, f32, f32);

impl Spread {
    fn at(self, h: f32) -> f32 {
        self.0 + (self.1 - self.0) * h.powf(self.2)
    }
}

/// Where a look's scratches come from: hashed per lattice cell (cell size across and along, scratches per cell), or a list
#[derive(Clone, Copy)]
enum Layout {
    Cells { across: f32, along: f32, per_cell: u32, ellipse: [f32; 2], kept_outside: f32, rubbed: bool, centre_glow: f32 },
    List { count: AlphaOption, row: bool, end_pow: f32, tilt: f32 },
}

#[derive(Clone, Copy)]
struct Look {
    layout: Layout,
    seed: u32,
    /// How far directions spread round the frame's axis, in radians
    spread: f32,
    half_length: Spread,
    half_width: Spread,
    depth: [f32; 2],
    /// Cross profile exponent: under 0.75 a soft rounded gouge, else a V hairline
    profile: f32,
    /// The value fades towards the ends too
    value_fade: f32,
}

const FIELD: Look = Look {
    layout: Layout::Cells { across: 0.05, along: 0.13, per_cell: 3, ellipse: [0.74, 0.7], kept_outside: 0.4, rubbed: false, centre_glow: 0.5 },
    seed: 11,
    spread: 0.26,
    half_length: Spread(0.03, 0.24, 2.0),
    half_width: Spread(0.0026, 0.0075, 2.5),
    depth: [0.6, 1.0],
    profile: 0.75,
    value_fade: 0.4,
};

const RUBBED: Look = Look {
    layout: Layout::Cells { across: 0.024, along: 0.3, per_cell: 2, ellipse: [0.66, 0.74], kept_outside: 0.3, rubbed: true, centre_glow: 0.0 },
    seed: 23,
    spread: 0.01,
    half_length: Spread(0.22, 0.56, 1.0),
    half_width: Spread(0.002, 0.012, 2.0),
    depth: [0.25, 1.0],
    profile: 0.8,
    value_fade: 0.25,
};

const GOUGED: Look = Look {
    layout: Layout::List { count: GOUGES, row: false, end_pow: 1.1, tilt: 0.25 },
    seed: 37,
    spread: 0.55,
    half_length: Spread(0.46, 0.72, 0.8),
    half_width: Spread(0.021, 0.036, 1.0),
    depth: [0.85, 1.0],
    profile: 0.55,
    value_fade: 0.0,
};

const HAIRLINE: Look = Look {
    layout: Layout::List { count: HAIRLINES, row: true, end_pow: 0.8, tilt: 0.03 },
    seed: 53,
    spread: 0.012,
    half_length: Spread(0.26, 0.5, 0.8),
    half_width: Spread(0.003, 0.008, 2.0),
    depth: [0.35, 1.0],
    profile: 0.55,
    value_fade: 1.3,
};

/// Hundreds of hairlines crossing in a fine mesh, packed in a central ellipse with short fragments out to the border
fn scratch_field(params: &LibraryAlphaParams) -> Gen {
    scratches(params, FIELD)
}

/// A few long deep gouges with a rounded profile and a bright core, fanned so they cross
fn deep_gouges(params: &LibraryAlphaParams) -> Gen {
    scratches(params, GOUGED)
}

/// Parallel streaks rubbed into a patch, eaten through by ragged holes (Breakup: how much is worn away)
fn rubbed_wear_patch(params: &LibraryAlphaParams) -> Gen {
    scratches(params, RUBBED)
}

/// Separate near-parallel hairlines spread evenly across the stamp, fading out at both ends
fn sparse_hairlines(params: &LibraryAlphaParams) -> Gen {
    scratches(params, HAIRLINE)
}

/// One tapered scratch: centre `c`, unit direction `u`, half length `hl`, widest half width `w`, its widest point `skew` (-1..1) along it
struct Lens {
    c: [f32; 2],
    u: [f32; 2],
    hl: f32,
    w: f32,
    depth: f32,
    skew: f32,
}

impl Lens {
    fn value(&self, x: f32, y: f32, profile: f32, end_pow: f32, value_fade: f32) -> f32 {
        let (dx, dy) = (x - self.c[0], y - self.c[1]);
        let t = (dx * self.u[0] + dy * self.u[1]) / self.hl;
        let across = (-dx * self.u[1] + dy * self.u[0]).abs();
        let ts = if t < self.skew { (t - self.skew) / (1.0 + self.skew) } else { (t - self.skew) / (1.0 - self.skew) };
        let body = (1.0 - ts * ts).clamp(0.0, 1.0);
        let ww = self.w * body.powf(end_pow);
        let narrowest = AA * 0.5;
        let q = across / ww.max(narrowest);
        let cross = if profile < 0.75 { 1.0 - q * q } else { 1.0 - q };
        let mut v = cross.clamp(0.0, 1.0).powf(profile) * (ww / narrowest).min(1.0);
        if value_fade > 0.0 {
            v *= body.powf(value_fade);
        }
        self.depth * v
    }
}

fn scratches(params: &LibraryAlphaParams, look: Look) -> Gen {
    let seed = random_seed(params) + look.seed;
    let thickness = THICKNESS.value(params);
    let breakup = BREAKUP.value(params);
    let tilt = match look.layout {
        Layout::List { tilt, .. } => tilt,
        Layout::Cells { .. } => 0.25,
    };
    // Near vertical: the stamp turns anyway
    let base = PI / 2.0 + (rnd(0, 9, seed) - 0.5) * tilt;
    let (ux, uy) = (base.cos(), base.sin());
    let finish = move |x: f32, y: f32, v: f32| v * (1.0 - smoothstep(0.86, 0.98, len(x, y) * 0.92)) * border(x, y);
    match look.layout {
        Layout::Cells { across, along, per_cell, ellipse, kept_outside, rubbed, centre_glow } => {
            let density = DENSITY.value(params).sqrt();
            let (ca, cl) = (across / density, along / density);
            Box::new(move |x, y| {
                // Frame coordinates: across and along the scratch axis
                let (qa, ql) = (x * uy - y * ux, x * ux + y * uy);
                let (ix0, iy0) = ((qa / ca).floor() as i32, (ql / cl).floor() as i32);
                let mut out = 0.0f32;
                for dj in -2..=2 {
                    for di in -2..=2 {
                        let (ix, iy) = (ix0 + di, iy0 + dj);
                        for k in 0..per_cell {
                            let h = |n: u32| noise::cell_hash(ix, iy, (k * 16 + n) as i32, seed);
                            let (fa, fl) = ((ix as f32 + h(0)) * ca, (iy as f32 + h(1)) * cl);
                            let er = len(fa / ellipse[0], fl / ellipse[1]);
                            // Everything inside the ellipse, a thinning share of short faint fragments outside
                            let keep = if er < 1.0 { 1.0 } else { kept_outside * (1.0 - smoothstep(1.0, 1.6, er)) };
                            if h(2) >= keep {
                                continue;
                            }

                            let outside = er >= 1.0;
                            let stray = if h(3) < 0.15 { 1.8 } else { 1.0 };
                            let angle = (h(4) - 0.5) * look.spread * 2.2 * stray * (0.3 + 0.7 * breakup);
                            let hl = (look.half_length.at(h(5)) * if outside { 0.45 } else { 1.0 }).min(1.9 * cl);
                            if (qa - fa).abs().max((ql - fl).abs()) > hl + 0.05 {
                                continue;
                            }

                            let lens = Lens {
                                c: [fa, fl],
                                u: [angle.sin(), angle.cos()],
                                hl,
                                w: look.half_width.at(h(6)) * thickness,
                                depth: (look.depth[0] + (look.depth[1] - look.depth[0]) * h(7))
                                    * if outside { 0.55 } else { 1.0 }
                                    * (1.0 - centre_glow * er.clamp(0.0, 1.0).powi(2)),
                                skew: (h(8) - 0.5) * 0.7,
                            };
                            let mut v = lens.value(qa, ql, look.profile, 0.6, look.value_fade);
                            if v > 0.0 && breakup > 0.0 && !rubbed {
                                // A few scratches break up along their length
                                let t = ((qa - fa) * lens.u[0] + (ql - fl) * lens.u[1]) / hl;
                                let n = value(t * 3.0 + h(9) * 50.0, k as f32 * 7.1, 0.5, seed);
                                v *= smoothstep(0.12 * breakup - 0.08, 0.12 * breakup + 0.08, n);
                            }
                            out = out.max(v);
                        }
                    }
                }
                if rubbed {
                    // The rubbed patch: a brighter middle, ragged holes and bitten borders
                    let r = len(qa / 0.7, ql / 0.8);
                    let g = fbm(x * 11.0 + 1.3, y * 11.0, 3.0, 3, seed) + 0.45 * (fbm(x * 38.0, y * 38.0, 5.0, 2, seed) - 0.5);
                    let threshold = 0.4 + 0.22 * smoothstep(0.2, 1.1, r) + 0.06 * (breakup - 1.0);
                    let eaten = soft_fill((threshold - g) * 0.15, 1.0);
                    let glow = 1.0 - smoothstep(0.2, 1.15, r);
                    let sheen = 0.22 * glow * (0.7 + 0.3 * fbm(qa * 40.0, ql * 2.0, 8.0, 2, seed));
                    out = (out * (0.45 + 0.55 * glow)).max(sheen) * eaten;
                }
                finish(x, y, out)
            })
        }
        Layout::List { count, row, end_pow, .. } => {
            let count = count.value(params) as u32;
            let mut lenses = Vec::new();
            for i in 0..count {
                let (fa, fl, angle) = if row {
                    // Stratified across the width so lines stay apart
                    let fa = -0.78 + 1.56 * (i as f32 + 0.2 + 0.6 * rnd(i, 0, seed)) / count as f32;
                    (fa, (rnd(i, 1, seed) - 0.5) * 0.4, (rnd(i, 2, seed) - 0.5) * look.spread * (0.3 + 0.7 * breakup))
                } else {
                    // Fanned round the axis from centres over the middle, so they cross
                    let fa = (rnd(i, 0, seed) - 0.5) * 1.35;
                    (fa, (rnd(i, 1, seed) - 0.5) * 0.7, (rnd(i, 2, seed) - 0.5) * 2.0 * look.spread * (0.3 + 0.7 * breakup) - fa * 0.35)
                };
                let mut hl = look.half_length.at(rnd(i, 3, seed));
                let w = look.half_width.at(rnd(i, 4, seed)) * thickness;
                let depth = look.depth[0] + (look.depth[1] - look.depth[0]) * rnd(i, 5, seed);
                let skew = (rnd(i, 6, seed) - 0.5) * 0.8;
                let c = [fa * uy + fl * ux, -fa * ux + fl * uy];
                let u = [(base + angle).cos(), (base + angle).sin()];
                // Shorten until both ends sit inside the stamp
                for _ in 0..6 {
                    if len(c[0] + u[0] * hl, c[1] + u[1] * hl).max(len(c[0] - u[0] * hl, c[1] - u[1] * hl)) <= 1.12 {
                        break;
                    }
                    hl *= 0.9;
                }
                let ends = [[c[0] - u[0] * hl, c[1] - u[1] * hl], [c[0] + u[0] * hl, c[1] + u[1] * hl]];
                lenses.push((bounds(&ends, w + 2.0 * AA), Lens { c, u, hl, w, depth, skew }));
            }
            Box::new(move |x, y| {
                let out = lenses
                    .iter()
                    .filter(|(b, _)| inside(b, x, y))
                    .map(|(_, lens)| lens.value(x, y, look.profile, end_pow, look.value_fade))
                    .fold(0.0f32, f32::max);
                finish(x, y, out)
            })
        }
    }
}
