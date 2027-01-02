// What a backdrop effect reads in a window whose views gave the picture of what is behind it
// (`DrawList::behind`): what the window drew, over that picture, which is never drawn itself.

struct Behind {
    // Where the picture lies, in pixels: x, y, width, height.
    rect: vec4f,
    // x: 1 when its bytes are sRGB in a format without sRGB.
    how: vec4f,
    // Where the picture is not: linear, premultiplied.
    around: vec4f,
};

@group(0) @binding(0) var drawn: texture_2d<f32>;
@group(0) @binding(1) var drawn_sampler: sampler;
@group(1) @binding(0) var picture: texture_2d<f32>;
@group(1) @binding(1) var picture_sampler: sampler;
@group(2) @binding(0) var<uniform> behind: Behind;

@vertex
fn behind_vs(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4f {
    let uv = vec2f(f32((vi << 1u) & 2u), f32(vi & 2u));
    return vec4f(uv * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0), 0.0, 1.0);
}

fn srgb_decode(c: vec3f) -> vec3f {
    let lo = c / 12.92;
    let hi = pow((c + 0.055) / 1.055, vec3f(2.4));
    return select(hi, lo, c <= vec3f(0.04045));
}

@fragment
fn behind_fs(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let top = textureLoad(drawn, vec2i(pos.xy), 0);
    let uv = (pos.xy - behind.rect.xy) / behind.rect.zw;
    // What is behind is opaque, whatever the alpha of a capture says.
    var c = textureSampleLevel(picture, picture_sampler, uv, 0.0).rgb;
    if (behind.how.x > 0.5) {
        c = srgb_decode(c);
    }
    let here = all(uv >= vec2f(0.0)) && all(uv <= vec2f(1.0));
    let under = select(behind.around, vec4f(c, 1.0), here);
    return top + under * (1.0 - top.a);
}
