// Patterns drawn with a look: one opcode per look family (gpu_composite_looks.rs), each reading its record in the side table

// The cloud stack's opcode and its family words (CLOUDS_OPCODE and LookLowering::of in gpu_composite_looks.rs)
const LOOK_CLOUDS: u32 = 81u;
const CLOUDS_BASE_FREQUENCY: u32 = 1u;
const CLOUDS_OCTAVES: u32 = 2u;
const CLOUDS_PERSISTENCE: u32 = 3u;
const CLOUDS_GAMMA: u32 = 4u;
const CLOUDS_RAISED_MEAN: u32 = 5u;
const CLOUDS_RAISED_SPREAD: u32 = 6u;
const CLOUDS_MEAN: u32 = 7u;
const CLOUDS_SPREAD: u32 = 8u;
const CLOUDS_REACH: u32 = 9u;

// The cells' opcode and family words (CELLS_OPCODE and LookLowering::of in gpu_composite_looks.rs)
const LOOK_CELLS: u32 = 82u;
const CELLS_STYLE: u32 = 1u;
const CELLS_CONTROL: u32 = 2u;
const CELLS_ROUND: u32 = 0u;
const CELLS_OUTLINES: u32 = 1u;
const CELLS_FAINT: u32 = 2u;

// The cells' drawing values (the constants of cells_look.rs and cell_edge.rs)
const CELLS_FALLOFF: f32 = 0.7;
const CELLS_FALLOFF_POWER: f32 = 2.5;
const OUTLINE_HALF_WIDTH: f32 = 0.0142;
const OUTLINE_HALF_WIDTH_PER_STEP: f32 = 0.061;
const OUTLINE_SOFTNESS: f32 = 0.008;
const FAINT_LIGHTEST: f32 = 0.04;
const FAINT_SPREAD: f32 = 0.34;
const FAINT_CURVE: f32 = 1.5;
const FAINT_WAVES: u32 = 2u;
const FAINT_WANDER: f32 = 0.6;
const FAINT_HALF_WIDTH: f32 = 0.0132;
const FAINT_SOFTNESS: f32 = 0.004;
const PATCH_TONE_SALT: i32 = 2;
const EDGE_SALT: i32 = 3;
const EDGE_PAIR_STRIDE: i32 = 0x01F3;

// Farther than any cell point or edge a search finds: the start of a nearest search
const LOOK_UNREACHED: f32 = 1e30;

// The farthest point (in repeats) a look is drawn at, as pattern_look::FARTHEST
const LOOK_FARTHEST: f32 = 1048576.0;

// Disorder's two waves, one per axis (the salts of pattern_look::disordered)
const DISORDER_ACROSS_SALT: u32 = 0x6A09E667u;
const DISORDER_DOWN_SALT: u32 = 0xBB67AE85u;

// Word `index` of the look's record, whose offset high.w holds
fn look_word(layer: Operation, index: u32) -> u32 {
    return srgb[u32(layer.high.w) + index];
}

// Word `index` of the look's record, stored as f32 bits
fn look_float(layer: Operation, index: u32) -> f32 {
    return bitcast<f32>(look_word(layer, index));
}

// The repeats after which the look meets itself, 0 when it never does (PERIOD_WORD)
fn look_period(layer: Operation) -> u32 {
    return look_word(layer, 0u);
}

// Whether `v` is NaN, by its bits (a compiler may assume floats compare equal to themselves)
fn look_is_nan(v: f32) -> bool {
    return (bitcast<u32>(v) & 0x7fffffffu) > 0x7f800000u;
}

// `period` times `factor`, or 0 (never repeats) where that is past i32 as on the CPU
fn look_lattice_period(period: u32, factor: u32) -> u32 {
    if period == 0u || factor > 0x7fffffffu / period {
        return 0u;
    }

    return period * factor;
}

// One corner's gradient of tiled_gradient at `offset` from it
fn tiled_gradient_corner(corner: vec2<i32>, seed: u32, offset: vec2<f32>) -> f32 {
    let bits = bitcast<vec2<u32>>(corner);
    let hash = pcg3d(vec3(bits.x ^ (seed * 0x27D4EB2Fu), bits.y, seed));
    let gradient = vec2<f32>(hash.xy) / 4294967296.0 * 2.0 - 1.0;
    return gradient.x * offset.x + gradient.y * offset.y;
}

// Gradient noise on a plane in about 0..1 that repeats every `period` lattice cells (0: never), as noise::tiled_gradient
fn tiled_gradient(p: vec2<f32>, period: u32, seed: u32) -> f32 {
    let base = floor(p);
    let f = p - base;
    let s = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);

    // The next lattice line is one further on, or the first again where the period ends
    var first = vec2<i32>(base);
    var next = first + 1;
    if period > 0u && period <= 0x7fffffffu {
        let length = i32(period);
        first = ((first % length) + length) % length;
        next = select(first + 1, vec2(0), first + 1 == vec2(length));
    }

    let top = lerp(tiled_gradient_corner(first, seed, f), tiled_gradient_corner(vec2(next.x, first.y), seed, f - vec2(1.0, 0.0)), s.x);
    let bottom = lerp(tiled_gradient_corner(vec2(first.x, next.y), seed, f - vec2(0.0, 1.0)), tiled_gradient_corner(next, seed, f - 1.0), s.x);
    return clamp(lerp(top, bottom, s.y) / 0.7 * 0.5 + 0.5, 0.0, 1.0);
}

// The cloud stack (CloudOctaves::value after pattern_look::disordered): the Clouds family and Fine noise
fn look_clouds(layer: Operation, p: vec2<f32>) -> f32 {
    let seed = layer.ids.z;
    let period = look_period(layer);
    var point = p;
    let reach = look_float(layer, CLOUDS_REACH);
    if reach > 0.0 {
        let wave = vec2(tiled_gradient(p, period, seed ^ DISORDER_ACROSS_SALT), tiled_gradient(p, period, seed ^ DISORDER_DOWN_SALT)) * 2.0 - 1.0;
        point = p + wave * reach;
    }

    let persistence = look_float(layer, CLOUDS_PERSISTENCE);
    var sum = 0.0;
    var amplitude = 1.0;
    var total = 0.0;
    var frequency = look_word(layer, CLOUDS_BASE_FREQUENCY);
    for (var octave = 0u; octave < look_word(layer, CLOUDS_OCTAVES); octave++) {
        // Each octave gets its own seed so their lattices don't line up
        sum += amplitude * tiled_gradient(point * f32(frequency), look_lattice_period(period, frequency), seed + octave * 31u);
        total += amplitude;
        amplitude *= persistence;
        frequency = select(0xffffffffu, frequency * 2u, frequency <= 0x7fffffffu);
    }

    let average = sum / total;
    let raised = select(0.0, pow(average, look_float(layer, CLOUDS_GAMMA)), average > 0.0);
    let toned = (raised - look_float(layer, CLOUDS_RAISED_MEAN)) / look_float(layer, CLOUDS_RAISED_SPREAD);
    return clamp(look_float(layer, CLOUDS_MEAN) + toned * look_float(layer, CLOUDS_SPREAD), 0.0, 1.0);
}

// Random 0..1 value of an integer lattice cell, as noise::cell_hash
fn look_cell_hash(x: i32, y: i32, z: i32, seed: u32) -> f32 {
    return f32(pcg3d(vec3(bitcast<u32>(x) ^ (seed * 0x9E3779B9u), bitcast<u32>(y), bitcast<u32>(z))).x) / 4294967296.0;
}

// `index` of a lattice brought into 0..period when it repeats every `period` cells (0: never), as pattern_look::wrap
fn look_wrap(index: i32, period: u32) -> i32 {
    if period == 0u || period > 0x7fffffffu {
        return index;
    }

    let length = i32(period);
    return ((index % length) + length) % length;
}

// x * x * (3 - 2x) of `value` from `start` to `end`, as organic::smoothstep
fn look_smoothstep(start: f32, end: f32, value: f32) -> f32 {
    let t = clamp((value - start) / (end - start), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

// `base` to the power `exponent`, 0 at 0 as on the CPU
fn look_power(base: f32, exponent: f32) -> f32 {
    return select(0.0, pow(base, exponent), base > 0.0);
}

// The jittered point of the lattice cell at `lattice`, named by `cell` (lattice brought into the period), as nearest_cell::cell_point
fn look_cell_point(lattice: vec2<i32>, cell: vec2<i32>, seed: u32) -> vec2<f32> {
    return vec2<f32>(lattice) + vec2(look_cell_hash(cell.x, cell.y, 0, seed), look_cell_hash(cell.x, cell.y, 1, seed));
}

// The cell nearest a point (NearestCell): its lattice position, that position brought into the period, and the offset from the point to its point
struct LookNearestCell {
    lattice: vec2<i32>,
    cell: vec2<i32>,
    offset: vec2<f32>,
}

// The cell nearest `point`, as NearestCell::find
fn look_nearest_cell(point: vec2<f32>, seed: u32, period: u32) -> LookNearestCell {
    let base = vec2<i32>(floor(point));
    var nearest = LookNearestCell(base, vec2(look_wrap(base.x, period), look_wrap(base.y, period)), vec2(LOOK_UNREACHED));
    var nearest_squared = LOOK_UNREACHED;
    for (var down = -1; down <= 1; down++) {
        for (var across = -1; across <= 1; across++) {
            let lattice = base + vec2(across, down);
            let cell = vec2(look_wrap(lattice.x, period), look_wrap(lattice.y, period));
            let offset = look_cell_point(lattice, cell, seed) - point;
            let squared = dot(offset, offset);
            if squared < nearest_squared {
                nearest = LookNearestCell(lattice, cell, offset);
                nearest_squared = squared;
            }
        }
    }
    return nearest;
}

// The nearest edge of a cell (CellEdge): its distance from the point, and the wrapped neighbour it parts the cell from
struct LookCellEdge {
    distance: f32,
    other: vec2<i32>,
}

// The nearest edge of `nearest`'s cell, as NearestCell::edge
fn look_cell_edge(nearest: LookNearestCell, point: vec2<f32>, seed: u32, period: u32) -> LookCellEdge {
    var distance = LOOK_UNREACHED;
    var other = nearest.cell;
    for (var down = -2; down <= 2; down++) {
        for (var across = -2; across <= 2; across++) {
            if across == 0 && down == 0 {
                continue;
            }

            let lattice = nearest.lattice + vec2(across, down);
            let cell = vec2(look_wrap(lattice.x, period), look_wrap(lattice.y, period));
            let offset = look_cell_point(lattice, cell, seed) - point;
            let between = offset - nearest.offset;
            let length = sqrt(dot(between, between));
            if length > 0.0 {
                let across_edge = dot(0.5 * (nearest.offset + offset), between * (1.0 / length));
                if across_edge < distance {
                    distance = across_edge;
                    other = cell;
                }
            }
        }
    }
    return LookCellEdge(distance, other);
}

// A random value 0..1 of the edge between cells `first` and `second`, the same from either (CellEdge::random)
fn look_edge_random(first: vec2<i32>, second: vec2<i32>, seed: u32) -> f32 {
    let first_lower = first.x < second.x || (first.x == second.x && first.y <= second.y);
    let low = select(second, first, first_lower);
    let high = select(first, second, first_lower);
    return look_cell_hash(low.x * EDGE_PAIR_STRIDE + high.x, low.y * EDGE_PAIR_STRIDE + high.y, EDGE_SALT, seed);
}

// Cells, Cell outlines, Faint cells and Cell patches (CellsLook::value)
fn look_cells(layer: Operation, point: vec2<f32>) -> f32 {
    let seed = layer.ids.z;
    let period = look_period(layer);
    let nearest = look_nearest_cell(point, seed, period);
    let style = look_word(layer, CELLS_STYLE);
    if style == CELLS_ROUND {
        return clamp(1.0 - CELLS_FALLOFF * look_power(length(nearest.offset), CELLS_FALLOFF_POWER), 0.0, 1.0);
    }

    if style == CELLS_OUTLINES {
        let edge = OUTLINE_HALF_WIDTH + OUTLINE_HALF_WIDTH_PER_STEP * look_float(layer, CELLS_CONTROL);
        return look_smoothstep(edge - OUTLINE_SOFTNESS, edge + OUTLINE_SOFTNESS, look_cell_edge(nearest, point, seed, period).distance);
    }

    if style == CELLS_FAINT {
        let edge = look_cell_edge(nearest, point, seed, period);
        let darkness = look_float(layer, CELLS_CONTROL);
        let wave = tiled_gradient(point * f32(FAINT_WAVES), look_lattice_period(period, FAINT_WAVES), seed);
        let random = look_edge_random(nearest.cell, edge.other, seed);
        let own = (FAINT_LIGHTEST + FAINT_SPREAD * look_power(random, FAINT_CURVE)) * (1.0 - FAINT_WANDER + 2.0 * FAINT_WANDER * wave);
        let line = select(own + (1.0 - own) * (2.0 * darkness - 1.0), own * (0.5 + darkness), darkness < 0.5);
        return 1.0 - line * (1.0 - look_smoothstep(FAINT_HALF_WIDTH - FAINT_SOFTNESS, FAINT_HALF_WIDTH + FAINT_SOFTNESS, edge.distance));
    }

    return look_cell_hash(nearest.cell.x, nearest.cell.y, PATCH_TONE_SALT, seed);
}

// The value of the look at `p` (in repeats) of its plane
fn look_pattern(layer: Operation, p: vec2<f32>) -> f32 {
    // So far out a float can't tell one cell from the next (or isn't a number): every look draws it flat
    if look_is_nan(p.x) || look_is_nan(p.y) || max(abs(p.x), abs(p.y)) > LOOK_FARTHEST {
        return 0.0;
    }

    switch layer.ids.y {
        case LOOK_CLOUDS: { return look_clouds(layer, p); }
        case LOOK_CELLS: { return look_cells(layer, p); }
        default: { return 0.0; }
    }
}
