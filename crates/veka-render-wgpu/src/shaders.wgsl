// Shaders of Veka's wgpu renderer. The SDF formulas are the same as in `veka-graphics/src/shape.rs`.

struct Globals {
    // Size of the target in pixels.
    viewport: vec2f,
    _pad: vec2f,
    // The rounded clips, in pixels (`RoundClips`): min.xy, max.xy, then their radii.
    clip_rects: array<vec4f, 2>,
    clip_radii: array<vec4f, 2>,
};

@group(0) @binding(0) var<uniform> globals: Globals;

fn to_clip(px: vec2f) -> vec4f {
    let n = px / globals.viewport * 2.0 - 1.0;
    return vec4f(n.x, -n.y, 0.0, 1.0);
}

// Deux triangles : 0 1 2, 2 1 3 → coins (0,0) (1,0) (0,1) (1,1).
fn corner(vi: u32) -> vec2f {
    var c = array<vec2f, 6>(
        vec2f(0.0, 0.0), vec2f(1.0, 0.0), vec2f(0.0, 1.0),
        vec2f(0.0, 1.0), vec2f(1.0, 0.0), vec2f(1.0, 1.0),
    );
    return c[vi];
}

// ---------------------------------------------------------------- Formes

struct ShapeIn {
    @location(0) rect: vec4f,     // x, y, width, height (local space, points)
    @location(1) radii: vec4f,    // haut-gauche, haut-droite, bas-droite, bas-gauche
    @location(2) color: vec4f,    // linear, premultiplied
    @location(3) xform: vec4f,    // a, b, c, d  (local → pixels)
    @location(4) extra: vec4f,    // tx, ty, kind (0 box, 1 ellipse), width of the stroke (0 = fill)
    @location(5) fill: vec4f,     // fill (0 plain, 1 linear, 2 radial, 3 elliptical, 4 angular, 5 mesh), ramp x, ramp v
    @location(6) geo: vec4f,      // geometry of the gradient (local space)
    @location(7) geo2: vec4f,
};

struct ShapeOut {
    @builtin(position) pos: vec4f,
    @location(0) local: vec2f,
    @location(1) @interpolate(flat) rect: vec4f,
    @location(2) @interpolate(flat) radii: vec4f,
    @location(3) @interpolate(flat) color: vec4f,
    @location(4) @interpolate(flat) kind_stroke: vec2f,
    @location(5) @interpolate(flat) fill: vec4f,
    @location(6) @interpolate(flat) geo: vec4f,
    @location(7) @interpolate(flat) geo2: vec4f,
};

@group(1) @binding(0) var ramps: texture_2d<f32>;
@group(1) @binding(1) var ramps_sampler: sampler;

const RAMPS_SIZE: f32 = 1024.0;
const RAMP_LEN: f32 = 256.0;
const TAU: f32 = 6.28318530718;

@vertex
fn shape_vs(@builtin(vertex_index) vi: u32, i: ShapeIn) -> ShapeOut {
    let a = i.xform.x; let b = i.xform.y; let c = i.xform.z; let d = i.xform.w;
    // Margin for antialiasing (≈ 2 px) and half of the stroke.
    let px_scale = max(sqrt(abs(a * d - b * c)), 1e-4);
    let margin = 2.0 / px_scale + i.extra.w * 0.5;
    let lo = i.rect.xy - vec2f(margin);
    let size = i.rect.zw + vec2f(2.0 * margin);
    let local = lo + corner(vi) * size;
    let px = vec2f(a * local.x + c * local.y + i.extra.x, b * local.x + d * local.y + i.extra.y);
    var o: ShapeOut;
    o.pos = to_clip(px);
    o.local = local;
    o.rect = i.rect;
    o.radii = i.radii;
    o.color = i.color;
    o.kind_stroke = i.extra.zw;
    o.fill = i.fill;
    o.geo = i.geo;
    o.geo2 = i.geo2;
    return o;
}

// Color of a gradient at the point `p` (local space). Linear and premultiplied, read in the atlas.
fn gradient(p: vec2f, fill: vec4f, geo: vec4f, geo2: vec4f) -> vec4f {
    let kind = i32(fill.x + 0.5);
    if (kind == 5) {
        let uv = (p - geo.xy) / max(geo.zw, vec2f(1e-4));
        let at = mix(geo2.xy, geo2.zw, clamp(uv, vec2f(0.0), vec2f(1.0)));
        return textureSampleLevel(ramps, ramps_sampler, at, 0.0);
    }
    var t = 0.0;
    if (kind == 1) {
        let d = geo.zw - geo.xy;
        t = dot(p - geo.xy, d) / max(dot(d, d), 1e-6);
    } else if (kind == 2) {
        t = (length(p - geo.xy) - geo.z) / max(geo.w - geo.z, 1e-4);
    } else if (kind == 3) {
        let r = length((p - geo.xy) / max(geo.zw, vec2f(1e-4)));
        t = (r - geo2.x) / max(geo2.y - geo2.x, 1e-4);
    } else if (kind == 4) {
        let d = p - geo.xy;
        // Clockwise from +X (y down).
        let a = atan2(d.y, d.x) - geo.z;
        let turn = a - floor(a / TAU) * TAU;
        t = turn / max(abs(geo.w), 1e-4);
    }
    t = clamp(t, 0.0, 1.0);
    let u = (fill.y + 0.5 + t * (RAMP_LEN - 1.0)) / RAMPS_SIZE;
    return textureSampleLevel(ramps, ramps_sampler, vec2f(u, fill.z), 0.0);
}

fn sd_round_box(p: vec2f, half: vec2f, radii: vec4f) -> f32 {
    var r = radii.x;                       // haut-gauche
    if (p.x >= 0.0 && p.y < 0.0) { r = radii.y; }   // haut-droite
    if (p.x >= 0.0 && p.y >= 0.0) { r = radii.z; }  // bas-droite
    if (p.x < 0.0 && p.y >= 0.0) { r = radii.w; }   // bas-gauche
    let q = abs(p) - half + vec2f(r);
    return length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

fn sd_ellipse(p: vec2f, half: vec2f) -> f32 {
    if (half.x <= 0.0 || half.y <= 0.0) { return length(p); }
    return (length(p / half) - 1.0) * min(half.x, half.y);
}

// How much of the pixel at `px` the rounded clips let through.
fn clip_coverage(px: vec2f) -> f32 {
    var kept = 1.0;
    for (var k = 0; k < 2; k++) {
        let r = globals.clip_rects[k];
        if (r.z <= r.x) { break; }
        let half = (r.zw - r.xy) * 0.5;
        let p = px - r.xy - half;
        let radii = globals.clip_radii[k];
        var d: f32;
        if (radii.x < 0.0) { d = sd_ellipse(p, half); } else { d = sd_round_box(p, half, radii); }
        kept *= clamp(0.5 - d, 0.0, 1.0);
    }
    return kept;
}

@fragment
fn shape_fs(i: ShapeOut) -> @location(0) vec4f {
    let half = i.rect.zw * 0.5;
    let p = i.local - (i.rect.xy + half);
    var d: f32;
    if (i.kind_stroke.x > 0.5) { d = sd_ellipse(p, half); } else { d = sd_round_box(p, half, i.radii); }
    if (i.kind_stroke.y > 0.0) { d = abs(d) - i.kind_stroke.y * 0.5; }
    let w = max(fwidth(d), 1e-4);
    let coverage = clamp(0.5 - d / w, 0.0, 1.0);
    var color = i.color;
    if (i.fill.x > 0.5) {
        color = gradient(i.local, i.fill, i.geo, i.geo2) * i.color;
    }
    return color * coverage * clip_coverage(i.pos.xy);
}

// ---------------------------------------------------------------- Chemins (`Canvas`)

struct PathIn {
    @location(0) position_local: vec4f, // pixels, then space of the path
    @location(1) coverage: vec4f,       // s, k : couverture clamp((1 - |s|) k, 0, 1)
    @location(2) color: vec4f,
    @location(3) fill: vec4f,
    @location(4) geo: vec4f,
    @location(5) geo2: vec4f,
};

struct PathOut {
    @builtin(position) pos: vec4f,
    @location(0) local: vec2f,
    @location(1) s: f32,
    @location(2) @interpolate(flat) k: f32,
    @location(3) @interpolate(flat) color: vec4f,
    @location(4) @interpolate(flat) fill: vec4f,
    @location(5) @interpolate(flat) geo: vec4f,
    @location(6) @interpolate(flat) geo2: vec4f,
};

@vertex
fn path_vs(i: PathIn) -> PathOut {
    var o: PathOut;
    o.pos = to_clip(i.position_local.xy);
    o.local = i.position_local.zw;
    o.s = i.coverage.x;
    o.k = i.coverage.y;
    o.color = i.color;
    o.fill = i.fill;
    o.geo = i.geo;
    o.geo2 = i.geo2;
    return o;
}

@fragment
fn path_fs(i: PathOut) -> @location(0) vec4f {
    let coverage = clamp((1.0 - abs(i.s)) * i.k, 0.0, 1.0);
    var color = i.color;
    if (i.fill.x > 0.5) {
        color = gradient(i.local, i.fill, i.geo, i.geo2) * i.color;
    }
    return color * coverage * clip_coverage(i.pos.xy);
}

// ---------------------------------------------------------------- Glyphes

@group(1) @binding(0) var atlas: texture_2d<f32>;
@group(1) @binding(1) var atlas_sampler: sampler;

struct GlyphIn {
    @location(0) rect: vec4f,   // pixels
    @location(1) uv: vec4f,     // u0, v0, u1, v1
    @location(2) color: vec4f,  // linear, premultiplied
};

struct GlyphOut {
    @builtin(position) pos: vec4f,
    @location(0) uv: vec2f,
    @location(1) @interpolate(flat) color: vec4f,
};

@vertex
fn glyph_vs(@builtin(vertex_index) vi: u32, i: GlyphIn) -> GlyphOut {
    let c = corner(vi);
    var o: GlyphOut;
    o.pos = to_clip(i.rect.xy + c * i.rect.zw);
    o.uv = mix(i.uv.xy, i.uv.zw, c);
    o.color = i.color;
    return o;
}

// A glyph with its own colors (emoji), from the color texture: not premultiplied, as an image.
@fragment
fn color_glyph_fs(i: GlyphOut) -> @location(0) vec4f {
    let t = textureSample(atlas, atlas_sampler, i.uv);
    return vec4f(t.rgb * t.a, t.a) * i.color * clip_coverage(i.pos.xy);
}

struct ImageIn {
    @location(0) axes: vec4f,     // the top side, the left side (pixels)
    @location(1) uv: vec4f,       // u0, v0, u1, v1
    @location(2) color: vec4f,    // linear, premultiplied
    @location(3) origin: vec2f,   // the top-left corner (pixels)
    @location(4) smooth_sides: f32,
};

struct ImageOut {
    @builtin(position) pos: vec4f,
    @location(0) at: vec2f,       // 0 to 1 in the image
    @location(1) @interpolate(flat) uv: vec4f,
    @location(2) @interpolate(flat) color: vec4f,
    @location(3) @interpolate(flat) size: vec2f,   // pixels; 0: the sides are those of the pixels
};

@vertex
fn image_vs(@builtin(vertex_index) vi: u32, i: ImageIn) -> ImageOut {
    let size = vec2f(length(i.axes.xy), length(i.axes.zw)) * i.smooth_sides;
    var c = corner(vi);
    // One pixel more on each side, to smooth it.
    if (i.smooth_sides > 0.0) { c += (c * 2.0 - 1.0) / max(size, vec2f(0.001)); }
    var o: ImageOut;
    o.pos = to_clip(i.origin + c.x * i.axes.xy + c.y * i.axes.zw);
    o.at = c;
    o.uv = i.uv;
    o.color = i.color;
    o.size = size;
    return o;
}

fn image_uv(i: ImageOut) -> vec2f {
    return mix(i.uv.xy, i.uv.zw, clamp(i.at, vec2f(0.0), vec2f(1.0)));
}

fn image_coverage(i: ImageOut) -> f32 {
    var sides = 1.0;
    if (i.size.x > 0.0) {
        let inside = min(i.at, 1.0 - i.at) * i.size;
        sides = clamp(inside.x + 0.5, 0.0, 1.0) * clamp(inside.y + 0.5, 0.0, 1.0);
    }
    return sides * clip_coverage(i.pos.xy);
}

@fragment
fn image_fs(i: ImageOut) -> @location(0) vec4f {
    // The image has a non-premultiplied alpha; `color` holds the opacity (premultiplied).
    let t = textureSample(atlas, atlas_sampler, image_uv(i));
    return vec4f(t.rgb * t.a, t.a) * i.color * image_coverage(i);
}

// A host texture in a format without sRGB whose bytes are sRGB (an SFML texture, most game textures).
fn srgb_decode(c: vec3f) -> vec3f {
    let lo = c / 12.92;
    let hi = pow((c + 0.055) / 1.055, vec3f(2.4));
    return select(hi, lo, c <= vec3f(0.04045));
}

@fragment
fn image_fs_srgb_bytes(i: ImageOut) -> @location(0) vec4f {
    let t = textureSample(atlas, atlas_sampler, image_uv(i));
    return vec4f(srgb_decode(t.rgb) * t.a, t.a) * i.color * image_coverage(i);
}

@fragment
fn glyph_fs(i: GlyphOut) -> @location(0) vec4f {
    let coverage = textureSample(atlas, atlas_sampler, i.uv).r;
    return i.color * coverage * clip_coverage(i.pos.xy);
}

