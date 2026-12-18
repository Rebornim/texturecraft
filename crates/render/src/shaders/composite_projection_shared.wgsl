// P1's constants that material_image.wgsl and composite_patterns.wgsl read too, compiled before the full file and its stub alike

// Operation.ext.y: how the fill samples its images (FLAG_* in gpu_composite_projection.rs)
const P1_NEAREST: u32 = 2u;
const P1_HQ: u32 = 4u;
const P1_CLAMP_U: u32 = 8u;
const P1_CLAMP_V: u32 = 16u;

// An image descriptor's flag: its halved levels follow its planes (gpu_tile_pattern.rs append_rgba)
const P1_IMAGE_LEVELS: u32 = 512u;

// Operation.procedural.w of P1's reads: up to three weighed pattern points already placed
const P1_PLANES_PROJECTION: u32 = 18u;

// Operation.ids.w of an image read that returns the image's alpha in every component
const P1_ALPHA_KIND: u32 = 16u;

// An image descriptor's flag: its texels are sRGB encoded (gpu_tile_pattern.rs append_rgba)
const P1_SRGB_IMAGE: u32 = 256u;

// Operation.ids.w of an image source (IMAGE_KIND_* in gpu_composite_projection.rs)
const IMAGE_KIND_SRGB_COLOR: u32 = 5u;
const IMAGE_KIND_ACES_CG: u32 = 6u;
const IMAGE_KIND_ACES_2065: u32 = 7u;
const IMAGE_KIND_SRGB_SCALAR: u32 = 8u;
const IMAGE_KIND_SRGB_SIGNED: u32 = 9u;

// sRGB encoded values as linear ones (texel srgb_to_linear)
fn p1_linearized(rgb: vec3<f32>) -> vec3<f32> {
    let encoded = clamp(rgb, vec3(0.0), vec3(1.0));
    return select(pow((encoded + 0.055) / 1.055, vec3(2.4)), encoded / 12.92, encoded <= vec3(0.04045));
}

// Whether a read of `kind` decodes sRGB: a color read as the image's file says, a read set to sRGB always
fn image_kind_is_srgb(image_flags: u32, kind: u32) -> bool {
    return (kind == 0u && (image_flags & P1_SRGB_IMAGE) != 0u)
        || kind == IMAGE_KIND_SRGB_COLOR || kind == IMAGE_KIND_SRGB_SCALAR || kind == IMAGE_KIND_SRGB_SIGNED;
}

// The channel value of image samples, linear ones where the read decodes sRGB (compose Texel::image_value)
fn image_kind_value(rgb: vec3<f32>, kind: u32) -> vec3<f32> {
    switch kind {
        case 1u, IMAGE_KIND_SRGB_SCALAR: { return vec3(dot(rgb, vec3(0.3, 0.59, 0.11))); }
        case 2u, IMAGE_KIND_SRGB_SIGNED: { return vec3(dot(rgb, vec3(0.3, 0.59, 0.11)) * 2.0 - 1.0); }
        case 4u: { return vec3(rgb.r, 1.0 - rgb.g, rgb.b); }
        case IMAGE_KIND_ACES_CG: { return ACES_CG_TO_REC709 * rgb; }
        case IMAGE_KIND_ACES_2065: { return ACES_2065_TO_REC709 * rgb; }
        default: { return rgb; }
    }
}
