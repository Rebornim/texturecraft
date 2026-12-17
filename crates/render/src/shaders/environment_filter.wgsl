// An image environment's rough levels, matching the CPU filter in ibl.rs (the oracle): box-halved source pyramid, then GGX taps per texel

@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var result: texture_storage_2d<rgba16float, write>;

// Per tap: the half vector around +z (xyz) and the pyramid level it reads (w)
@group(0) @binding(2) var<storage, read> taps: array<vec4<f32>>;

const PI: f32 = 3.14159265359;

// Texel (x, y) of pyramid level `level`, wrapping around in x and clamped in y (EnvImage::get)
fn texel(x: i32, y: i32, level: u32) -> vec3<f32> {
    let size = vec2<i32>(textureDimensions(source, level));
    let at = vec2<i32>(((x % size.x) + size.x) % size.x, clamp(y, 0, size.y - 1));
    return textureLoad(source, at, level).rgb;
}

// Bilinear read of pyramid level `level` at equirect place `at`, with exact weights (EnvImage::sample; a sampler's weights are coarser)
fn bilinear(at: vec2<f32>, level: u32) -> vec3<f32> {
    let size = vec2<f32>(textureDimensions(source, level));
    let f = vec2<f32>(fract(at.x), at.y) * size - 0.5;
    let base = floor(f);
    let t = f - base;
    let x = i32(base.x);
    let y = i32(base.y);
    let above = mix(texel(x, y, level), texel(x + 1, y, level), t.x);
    let below = mix(texel(x, y + 1, level), texel(x + 1, y + 1, level), t.x);
    return mix(above, below, t.y);
}

// The pyramid at fractional level `lod`: the finer level blended toward the next coarser one (filter_level's fetch)
fn trilinear(at: vec2<f32>, lod: f32) -> vec3<f32> {
    let finer = u32(floor(lod));
    let blend = lod - floor(lod);
    let from_finer = bilinear(at, finer);
    if blend <= 1e-3 || finer + 1u >= textureNumLevels(source) {
        return from_finer;
    }

    return mix(from_finer, bilinear(at, finer + 1u), blend);
}

// One box halving of the finer pyramid level `source` into `result`, wrapping around in x and clamped in y (EnvImage::half)
@compute @workgroup_size(8, 8)
fn halve(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = textureDimensions(result);
    if any(id.xy >= size) {
        return;
    }

    let finer = textureDimensions(source);
    var sum = vec3<f32>(0.0);
    for (var y = 0u; y < 2u; y++) {
        for (var x = 0u; x < 2u; x++) {
            let at = vec2<u32>((2u * id.x + x) % finer.x, min(2u * id.y + y, finer.y - 1u));
            sum += textureLoad(source, at, 0).rgb;
        }
    }
    textureStore(result, id.xy, vec4<f32>(sum * 0.25, 1.0));
}

// One texel of a rough level: the n·l-weighted mean of its taps, each reflected about the texel's direction (n = v)
@compute @workgroup_size(8, 8)
fn filter_level(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = textureDimensions(result);
    if any(id.xy >= size) {
        return;
    }

    let uv = (vec2<f32>(id.xy) + 0.5) / vec2<f32>(size);
    let theta = PI * uv.y;
    let phi = 2.0 * PI * uv.x;
    let n = vec3<f32>(sin(theta) * cos(phi), cos(theta), sin(theta) * sin(phi));
    let up = select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0), abs(n.y) < 0.999);
    let tx = normalize(cross(up, n));
    let ty = cross(n, tx);
    var sum = vec3<f32>(0.0);
    var weights = 0.0;
    for (var i = 0u; i < arrayLength(&taps); i++) {
        let tap = taps[i];
        let weight = 2.0 * tap.z * tap.z - 1.0;
        if weight <= 0.0 {
            continue;
        }

        let d = (tx * tap.x + ty * tap.y + n * tap.z) * (2.0 * tap.z) - n;
        let at = vec2<f32>(atan2(d.z, d.x) / (2.0 * PI), acos(clamp(d.y, -1.0, 1.0)) / PI);
        sum += trilinear(at, tap.w) * weight;
        weights += weight;
    }
    textureStore(result, id.xy, vec4<f32>(sum / max(weights, 1e-6), 1.0));
}
