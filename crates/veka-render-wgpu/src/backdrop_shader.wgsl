// Calls a shader of the app that draws from what is behind the view (`.backdrop_effect`). Compiled after the
// app's source and `backdrop_common.wgsl`; the fragment stage is generated (`shader.rs`).

struct VekaBackdropIn {
    @location(0) rect: vec4f,      // box of all the shapes (local space)
    @location(1) xform: vec4f,     // a, b, c, d (local → pixels)
    @location(2) extra: vec4f,     // tx, ty, first shape, number of shapes
    @location(3) region: vec4f,
    @location(4) settings: vec4f,  // highest blur level, merging, opacity, reduced quality
    @location(5) pointer: vec4f,   // pointer (from the corner of the box), present, margin
    @location(6) tint: vec4f,
};

struct VekaBackdropOut {
    @builtin(position) pos: vec4f,
    @location(0) position: vec2f,
    @location(1) @interpolate(flat) rect: vec4f,
    @location(2) @interpolate(flat) xform: vec4f,
    @location(3) @interpolate(flat) extra: vec4f,
    @location(4) @interpolate(flat) region: vec4f,
    @location(5) @interpolate(flat) settings: vec4f,
    @location(6) @interpolate(flat) pointer: vec4f,
    @location(7) @interpolate(flat) tint: vec4f,
};

@vertex
fn veka_vs(@builtin(vertex_index) vi: u32, i: VekaBackdropIn) -> VekaBackdropOut {
    let m = i.xform;
    let margin = i.pointer.w + 2.0 / max(sqrt(abs(m.x * m.w - m.y * m.z)), 1e-4);
    let position = veka_corner(vi) * (i.rect.zw + vec2f(2.0 * margin)) - vec2f(margin);
    let local = i.rect.xy + position;
    let px = vec2f(m.x * local.x + m.z * local.y, m.y * local.x + m.w * local.y) + i.extra.xy;
    let n = px / veka_globals.viewport * 2.0 - 1.0;
    var o: VekaBackdropOut;
    o.pos = vec4f(n.x, -n.y, 0.0, 1.0);
    o.position = position;
    o.rect = i.rect;
    o.xform = i.xform;
    o.extra = i.extra;
    o.region = i.region;
    o.settings = i.settings;
    o.pointer = i.pointer;
    o.tint = i.tint;
    return o;
}

var<private> veka_in: VekaBackdropOut;

// Pixels per point.
fn veka_scale() -> f32 {
    let m = veka_in.xform;
    return max(sqrt(abs(m.x * m.w - m.y * m.z)), 1e-4);
}

// ---------------------------------------------------------------- What the app's function may call. Positions and
// lengths are in points, from the top left corner of the view (of the group: of its shapes).

fn view_size() -> vec2f { return veka_in.rect.zw; }

// The side of a pixel of the window.
fn pixel() -> f32 { return 1.0 / veka_scale(); }

// How far `position` is from the edge of the shape: negative inside. In a group, its shapes merge.
fn shape_distance(position: vec2f) -> f32 {
    let first = u32(veka_in.extra.z + 0.5);
    let count = u32(veka_in.extra.w + 0.5);
    return veka_surface_field(veka_in.rect.xy + position, first, count, veka_in.settings.y);
}

// What is drawn behind the view at `position`, blurred: premultiplied, in linear light.
fn behind(position: vec2f, blur: f32) -> vec4f {
    let m = veka_in.xform;
    let p = veka_in.rect.xy + position;
    let px = vec2f(m.x * p.x + m.z * p.y, m.y * p.x + m.w * p.y) + veka_in.extra.xy;
    var level = clamp(log2(max(blur * veka_scale() / VEKA_SIGMA, 1.0)), 0.0, veka_in.settings.x);
    if (reduced()) { level = round(level); }
    return veka_blurred(px, i32(floor(level)), level - floor(level), veka_in.region);
}

// The pointer (xy), and whether it is over the window (z: 1 or 0).
fn pointer() -> vec3f { return veka_in.pointer.xyz; }

// The tint of the view, in linear light, and its share (a).
fn tint() -> vec4f { return veka_in.tint; }

// Reduced quality is asked for: leave out what costs the most.
fn reduced() -> bool { return veka_in.settings.w > 0.5; }
