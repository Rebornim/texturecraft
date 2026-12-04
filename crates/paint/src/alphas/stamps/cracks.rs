//! Crack stamps, one per job: big crack plates, shattered facets, a hairline web and a pebbled grain, all height alphas
//! (white is the deepest groove). Plates and facets share one cell-network generator with a table of fixed settings;
//! the web has its own. Both read the exact distance to the nearest cell border

use std::f32::consts::{PI, TAU};

use texturecraft_texel::noise;

use super::super::{
    AlphaControl, AlphaOption, BREAKUP, GRUNGE, Gen, LibraryAlphaParams, SEED_OPTION, ShapeDef, THICKNESS, fbm, fill, len, random_seed, smoothstep,
};
use super::{border, groove, value, value_fbm};

const CELL_SIZE: AlphaOption = AlphaOption::new(AlphaControl::Scale, "Cell size", 0.5, 2.0, 1.0);
const PEBBLE_SIZE: AlphaOption = AlphaOption::new(AlphaControl::Scale, "Pebble size", 0.5, 2.0, 1.0);

pub(super) const SHAPES: &[ShapeDef] = &[
    ("crack_plates", "Crack plates", GRUNGE, &[SEED_OPTION, CELL_SIZE, THICKNESS, BREAKUP], crack_plates),
    ("shattered_facets", "Shattered facets", GRUNGE, &[SEED_OPTION, CELL_SIZE, THICKNESS, BREAKUP], shattered_facets),
    ("hairline_crack_web", "Hairline crack web", GRUNGE, &[SEED_OPTION, CELL_SIZE, THICKNESS, BREAKUP], hairline_crack_web),
    ("pebbled_grain", "Pebbled grain", GRUNGE, &[SEED_OPTION, PEBBLE_SIZE, BREAKUP], pebbled_grain),
];

#[derive(Clone, Copy)]
struct Network {
    seed: u32,
    /// Cells per stamp unit at Cell size 1
    frequency: f32,
    /// Low wobble of the borders and fine jag of the crack walls
    warp: f32,
    jag: f32,
    width: f32,
    width_spread: f32,
    tone: [f32; 2],
    /// Share of borders left out, leaving dead ends
    dropped: f32,
    /// Radius where borders start thinning, and where they end
    reach: [f32; 2],
    facets: bool,
    /// Exponent of the groove profile: lower is a harder, brighter core
    profile: f32,
}

const PLATES: Network = Network {
    seed: 101,
    frequency: 1.35,
    warp: 0.09,
    jag: 0.006,
    width: 0.015,
    width_spread: 0.9,
    tone: [0.45, 1.0],
    dropped: 0.12,
    reach: [0.55, 1.0],
    facets: false,
    profile: 0.6,
};

const SHARDS: Network = Network {
    seed: 131,
    frequency: 7.5,
    warp: 0.05,
    jag: 0.003,
    width: 0.0032,
    width_spread: 0.5,
    tone: [0.6, 0.95],
    dropped: 0.08,
    reach: [0.55, 0.75],
    facets: true,
    profile: 0.6,
};

/// A few big plates parted by wide soft grooves that thin out towards the border (dried mud, old plaster)
fn crack_plates(params: &LibraryAlphaParams) -> Gen {
    crack_network(params, PLATES)
}

/// Angular fragments, each a flat facet tilted its own way, bright lines on their borders; loose outlined fragments round the edge
fn shattered_facets(params: &LibraryAlphaParams) -> Gen {
    crack_network(params, SHARDS)
}

/// The nearest cell border of a jittered lattice at `p`
pub(super) struct Border {
    /// Distance to the border, in cells
    pub(super) distance: f32,
    /// The pixel's cell and its site's offset from the pixel
    cell: [i32; 2],
    to_site: [f32; 2],
    /// The cell across the nearest border
    neighbour: [i32; 2],
    /// Distance to the cell's own site
    to_centre: f32,
}

fn site(cell: [i32; 2], seed: u32) -> [f32; 2] {
    [noise::cell_hash(cell[0], cell[1], 0, seed), noise::cell_hash(cell[0], cell[1], 1, seed)]
}

/// The nearest site over the 3x3 cells round `p`, then the nearest bisector to it over the 5x5 cells round that site
pub(super) fn nearest_border(px: f32, py: f32, seed: u32) -> Border {
    let (ix, iy) = (px.floor() as i32, py.floor() as i32);
    let (fx, fy) = (px - ix as f32, py - iy as f32);
    let (mut best, mut cell, mut to_site) = (9.0f32, [ix, iy], [0.0f32, 0.0f32]);
    for dj in -1..=1 {
        for di in -1..=1 {
            let c = [ix + di, iy + dj];
            let s = site(c, seed);
            let o = [di as f32 + s[0] - fx, dj as f32 + s[1] - fy];
            let d2 = o[0] * o[0] + o[1] * o[1];
            if d2 < best {
                (best, cell, to_site) = (d2, c, o);
            }
        }
    }
    let (mut distance, mut neighbour) = (9.0f32, cell);
    for dj in -2..=2 {
        for di in -2..=2 {
            if di == 0 && dj == 0 {
                continue;
            }

            let c = [cell[0] + di, cell[1] + dj];
            let s = site(c, seed);
            let o = [(c[0] - ix) as f32 + s[0] - fx, (c[1] - iy) as f32 + s[1] - fy];
            let v = [o[0] - to_site[0], o[1] - to_site[1]];
            let d = ((to_site[0] + o[0]) * 0.5 * v[0] + (to_site[1] + o[1]) * 0.5 * v[1]) / (len(v[0], v[1]) + 1e-9);
            if d < distance {
                (distance, neighbour) = (d, c);
            }
        }
    }
    Border { distance, cell, to_site, neighbour, to_centre: best.sqrt() }
}

/// A hash both cells of a border share
pub(super) fn border_hash(b: &Border, k: i32, seed: u32) -> f32 {
    let (m, n) = (b.cell, b.neighbour);
    let pair = (m[0] - n[0]) * 3 + (m[1] - n[1]) * 5;
    noise::cell_hash(m[0] + n[0], m[1] + n[1], 100 + k + pair * pair, seed)
}

fn crack_network(params: &LibraryAlphaParams, net: Network) -> Gen {
    let seed = random_seed(params) + net.seed;
    let thickness = THICKNESS.value(params);
    let breakup = BREAKUP.value(params);
    let f = net.frequency / CELL_SIZE.value(params);
    let [r0, r1] = net.reach;
    Box::new(move |x, y| {
        let jag = |z: f32| (value_fbm(x * 40.0, y * 40.0, z, 2, seed) - 0.5) * net.jag * breakup;
        let wx = (fbm(x * 2.2, y * 2.2, 1.0, 2, seed) - 0.5) * 2.0 * net.warp * breakup + jag(2.0);
        let wy = (fbm(x * 2.2, y * 2.2, 4.0, 2, seed) - 0.5) * 2.0 * net.warp * breakup + jag(3.0);
        let (px, py) = ((x + wx) * f + 7.3, (y + wy) * f + 3.1);
        let b = nearest_border(px, py, seed);
        let d = b.distance / f;
        let (shade, tone) = (border_hash(&b, 0, seed), border_hash(&b, 1, seed));
        let r = len(x, y) * (1.0 + 0.25 * (fbm(x * 1.7, y * 1.7, 9.0, 2, seed) - 0.5));
        // Borders thin out towards the stamp edge
        let taper = 1.0 - smoothstep(r0, r1, r);
        let tone = net.tone[0] + (net.tone[1] - net.tone[0]) * tone;
        let w = net.width * thickness * (1.0 - net.width_spread * 0.5 + net.width_spread * shade) * (0.25 + 0.75 * taper);
        let tone = tone * (0.35 + 0.65 * taper);
        let alive = shade > net.dropped * (0.5 + 0.5 * breakup) && r < r1;
        let line = if alive { groove(d, w).powf(net.profile) * tone } else { 0.0 };
        let mut out = line;
        if net.facets {
            // Each fragment a flat facet with its own level and tilt; fragments past the blob keep only an outline
            let h = |k: i32| noise::cell_hash(b.cell[0], b.cell[1], k, seed);
            let centre = [(px + b.to_site[0] - 7.3) / f, (py + b.to_site[1] - 3.1) / f];
            let rc = len(centre[0], centre[1]) * (1.0 + 0.35 * (h(7) - 0.5));
            let within = rc < r0;
            let angle = h(3) * TAU;
            let level = 0.25 + 0.3 * h(4);
            let tilt = 0.5 + 0.5 * h(5);
            let facet = (level + tilt * 0.4 * -(b.to_site[0] * angle.cos() + b.to_site[1] * angle.sin())).clamp(0.04, 0.8);
            let facet = if within { facet * (1.0 - 0.5 * smoothstep(0.2, 0.6, rc)) * fill(-b.distance / f + 0.0005) } else { 0.0 };
            let outlined = within || (rc < r1 && h(6) < 0.5);
            out = facet.max(if outlined { line } else { 0.0 });
        }
        out * border(x, y)
    })
}

/// Cells across a stamp unit at Cell size 1
const WEB_FREQUENCY: f32 = 5.2;
/// How far Breakup 1 bends the web's straight cracks, in stamp units
const WEB_WARP: f32 = 0.02;
/// Half width of a crack: a little over the narrowest groove, so cracks stay one hard line at every size
const WEB_WIDTH: f32 = 0.0034;
/// The web has this many hearts: junctions where it cracked first, set round the middle
const WEB_HEARTS: usize = 3;
/// Each next heart is this much weaker than the one before
const HEART_STEP: f32 = 0.15;
/// How far a heart's pull on the crack tone reaches, in stamp units
const HEART_REACH: f32 = 0.3;
/// Crack tone far from every heart, as a share of the tone at one
const QUIET_TONE: f32 = 0.34;
/// Radius where the web starts to dim, and where it is gone
const WEB_FADE: [f32; 2] = [0.42, 1.08];
/// Share of cells split by a later crack, and that crack's tone beside the cell's own cracks
const SPLIT_SHARE: f32 = 0.1;
const SPLIT_TONE: f32 = 0.8;
/// The glow pooled round a heart: its level at the heart, how far it reaches in cells, and how far from a crack it holds up
const GLOW: f32 = 0.26;
const GLOW_REACH: f32 = 0.78;
const GLOW_HUG: f32 = 0.07;
/// The knot of the strongest heart: its level, and the radius it holds before falling away over as much again
const KNOT: f32 = 0.36;
const KNOT_RADIUS: f32 = 0.0105;
/// The texel of the 64 px level, the smallest the knot has to survive; the strongest heart sits on a texel centre
const SMALL_TEXEL: f32 = 2.0 / 64.0;
/// At Breakup 1, the share of the faintest cracks left out, and how much of a faint crack breaks into runs
const WEB_DROPPED: f32 = 0.32;
const WEB_GAPS: f32 = 0.5;

/// A fine web of straight hairline cracks, strongest at a few hearts and dimming to nothing at the rim, a low glow pooled at each heart
fn hairline_crack_web(params: &LibraryAlphaParams) -> Gen {
    let seed = random_seed(params) + 151;
    let thickness = THICKNESS.value(params);
    let breakup = BREAKUP.value(params);
    let f = WEB_FREQUENCY / CELL_SIZE.value(params);
    let lattice = move |x: f32, y: f32| {
        let wx = (fbm(x * 1.6, y * 1.6, 1.0, 2, seed) - 0.5) * 2.0 * WEB_WARP * breakup;
        let wy = (fbm(x * 1.6, y * 1.6, 4.0, 2, seed) - 0.5) * 2.0 * WEB_WARP * breakup;
        ((x + wx) * f + 7.3, (y + wy) * f + 3.1)
    };

    // Each heart: a seeded spot round the middle, moved onto the junction nearest to it, with its strength
    let hearts: [[f32; 3]; WEB_HEARTS] = std::array::from_fn(|i| {
        let h = |k: i32| noise::cell_hash(i as i32, k, 50, seed);
        let angle = (noise::cell_hash(0, 0, 50, seed) + i as f32 / WEB_HEARTS as f32) * TAU + (h(1) - 0.5) * 1.2;
        let radius = 0.2 + 0.14 * h(2);
        let [x, y] = nearest_junction(radius * angle.cos(), radius * angle.sin(), 0.7 / f, |x, y| {
            let (px, py) = lattice(x, y);
            nearest_border(px, py, seed).to_centre
        });
        [x, y, 1.0 - HEART_STEP * i as f32]
    });
    let [first_x, first_y, _] = hearts[0];
    let onto_texel_centre = |v: f32| v - ((v / SMALL_TEXEL).floor() + 0.5) * SMALL_TEXEL;
    let (shift_x, shift_y) = (onto_texel_centre(first_x), onto_texel_centre(first_y));

    Box::new(move |stamp_x, stamp_y| {
        let (x, y) = (stamp_x + shift_x, stamp_y + shift_y);
        let (px, py) = lattice(x, y);
        let b = nearest_border(px, py, seed);
        let h = |k: i32| noise::cell_hash(b.cell[0], b.cell[1], k, seed);

        let (mut stress, mut pool) = (0.0f32, 0.0f32);
        for [hx, hy, strength] in hearts {
            let distance = len(x - hx, y - hy);
            stress += strength * (-(distance / HEART_REACH).powi(2)).exp();
            pool += strength * (-(distance * f / GLOW_REACH).powi(2)).exp();
        }
        let r = len(x, y) * (1.0 + 0.3 * (fbm(x * 1.3, y * 1.3, 9.0, 2, seed) - 0.5));
        let fade = 1.0 - smoothstep(WEB_FADE[0], WEB_FADE[1], r);
        let level = fade * (QUIET_TONE + (1.0 - QUIET_TONE) * stress.min(1.0));

        // A later crack splits some cells in two, stopping at the cell's own cracks
        let angle = h(3) * PI;
        let across = b.to_site[0] * angle.cos() + b.to_site[1] * angle.sin() + (h(4) - 0.5) * 0.12;
        let split = h(2) < SPLIT_SHARE;
        let on_split = split && across.abs() < b.distance;
        let (d, own, tone) = if on_split { (across.abs() / f, h(5), SPLIT_TONE) } else { (b.distance / f, border_hash(&b, 0, seed), 1.0) };

        // Breakup leaves out the faintest cracks and breaks faint ones into runs
        let faint = 1.0 - level;
        let runs = smoothstep(0.5, 0.62, fbm(x * 9.0, y * 9.0, 21.0, 2, seed)) * smoothstep(0.3, 0.8, faint);
        let tone = level * tone * (0.86 + 0.14 * border_hash(&b, 1, seed)) * (1.0 - WEB_GAPS * breakup * runs).clamp(0.0, 1.0);
        let line = if own > WEB_DROPPED * breakup * faint { groove(d, WEB_WIDTH * thickness) * tone } else { 0.0 };

        // The glow: each plate holds its own share of the pool, so it steps at the cracks and is strongest beside them
        let share = (0.12 + 0.88 * h(6).powf(1.5)) * if split && across > 0.0 { 0.55 } else { 1.0 };
        let to_crack = if split { b.distance.min(across.abs()) } else { b.distance } / f;
        let hug = 0.45 + 0.55 * (-to_crack / GLOW_HUG).exp();
        let knot = 1.0 - smoothstep(KNOT_RADIUS, KNOT_RADIUS * 2.0, len(x - first_x, y - first_y));
        let glow = (fade * (GLOW * pool * share * hug + KNOT * knot)).min(1.0);
        (1.0 - (1.0 - line) * (1.0 - glow)) * border(stamp_x, stamp_y)
    })
}

/// The junction of three cells nearest to (x, y): where `to_site`, the distance to the nearest site, peaks within `span`
fn nearest_junction(x: f32, y: f32, span: f32, to_site: impl Fn(f32, f32) -> f32) -> [f32; 2] {
    // Each round looks over a grid of this many points a side, then a quarter of the span round the best
    const SIDE: usize = 9;
    const ROUNDS: usize = 3;
    let (mut at, mut span) = ([x, y], span);
    for _ in 0..ROUNDS {
        let point = |k: usize| {
            let offset = |i: usize| (i as f32 / (SIDE - 1) as f32 * 2.0 - 1.0) * span;
            [at[0] + offset(k % SIDE), at[1] + offset(k / SIDE)]
        };
        let best = (0..SIDE * SIDE).map(point).fold((f32::MIN, at), |best, p| {
            let far = to_site(p[0], p[1]);
            if far > best.0 { (far, p) } else { best }
        });
        (at, span) = (best.1, span / 4.0);
    }
    at
}

/// A fine leather grain: soft dark pebble pits under a sparkly speckle with faint creases between, in a soft round patch
fn pebbled_grain(params: &LibraryAlphaParams) -> Gen {
    let seed = random_seed(params) + 191;
    let f = 5.6 / PEBBLE_SIZE.value(params);
    let breakup = BREAKUP.value(params);
    Box::new(move |x, y| {
        let wx = (fbm(x * 3.0, y * 3.0, 1.0, 2, seed) - 0.5) * 0.08;
        let wy = (fbm(x * 3.0, y * 3.0, 2.0, 2, seed) - 0.5) * 0.08;
        let b = nearest_border((x + wx) * f + 5.5, (y + wy) * f + 1.7, seed);
        let depth = 0.55 + 0.45 * noise::cell_hash(b.cell[0], b.cell[1], 2, seed);
        let pit = 1.0 - depth * (1.0 - smoothstep(0.05, 0.5, b.to_centre));
        let crease = 1.0 - smoothstep(0.0, 0.1, b.distance);
        let grain = ((value(x * 230.0, y * 230.0, 1.0, seed) * value(x * 150.0 + 3.3, y * 150.0, 2.0, seed)).powf(0.65) * 2.0).clamp(0.0, 1.5);
        let r = len(x, y) * (1.0 + 0.3 * (fbm(x * 2.0, y * 2.0, 6.0, 2, seed) - 0.5) * breakup);
        let envelope = 1.0 - smoothstep(0.35, 0.9, r);
        (grain * (0.075 + 0.375 * pit + 0.1 * crease) * envelope).clamp(0.0, 1.0) * border(x, y)
    })
}
