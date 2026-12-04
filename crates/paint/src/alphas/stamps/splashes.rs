//! Splash stamps, one per job: a round splash, flicked droplets, a splash that ran and a heavy blob. Each is a signed-distance
//! shape (body, spikes or legs, drops, smooth-joined like liquid) filled with a dried-liquid interior: a bright rim hugging the
//! outline with a thinner trough inside it, flow lines running out from the impact, creases where the thick middle dried and
//! a few bubbles. One generator reads a table of fixed settings per look

use std::f32::consts::{PI, TAU};

use texturecraft_texel::noise;

use super::super::{
    AlphaControl, AlphaOption, BREAKUP, GRUNGE, Gen, LibraryAlphaParams, SEED_OPTION, ShapeDef, THICKNESS, fbm, fill, len, random_seed, rnd, seg, smoothstep,
};
use super::cracks::{border_hash, nearest_border};
use super::{border, bounds, inside, smooth_min, value, value_fbm};

const fn drops(default: f32) -> AlphaOption {
    AlphaOption::new(AlphaControl::Count, "Drop count", 0.0, 72.0, default)
}

const ROUND_DROPS: AlphaOption = drops(40.0);
const FLICKED_DROPS: AlphaOption = drops(64.0);
const RUNNING_DROPS: AlphaOption = drops(10.0);
const BLOB_DROPS: AlphaOption = drops(4.0);

pub(super) const SHAPES: &[ShapeDef] = &[
    ("round_splash", "Round splash", GRUNGE, &[SEED_OPTION, ROUND_DROPS, THICKNESS, BREAKUP], round_splash),
    ("flicked_droplets", "Flicked droplets", GRUNGE, &[SEED_OPTION, FLICKED_DROPS, THICKNESS, BREAKUP], flicked_droplets),
    ("running_splash", "Running splash", GRUNGE, &[SEED_OPTION, RUNNING_DROPS, THICKNESS, BREAKUP], running_splash),
    ("heavy_blob", "Heavy blob", GRUNGE, &[SEED_OPTION, BLOB_DROPS, THICKNESS, BREAKUP], heavy_blob),
];

/// Legs fanned round one direction, each ending in a bead
#[derive(Clone, Copy)]
struct Fan {
    legs: u32,
    angle: f32,
    spread: f32,
    length: [f32; 2],
    width: f32,
    bead: f32,
}

#[derive(Clone, Copy)]
struct Look {
    seed: u32,
    drops: AlphaOption,
    centre: [f32; 2],
    body: f32,
    lobes: f32,
    /// Body stretched upward
    stretch: f32,
    /// Low wobble of the whole splash
    warp: f32,
    spikes: u32,
    spike_length: [f32; 2],
    spike_width: [f32; 2],
    /// Share of spikes ending in a bead
    beads: f32,
    fan: Option<Fan>,
    /// Share of drops drawn out into streaks, and how long
    streaks: f32,
    streak_length: [f32; 2],
    /// How far out drops are thrown, as a share of the room left
    throw: f32,
    /// Flicked: drops along a band this tall instead of round a body
    band: Option<f32>,
    /// Fine mist dots round the body
    mist: f32,
}

const ROUND: Look = Look {
    seed: 0,
    drops: ROUND_DROPS,
    centre: [0.0, 0.0],
    body: 0.24,
    lobes: 0.22,
    stretch: 1.0,
    warp: 0.0,
    spikes: 22,
    spike_length: [0.1, 0.75],
    spike_width: [0.06, 0.08],
    beads: 0.4,
    fan: None,
    streaks: 0.55,
    streak_length: [3.0, 9.0],
    throw: 0.9,
    band: None,
    mist: 0.0,
};

const FLICKED: Look = Look {
    seed: 223,
    drops: FLICKED_DROPS,
    body: 0.0,
    lobes: 0.0,
    spikes: 0,
    spike_length: [0.0, 0.0],
    spike_width: [0.0, 0.0],
    beads: 0.0,
    streaks: 0.12,
    streak_length: [1.5, 3.0],
    throw: 1.0,
    band: Some(0.16),
    mist: 0.35,
    ..ROUND
};

const RUNNING: Look = Look {
    seed: 227,
    drops: RUNNING_DROPS,
    centre: [0.0, 0.42],
    body: 0.15,
    lobes: 0.25,
    stretch: 1.6,
    warp: 0.07,
    spikes: 0,
    beads: 1.0,
    fan: Some(Fan { legs: 6, angle: -PI / 2.0, spread: 1.0, length: [0.45, 1.05], width: 0.012, bead: 0.024 }),
    streaks: 0.3,
    streak_length: [2.0, 5.0],
    throw: 0.5,
    ..ROUND
};

const BLOB: Look = Look {
    seed: 229,
    drops: BLOB_DROPS,
    centre: [-0.05, -0.02],
    body: 0.36,
    lobes: 0.16,
    warp: 0.03,
    spikes: 0,
    beads: 1.0,
    fan: Some(Fan { legs: 5, angle: 0.7, spread: 0.6, length: [0.04, 0.13], width: 0.018, bead: 0.026 }),
    streaks: 0.0,
    streak_length: [1.0, 1.0],
    throw: 0.3,
    ..ROUND
};

/// A round splash: a lumpy body with a crown of short spikes, some beaded, drops and thin streaks thrown out round it
fn round_splash(params: &LibraryAlphaParams) -> Gen {
    splash(params, ROUND)
}

/// No body: a band of flicked drops of many sizes, lumpy edged, a few drawn out, with a fine mist
fn flicked_droplets(params: &LibraryAlphaParams) -> Gen {
    splash(params, FLICKED)
}

/// A splash that ran: a body with long thin wobbly legs running down, each ending in a round bead
fn running_splash(params: &LibraryAlphaParams) -> Gen {
    splash(params, RUNNING)
}

/// One heavy lumpy blob with a few stubby beaded fingers on one side and hardly any drops
fn heavy_blob(params: &LibraryAlphaParams) -> Gen {
    splash(params, BLOB)
}

struct Spike {
    angle: f32,
    from: [f32; 2],
    to: [f32; 2],
    width: f32,
    bead: f32,
    bounds: [f32; 4],
}

struct Drop {
    head: [f32; 2],
    tail: [f32; 2],
    radius: f32,
    bounds: [f32; 4],
}

fn toward(from: [f32; 2], angle: f32, distance: f32) -> [f32; 2] {
    [from[0] + angle.cos() * distance, from[1] + angle.sin() * distance]
}

fn splash(params: &LibraryAlphaParams, look: Look) -> Gen {
    let seed = random_seed(params) + look.seed;
    let thickness = THICKNESS.value(params);
    let breakup = BREAKUP.value(params);
    let cen = [look.centre[0] + (rnd(0, 30, seed) - 0.5) * 0.12, look.centre[1] + (rnd(0, 31, seed) - 0.5) * 0.12];
    let r0 = (look.body * thickness).min(0.45);
    let mut spikes = Vec::new();
    for k in 0..look.spikes {
        let angle = rnd(k, 0, seed) * TAU;
        let [l0, l1] = look.spike_length;
        let length = r0 * (l0 + (l1 - l0) * rnd(k, 1, seed).powi(2)) * (0.4 + 0.6 * breakup);
        let width = r0 * (look.spike_width[0] + look.spike_width[1] * rnd(k, 2, seed));
        let bead = if rnd(k, 4, seed) < look.beads { width * (0.7 + 0.5 * rnd(k, 3, seed)) } else { 0.0 };
        let (from, to) = (toward(cen, angle, r0 * 0.8), toward(cen, angle, r0 + length));
        spikes.push(Spike { angle, from, to, width, bead, bounds: bounds(&[from, to], width + bead * 2.0 + 0.03) });
    }
    if let Some(fan) = look.fan {
        for k in 0..fan.legs {
            let angle = fan.angle + fan.spread * ((k as f32 + 0.5) / fan.legs as f32 - 0.5) * 2.0 + (rnd(k, 60, seed) - 0.5) * fan.spread / fan.legs as f32;
            let length = fan.length[0] + (fan.length[1] - fan.length[0]) * rnd(k, 61, seed).powf(0.8);
            let width = fan.width * (0.8 + 0.4 * rnd(k, 62, seed)) * thickness;
            let from = toward(cen, angle, r0 * 0.7);
            let mut to = toward(cen, angle, r0 + length);
            let reach = len(to[0], to[1]);
            if reach > 0.86 {
                to = [to[0] * 0.86 / reach, to[1] * 0.86 / reach];
            }
            let bead = fan.bead * (0.8 + 0.4 * rnd(k, 63, seed)) * thickness;
            spikes.push(Spike { angle, from, to, width, bead, bounds: bounds(&[from, to], width + bead * 2.0 + 0.03) });
        }
    }
    let mut drops = Vec::new();
    for i in 0..(look.drops.value(params) as u32).min(72) {
        let (head, mut radius, angle) = if let Some(band) = look.band {
            let wide = if rnd(i, 12, seed) < 0.3 { 2.5 } else { 1.0 };
            let head = [-0.8 + 1.6 * rnd(i, 6, seed), (rnd(i, 8, seed) + rnd(i, 9, seed) - 1.0) * band * wide];
            let radius = (0.006 + 0.055 * rnd(i, 13, seed).powf(2.6)) * thickness * (1.2 - 0.6 * head[0].abs());
            (head, radius, (rnd(i, 7, seed) - 0.5) * 0.6 + if head[0] > 0.0 { 0.0 } else { PI })
        } else {
            let along_spike = if look.spikes > 0 && rnd(i, 5, seed) < 0.5 { spikes.get((rnd(i, 6, seed) * look.spikes as f32) as usize) } else { None };
            let angle = match (along_spike, look.fan) {
                (Some(spike), _) => spike.angle + (rnd(i, 7, seed) - 0.5) * 0.25,
                (None, Some(fan)) => fan.angle + (rnd(i, 6, seed) - 0.5) * 2.2 * fan.spread,
                (None, None) => rnd(i, 6, seed) * TAU,
            };
            let distance = r0 + 0.04 + look.throw * (0.86 - r0) * rnd(i, 8, seed).powf(0.9);
            let radius = (0.006 + 0.03 * rnd(i, 9, seed).powf(2.2)) * thickness * (1.2 - 0.8 * distance);
            (toward(cen, angle, distance.min(0.9 - radius)), radius, angle)
        };
        let streak = rnd(i, 10, seed) < look.streaks;
        let [s0, s1] = look.streak_length;
        let tail_length = if streak { radius * (s0 + (s1 - s0) * rnd(i, 11, seed)) } else { 0.0 };
        if streak {
            radius *= 0.7;
        }
        let tail = toward(head, angle, -tail_length);
        if head[0].abs().max(head[1].abs()) + radius > 0.9 {
            continue;
        }

        drops.push(Drop { head, tail, radius, bounds: bounds(&[head, tail], radius + 0.02) });
    }
    Box::new(move |x0, y0| {
        let (mut x, mut y) = (x0, y0);
        if look.warp > 0.0 {
            // Run legs wobble
            x += (fbm(x0 * 2.5, y0 * 2.5, 21.0, 2, seed) - 0.5) * 2.0 * look.warp * breakup;
            y += (fbm(x0 * 2.5, y0 * 2.5, 22.0, 2, seed) - 0.5) * look.warp * breakup;
        }
        let (dx, dy) = (x - cen[0], y - cen[1]);
        let mut sd = if r0 > 0.0 {
            let a = dy.atan2(dx);
            let lobes = look.lobes * (0.3 + 0.7 * breakup);
            let rim = r0 * (1.0 + lobes * (fbm(a.cos() * 2.0 + 4.0, a.sin() * 2.0, 0.0, 3, seed) - 0.5) * 2.0);
            len(dx, if dy > 0.0 { dy / look.stretch } else { dy }) - rim
        } else {
            9.0
        };
        for spike in spikes.iter().filter(|s| inside(&s.bounds, x, y)) {
            let (d, t) = seg(x, y, spike.from, spike.to);
            let flare = if spike.bead > spike.width { spike.width * 0.5 * t } else { 0.0 };
            let mut s = d - (spike.width * (1.0 - t) + 0.002 + flare);
            if spike.bead > 0.0 {
                let bead = toward(spike.to, spike.angle, spike.bead * 0.6);
                s = smooth_min(s, len(x - bead[0], y - bead[1]) - spike.bead, 0.01);
            }
            sd = smooth_min(sd, s, if r0 > 0.0 { 0.025 } else { 0.01 });
        }
        for drop in drops.iter().filter(|d| inside(&d.bounds, x, y)) {
            let mut s = len(x - drop.head[0], y - drop.head[1]) - drop.radius;
            if drop.tail != drop.head {
                let (d, t) = seg(x, y, drop.tail, drop.head);
                s = smooth_min(s, d - drop.radius * 0.85 * t.powf(0.7), 0.006);
            }
            sd = if look.band.is_some() { smooth_min(sd, s, 0.012) } else { sd.min(s) };
        }
        if look.band.is_some() {
            // Flicked drops are lumpier
            sd += (fbm(x * 12.0, y * 12.0, 9.0, 3, seed) - 0.5) * 0.032 * breakup;
        }
        if look.mist > 0.0 {
            sd = sd.min(mist(x, y, cen, r0, look, thickness, seed));
        }
        sd += (value_fbm(x * 40.0, y * 40.0, 6.0, 2, seed) - 0.5) * 0.006 * breakup;
        let cover = fill(sd);
        if cover <= 0.0 {
            return 0.0;
        }

        cover * liquid(x, y, sd, cen, r0, seed) * border(x0, y0)
    })
}

/// The nearest fine mist dot (one candidate per lattice cell, kept more often near the body's rim), as a signed distance
fn mist(x: f32, y: f32, cen: [f32; 2], r0: f32, look: Look, thickness: f32, seed: u32) -> f32 {
    const CELL: f32 = 0.035;
    let squash = if look.band.is_some() { 0.5 } else { 1.0 };
    let (ix0, iy0) = ((x / CELL).floor() as i32, (y / CELL).floor() as i32);
    let mut sd = 9.0f32;
    for iy in iy0 - 1..=iy0 + 1 {
        for ix in ix0 - 1..=ix0 + 1 {
            let h = |k: i32| noise::cell_hash(ix, iy, k, seed);
            let (hx, hy) = ((ix as f32 + h(0)) * CELL, (iy as f32 + h(1)) * CELL);
            let rr = len(hx - cen[0], (hy - cen[1]) / squash);
            let chance = if rr > r0 * 0.9 { look.mist * (-((rr - r0) / 0.28).powi(2)).exp() } else { 0.0 };
            if h(2) < chance {
                sd = sd.min(len(x - hx, y - hy) - (0.0025 + 0.0055 * h(3).powi(2)) * thickness);
            }
        }
    }
    sd
}

/// The dried-liquid interior: a bright rim with a thinner trough inside it, soft swells, faint broken streaks from the impact, creases on the thick middle and a few bubbles
fn liquid(x: f32, y: f32, sd: f32, cen: [f32; 2], r0: f32, seed: u32) -> f32 {
    let depth_in = (-sd).max(0.0);
    let rim = (-depth_in / 0.009).exp();
    let mut v = 0.8 - 0.12 * (-((depth_in - 0.022) / 0.011).powi(2)).exp() + 0.08 * smoothstep(0.03, 0.14, depth_in);
    let (dx, dy) = (x - cen[0], y - cen[1]);
    let (r, a) = (len(dx, dy), dy.atan2(dx) / PI);
    // Broad thickness swells: the film was never level, so the body shades softly across
    v += 0.05 * (fbm(x * 2.5, y * 2.5, 35.0, 2, seed) - 0.5) * 2.0;
    // Faint streaks from the impact, broken along their length so only some stretches show
    let flow = smoothstep(0.25, 0.8, r / r0.max(0.08));
    let streaks = (value(a * 38.0, r * 4.0, 30.0, seed) - 0.5) * 1.2 + (value(a * 90.0, r * 7.0, 31.0, seed) - 0.5) * 0.8;
    let broken = 0.5 + 0.5 * smoothstep(0.45, 0.75, value(a * 12.0, r * 6.0, 36.0, seed));
    v += 0.028 * streaks * flow * broken;
    if depth_in > 0.05 {
        let cells = seed.wrapping_add(7);
        let wx = (fbm(x * 9.0, y * 9.0, 32.0, 2, seed) - 0.5) * 0.05;
        let wy = (fbm(x * 9.0, y * 9.0, 33.0, 2, seed) - 0.5) * 0.05;
        let b = nearest_border((x + wx) * 15.0 + 3.3, (y + wy) * 15.0 + 1.1, cells);
        if border_hash(&b, 0, cells) > 0.55 {
            let patch = smoothstep(0.45, 0.65, fbm(x * 3.0, y * 3.0, 34.0, 2, seed));
            v -= 0.05 * (1.0 - smoothstep(0.0, 0.05, b.distance)) * patch * smoothstep(0.05, 0.12, depth_in);
        }
    }
    v += (value(x * 260.0, y * 260.0, 12.0, seed) - 0.5) * 0.03;
    if depth_in > 0.025 {
        // One bubble candidate per lattice cell, a few kept
        const CELL: f32 = 0.07;
        let (ix0, iy0) = ((x / CELL).floor() as i32, (y / CELL).floor() as i32);
        for iy in iy0 - 1..=iy0 + 1 {
            for ix in ix0 - 1..=ix0 + 1 {
                let h = |k: i32| noise::cell_hash(ix, iy, k, seed);
                if h(23) >= 0.05 {
                    continue;
                }

                let (hx, hy) = ((ix as f32 + h(20)) * CELL, (iy as f32 + h(21)) * CELL);
                let rp = 0.004 + 0.008 * h(22);
                let d = len(x - hx, y - hy);
                v += 0.1 * (-((d - rp) / 0.002).powi(2)).exp() - if d < rp * 0.85 { 0.08 } else { 0.0 };
            }
        }
    }
    (v + (1.0 - v) * rim).clamp(0.0, 1.0)
}
