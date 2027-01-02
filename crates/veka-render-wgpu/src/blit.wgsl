// Copy of the intermediate texture to the window.


@group(0) @binding(0) var blit_src: texture_2d<f32>;
@group(0) @binding(1) var blit_sampler: sampler;

struct BlitOut {
    @builtin(position) pos: vec4f,
    @location(0) uv: vec2f,
};

@vertex
fn blit_vs(@builtin(vertex_index) vi: u32) -> BlitOut {
    // A single triangle that covers the screen.
    let uv = vec2f(f32((vi << 1u) & 2u), f32(vi & 2u));
    var o: BlitOut;
    o.pos = vec4f(uv * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0), 0.0, 1.0);
    o.uv = uv;
    return o;
}

@fragment
fn blit_fs(i: BlitOut) -> @location(0) vec4f {
    return textureSample(blit_src, blit_sampler, i.uv);
}

// Toward a target without sRGB (a host texture read as sRGB bytes): the premultiplied linear color is
// encoded in sRGB here, then premultiplied again.
fn srgb_encode(c: vec3f) -> vec3f {
    let lo = c * 12.92;
    let hi = 1.055 * pow(c, vec3f(1.0 / 2.4)) - 0.055;
    return select(hi, lo, c <= vec3f(0.0031308));
}

@fragment
fn blit_fs_encode(i: BlitOut) -> @location(0) vec4f {
    let c = textureSample(blit_src, blit_sampler, i.uv);
    if c.a <= 0.0 {
        return vec4f(0.0);
    }
    let rgb = clamp(c.rgb / c.a, vec3f(0.0), vec3f(1.0));
    return vec4f(srgb_encode(rgb) * c.a, c.a);
}
