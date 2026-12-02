// Patterns drawn with a look: one opcode per look family (gpu_composite_looks.rs), each reading its record in the side table

// The farthest point (in repeats) a look is drawn at, as pattern_look::FARTHEST
const LOOK_FARTHEST: f32 = 1048576.0;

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

// The value of the look at `p` (in repeats) of its plane
fn look_pattern(layer: Operation, p: vec2<f32>) -> f32 {
    // So far out a float can't tell one cell from the next (or isn't a number): every look draws it flat
    if look_is_nan(p.x) || look_is_nan(p.y) || max(abs(p.x), abs(p.y)) > LOOK_FARTHEST {
        return 0.0;
    }

    switch layer.ids.y {
        default: { return 0.0; }
    }
}
