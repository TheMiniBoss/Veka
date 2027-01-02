// What every effect over the backdrop shares: the blur pyramid (`backdrop_pass.wgsl`), the rounded clips and the
// field of the shapes that merge. Compiled before `backdrop_effect.wgsl` and `waves.wgsl`, and after the source
// of a backdrop shader of an app: hence the `veka_` names.

struct VekaGlobals {
    viewport: vec2f,
    _pad: vec2f,
    // The rounded clips, in pixels (`RoundClips`): min.xy, max.xy, then their radii.
    clip_rects: array<vec4f, 2>,
    clip_radii: array<vec4f, 2>,
};

@group(0) @binding(0) var<uniform> veka_globals: VekaGlobals;

@group(1) @binding(0) var veka_level0: texture_2d<f32>;
@group(1) @binding(1) var veka_level1: texture_2d<f32>;
@group(1) @binding(2) var veka_level2: texture_2d<f32>;
@group(1) @binding(3) var veka_level3: texture_2d<f32>;
@group(1) @binding(4) var veka_level4: texture_2d<f32>;
@group(1) @binding(5) var veka_level5: texture_2d<f32>;
@group(1) @binding(6) var veka_level6: texture_2d<f32>;
@group(1) @binding(7) var veka_level7: texture_2d<f32>;
@group(1) @binding(8) var veka_level_sampler: sampler;

fn veka_corner(vi: u32) -> vec2f {
    var c = array<vec2f, 6>(
        vec2f(0.0, 0.0), vec2f(1.0, 0.0), vec2f(0.0, 1.0),
        vec2f(0.0, 1.0), vec2f(1.0, 0.0), vec2f(1.0, 1.0),
    );
    return c[vi];
}

fn veka_sd_round_box(p: vec2f, half: vec2f, radii: vec4f) -> f32 {
    var r = radii.x;
    if (p.x >= 0.0 && p.y < 0.0) { r = radii.y; }
    if (p.x >= 0.0 && p.y >= 0.0) { r = radii.z; }
    if (p.x < 0.0 && p.y >= 0.0) { r = radii.w; }
    let q = abs(p) - half + vec2f(r);
    return length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

fn veka_sd_ellipse(p: vec2f, half: vec2f) -> f32 {
    if (half.x <= 0.0 || half.y <= 0.0) { return length(p); }
    return (length(p / half) - 1.0) * min(half.x, half.y);
}

// Level `k` of the pyramid at the pixel `px` of the window, without leaving the captured area.
fn veka_level(k: i32, px: vec2f, region: vec4f) -> vec4f {
    let f = exp2(f32(k));
    let lo = floor(region.xy / f) + vec2f(0.5);
    let hi = ceil(region.zw / f) - vec2f(0.5);
    let t = clamp(px / f, lo, max(lo, hi));
    switch k {
        case 0: { return textureSampleLevel(veka_level0, veka_level_sampler, t / vec2f(textureDimensions(veka_level0)), 0.0); }
        case 1: { return textureSampleLevel(veka_level1, veka_level_sampler, t / vec2f(textureDimensions(veka_level1)), 0.0); }
        case 2: { return textureSampleLevel(veka_level2, veka_level_sampler, t / vec2f(textureDimensions(veka_level2)), 0.0); }
        case 3: { return textureSampleLevel(veka_level3, veka_level_sampler, t / vec2f(textureDimensions(veka_level3)), 0.0); }
        case 4: { return textureSampleLevel(veka_level4, veka_level_sampler, t / vec2f(textureDimensions(veka_level4)), 0.0); }
        case 5: { return textureSampleLevel(veka_level5, veka_level_sampler, t / vec2f(textureDimensions(veka_level5)), 0.0); }
        case 6: { return textureSampleLevel(veka_level6, veka_level_sampler, t / vec2f(textureDimensions(veka_level6)), 0.0); }
        default: { return textureSampleLevel(veka_level7, veka_level_sampler, t / vec2f(textureDimensions(veka_level7)), 0.0); }
    }
}

// How much of the pixel at `px` the rounded clips let through.
fn veka_clip_coverage(px: vec2f) -> f32 {
    var kept = 1.0;
    for (var k = 0; k < 2; k++) {
        let r = veka_globals.clip_rects[k];
        if (r.z <= r.x) { break; }
        let half = (r.zw - r.xy) * 0.5;
        let p = px - r.xy - half;
        let radii = veka_globals.clip_radii[k];
        var d: f32;
        if (radii.x < 0.0) { d = veka_sd_ellipse(p, half); } else { d = veka_sd_round_box(p, half, radii); }
        kept *= clamp(0.5 - d, 0.0, 1.0);
    }
    return kept;
}

struct VekaShapeGpu {
    rect: vec4f,    // local space: x, y, width, height
    radii: vec4f,
    kind: vec4f,    // x: 0 box, 1 ellipse
};

@group(2) @binding(0) var<storage, read> veka_surface_shapes: array<VekaShapeGpu>;

fn veka_smooth_min(a: f32, b: f32, k: f32) -> f32 {
    if (k <= 0.0) { return min(a, b); }
    let h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0);
    return mix(b, a, h) - k * h * (1.0 - h);
}

// Signed distance (local space) to the merged shapes.
fn veka_surface_field(p: vec2f, first: u32, count: u32, k: f32) -> f32 {
    var dist = 1e6;
    for (var j = 0u; j < count; j++) {
        let s = veka_surface_shapes[first + j];
        let half = s.rect.zw * 0.5;
        let q = p - (s.rect.xy + half);
        var dj: f32;
        if (s.kind.x > 0.5) { dj = veka_sd_ellipse(q, half); } else { dj = veka_sd_round_box(q, half, s.radii); }
        if (j == 0u) { dist = dj; } else { dist = veka_smooth_min(dist, dj, k); }
    }
    return dist;
}

fn veka_blurred(px: vec2f, k: i32, mixv: f32, region: vec4f) -> vec4f {
    var b = veka_level(k, px, region);
    if (mixv > 0.001) {
        b = mix(b, veka_level(k + 1, px, region), mixv);
    }
    return b;
}
