//! Woven looks that tile: Fabric weave (blocks of rounded threads), Twill weave (rope-like columns of slanted stitches), Strip weave (flat strips over and under) and Basket weave (wide strips that sink where they pass under)

use texturecraft_geom::glam::Vec2;
use texturecraft_texel::noise;
/// Which woven look to draw
pub(crate) enum Weave {
    /// Blocks of rounded threads, alternately down and across
    Fabric,
    /// Columns of slanted stitches, pushed around by `disorder` (0 to 1)
    Twill { disorder: f32 },
    /// Flat strips over and under each other, shadowed where they pass under
    Strips,
    /// Wide strips, bright where they cross over and sinking into the dark where they pass under
    Basket,
}

/// Fabric weave: blocks per repeat side, threads per block, a thread's half width as a share of its pitch and its tapered ends as a share of the block
const FABRIC_BLOCKS: f32 = 2.0;
const FABRIC_THREADS: f32 = 5.0;
const FABRIC_THREAD_HALF_WIDTH: f32 = 0.42;
const FABRIC_THREAD_END: f32 = 0.11;

/// Strip and Basket weave: cells per repeat side (one crossing each), and each strip's width as a share of its cell
const STRIP_CELLS: f32 = 2.0;
// 0.389 and 0.749, not 0.39 and 0.75: a strip edge at a round share of a cell can fall exactly on a sample point, which rounding puts on either side in different repeats
const STRIP_WIDTH: f32 = 0.389;
const BASKET_STRIP_WIDTH: f32 = 0.749;

/// Strip weave: how far (in cells) a strip darkens before passing under another, and how dark it gets there
const STRIP_SHADOW_LENGTH: f32 = 0.0625;
const STRIP_SHADOW_DEPTH: f32 = 0.24;

/// Twill weave: stitch cells per repeat side
const TWILL_CELLS: f32 = 16.0;

/// A twill stitch, in its cell: its spine starts at START and runs LENGTH cells down while bending across by BEND·s + CURVE·s² (s 0 to 1 down it)
const TWILL_START: Vec2 = Vec2::new(0.372, -0.366);
const TWILL_LENGTH: f32 = 1.6;
const TWILL_BEND: f32 = 0.892;
const TWILL_CURVE: f32 = -0.099;

/// A twill stitch's bright spine: its width (a standard deviation, in cells) and its tone from the top of the stitch to the bottom
const TWILL_SPINE_WIDTH: f32 = 0.116;
const TWILL_SPINE_TONE: [f32; 2] = [1.058, 0.644];

/// A twill stitch's grey body around the spine: its tone and half width (in cells)
const TWILL_BODY_TONE: f32 = 0.2;
const TWILL_BODY_HALF_WIDTH: f32 = 0.508;

/// How much of a twill stitch fades in at each end
const TWILL_END: f32 = 0.178;

/// How far (in stitch cells) Disorder 1 pushes the twill, and the push's waves per repeat
const TWILL_DISORDER_REACH: f32 = 3.0;
const TWILL_DISORDER_WAVES: u32 = 4;
const TWILL_ACROSS_SALT: u32 = 0x1F83_D9AB;
const TWILL_DOWN_SALT: u32 = 0x5BE0_CD19;

impl Weave {
    /// The look at `point` (in repeats), turned 45° (and so √2 larger, to keep whole repeats) when `diagonal`, meeting itself every `period` repeats when given
    pub(crate) fn value(&self, point: Vec2, diagonal: bool, seed: u32, period: Option<u32>) -> f32 {
        let point = match self {
            Weave::Twill { disorder } if *disorder > 0.0 => twill_pushed(point, *disorder, seed, period),
            _ => point,
        };

        // A shift of one repeat across or down moves half a repeat along each turned axis: every look here repeats then too
        let point = if diagonal { Vec2::new(point.x + point.y, point.y - point.x) * 0.5 } else { point };
        match self {
            Weave::Fabric => fabric(point),
            Weave::Twill { .. } => twill(point),
            Weave::Strips => strips(point, STRIP_WIDTH, false),
            Weave::Basket => strips(point, BASKET_STRIP_WIDTH, true),
        }
    }
}

/// Fabric weave: rounded threads with a curved top, filling each block, down in one and across in the next
fn fabric(point: Vec2) -> f32 {
    let block = point * FABRIC_BLOCKS;
    let (column, row) = (block.x.floor(), block.y.floor());
    let inside = block - Vec2::new(column, row);
    let down = (column + row).rem_euclid(2.0) < 1.0;
    let (across, along) = if down { (inside.x, inside.y) } else { (inside.y, inside.x) };

    let from_middle = ((across * FABRIC_THREADS).fract() - 0.5) / FABRIC_THREAD_HALF_WIDTH;
    let profile = (1.0 - from_middle * from_middle).max(0.0);
    let end = (along.min(1.0 - along) / FABRIC_THREAD_END).clamp(0.0, 1.0);
    profile * (1.0 - (1.0 - end) * (1.0 - end))
}

/// Strip weave (`sinking` false) and Basket weave (`sinking` true): one strip down and one across per cell, crossing in its middle, alternately over and under
fn strips(point: Vec2, width: f32, sinking: bool) -> f32 {
    let cell = point * STRIP_CELLS;
    let (column, row) = (cell.x.floor(), cell.y.floor());
    let inside = cell - Vec2::new(column, row);
    let half = width * 0.5;
    let (in_down, in_across) = ((inside.x - 0.5).abs() < half, (inside.y - 0.5).abs() < half);
    if in_down && in_across {
        return 1.0;
    }

    // Which strip crosses over in this cell; the two looks are drawn with opposite ones on top
    let down_on_top = ((column + row).rem_euclid(2.0) < 1.0) != sinking;

    // Past the crossing band (in cells), a strip is in the gap that leads to this cell's crossing
    let tone = |along: f32, on_top: bool| {
        let past = (along - 0.5).abs() - half;
        if sinking {
            // Highest over its crossing, down to the gap's middle at half way, and lowest where it passes under
            let toward = (past / (1.0 - width)).clamp(0.0, 1.0);
            if on_top { 1.0 - toward } else { toward }
        } else if on_top {
            1.0
        } else {
            1.0 - STRIP_SHADOW_DEPTH * (1.0 - past / STRIP_SHADOW_LENGTH).clamp(0.0, 1.0)
        }
    };

    if in_down {
        tone(inside.y, down_on_top)
    } else if in_across {
        tone(inside.x, !down_on_top)
    } else {
        0.0
    }
}

/// Twill weave: one stitch per cell, each a bright bent spine in a grey body, stacked into columns like a twisted rope
fn twill(point: Vec2) -> f32 {
    let cell = point * TWILL_CELLS;
    let inside = cell - cell.floor();

    let mut value: f32 = 0.0;
    for down in -1..=1 {
        let along = (inside.y - TWILL_START.y - down as f32) / TWILL_LENGTH;
        if !(0.0..1.0).contains(&along) {
            continue;
        }
        let end = (along.min(1.0 - along) / TWILL_END).min(1.0);
        let end = (end * std::f32::consts::FRAC_PI_2).sin();
        let spine_tone = TWILL_SPINE_TONE[0] + (TWILL_SPINE_TONE[1] - TWILL_SPINE_TONE[0]) * along;
        for across in -1..=1 {
            let from_spine = inside.x - (TWILL_START.x + across as f32 + TWILL_BEND * along + TWILL_CURVE * along * along);
            let spine = (-0.5 * (from_spine / TWILL_SPINE_WIDTH).powi(2)).exp() * spine_tone;
            let body = TWILL_BODY_TONE * (1.0 - (from_spine / TWILL_BODY_HALF_WIDTH).powi(2)).max(0.0).powf(0.25);
            value = value.max(spine.max(body) * end);
        }
    }
    value.clamp(0.0, 1.0)
}

/// `point` pushed up to `disorder` × [`TWILL_DISORDER_REACH`] stitch cells by waves that repeat with the pattern
fn twill_pushed(point: Vec2, disorder: f32, seed: u32, period: Option<u32>) -> Vec2 {
    let wave_period = period.map(|repeats| repeats.saturating_mul(TWILL_DISORDER_WAVES));
    let waves = point * TWILL_DISORDER_WAVES as f32;
    let wave = |salt: u32| noise::tiled_gradient(waves.to_array(), wave_period, seed ^ salt) * 2.0 - 1.0;
    let reach = disorder * TWILL_DISORDER_REACH / TWILL_CELLS;
    point + Vec2::new(wave(TWILL_ACROSS_SALT), wave(TWILL_DOWN_SALT)) * reach
}
