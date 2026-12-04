//! Crack stamps, one per job: big crack plates, shattered facets, a hairline web and a pebbled grain, all height alphas
//! (white is the deepest groove). Plates, facets and the web share one cell-network generator with a table of
//! fixed settings; it reads the exact distance to the nearest cell border

use std::f32::consts::TAU;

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
    /// Each crack its own strength, most faint and a few strong, fading in and out along its length
    varied: bool,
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
    varied: false,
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
    varied: false,
};

const WEB: Network = Network {
    seed: 151,
    frequency: 5.6,
    warp: 0.04,
    jag: 0.004,
    width: 0.0042,
    width_spread: 0.6,
    tone: [0.6, 1.0],
    dropped: 0.13,
    reach: [0.62, 0.98],
    facets: false,
    profile: 0.35,
    varied: true,
};

/// A few big plates parted by wide soft grooves that thin out towards the border (dried mud, old plaster)
fn crack_plates(params: &LibraryAlphaParams) -> Gen {
    crack_network(params, PLATES)
}

/// Angular fragments, each a flat facet tilted its own way, bright lines on their borders; loose outlined fragments round the edge
fn shattered_facets(params: &LibraryAlphaParams) -> Gen {
    crack_network(params, SHARDS)
}

/// A fine web of thin hard cracks with dead ends, faint ones and strong ones that fade in and out, the light only on the cracks
fn hairline_crack_web(params: &LibraryAlphaParams) -> Gen {
    crack_network(params, WEB)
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
        let (strength, tone, profile) = if net.varied {
            // Stronger cracks are a little wider, brighter and harder; the strongest hardly fade
            let s = tone.powf(1.8);
            let fade = 0.3 + 0.7 * smoothstep(0.3, 0.7, fbm(x * 3.5, y * 3.5, 13.0, 2, seed));
            let k = s * (fade + (1.0 - fade) * s.powi(3));
            (0.6 + 0.6 * k, (0.15 + 1.1 * k).min(1.0), net.profile - 0.3 * k)
        } else {
            (1.0, net.tone[0] + (net.tone[1] - net.tone[0]) * tone, net.profile)
        };
        let w = net.width * thickness * strength * (1.0 - net.width_spread * 0.5 + net.width_spread * shade) * (0.25 + 0.75 * taper);
        let tone = tone * (0.35 + 0.65 * taper);
        let alive = shade > net.dropped * (0.5 + 0.5 * breakup) && r < r1;
        let line = if alive { groove(d, w).powf(profile) * tone } else { 0.0 };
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
