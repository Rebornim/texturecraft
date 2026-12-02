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

// The value of the look at `p` (in repeats) of its plane
fn look_pattern(layer: Operation, p: vec2<f32>) -> f32 {
    // So far out a float can't tell one cell from the next (or isn't a number): every look draws it flat
    if look_is_nan(p.x) || look_is_nan(p.y) || max(abs(p.x), abs(p.y)) > LOOK_FARTHEST {
        return 0.0;
    }

    switch layer.ids.y {
        case LOOK_CLOUDS: { return look_clouds(layer, p); }
        default: { return 0.0; }
    }
}
