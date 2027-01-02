// Blur of the backdrop, tinted. Formulas taken from VekaUI (`VekaBackdrop.usf`). Compiled after
// `backdrop_common.wgsl`.

struct EffectIn {
    @location(0) rect: vec4f,     // local space, points
    @location(1) radii: vec4f,
    @location(2) xform: vec4f,    // a, b, c, d (local → pixels)
    @location(3) extra: vec4f,    // tx, ty, kind (0 box, 1 ellipse), opacity
    @location(4) params: vec4f,   // blur level (log2 of the radius in pixels), saturation, grain, reduced quality
    @location(5) tint: vec4f,     // linear, a = share of the tint
    @location(6) region: vec4f,   // captured area, pixels: min.xy, max.xy
};

struct EffectOut {
    @builtin(position) pos: vec4f,
    @location(0) local: vec2f,
    @location(1) @interpolate(flat) rect: vec4f,
    @location(2) @interpolate(flat) radii: vec4f,
    @location(3) @interpolate(flat) extra: vec4f,
    @location(4) @interpolate(flat) params: vec4f,
    @location(5) @interpolate(flat) tint: vec4f,
    @location(6) @interpolate(flat) region: vec4f,
};

@vertex
fn effect_vs(@builtin(vertex_index) vi: u32, i: EffectIn) -> EffectOut {
    let a = i.xform.x; let b = i.xform.y; let c = i.xform.z; let d = i.xform.w;
    let px_scale = max(sqrt(abs(a * d - b * c)), 1e-4);
    let margin = 2.0 / px_scale;
    let lo = i.rect.xy - vec2f(margin);
    let size = i.rect.zw + vec2f(2.0 * margin);
    let local = lo + veka_corner(vi) * size;
    let px = vec2f(a * local.x + c * local.y + i.extra.x, b * local.x + d * local.y + i.extra.y);
    let n = px / veka_globals.viewport * 2.0 - 1.0;
    var o: EffectOut;
    o.pos = vec4f(n.x, -n.y, 0.0, 1.0);
    o.local = local;
    o.rect = i.rect;
    o.radii = i.radii;
    o.extra = i.extra;
    o.params = i.params;
    o.tint = i.tint;
    o.region = i.region;
    return o;
}

// Stable grain per pixel, in [-0.5, 0.5].
fn grain(px: vec2f) -> f32 {
    return fract(sin(dot(floor(px), vec2f(12.9898, 78.233))) * 43758.5453) - 0.5;
}

@fragment
fn effect_fs(i: EffectOut) -> @location(0) vec4f {
    let half = i.rect.zw * 0.5;
    let p = i.local - (i.rect.xy + half);
    var d: f32;
    if (i.extra.z > 0.5) { d = veka_sd_ellipse(p, half); } else { d = veka_sd_round_box(p, half, i.radii); }
    let w = max(fwidth(d), 1e-4);
    let coverage = clamp(0.5 - d / w, 0.0, 1.0) * i.extra.w;
    if (coverage <= 0.0) {
        discard;
    }
    let px = i.pos.xy;
    let lf = clamp(i.params.x, 0.0, 7.0);
    var k = i32(floor(lf));
    var mixv = lf - floor(lf);
    if (i.params.w > 0.5) {
        k = i32(round(lf));
        mixv = 0.0;
    }
    var b = veka_level(k, px, i.region);
    if (mixv > 0.001) {
        b = mix(b, veka_level(k + 1, px, i.region), mixv);
    }
    // Color not premultiplied, saturated, tinted, then the grain.
    var c = b.rgb / max(b.a, 1e-4);
    let luma = dot(c, vec3f(0.2126, 0.7152, 0.0722));
    c = mix(vec3f(luma), c, i.params.y);
    c = mix(c, i.tint.rgb, i.tint.a);
    c += grain(px) * i.params.z;
    let a = mix(b.a, 1.0, i.tint.a);
    return vec4f(max(c, vec3f(0.0)) * a, a) * coverage * veka_clip_coverage(i.pos.xy);
}
