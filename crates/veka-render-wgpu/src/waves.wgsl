// Abstract Waves (Veka Material System). Port of the Flow 6.0 prototype (`Flow-v6.0.frag`).
//
// Compiled in the same module as `backdrop_effect.wgsl`: it reuses `globals`, the blur pyramid (`level`,
// `blurred`), the shape buffer (`glass_shapes`), `glass_field` and `smooth_min`.
//
// Conventions:
// - The wave field lives in window points (`px / scale`), y down, like the CSS pixels of the prototype: it
//   is continuous across surfaces and identical at every display scale. Every constant of the prototype
//   is kept, in points.
// - The prototype computes in encoded sRGB (an 8-bit canvas without conversion). Veka composes in linear
//   light: the backdrop is encoded to sRGB, the prototype's formulas are applied, the result is decoded.
// - Output is premultiplied alpha; the prototype's `mix(scene, paint, mask)` is the same blend.

struct WavesIn {
    @location(0) rect: vec4f,     // box of all shapes (local frame)
    @location(1) xform: vec4f,    // a, b, c, d (local → pixels)
    @location(2) extra: vec4f,    // tx, ty, first shape, shape count
    @location(3) region: vec4f,   // captured region, pixels
    @location(4) m1: vec4f,       // amplitude, wave size (pt), intensity, opacity
    @location(5) m2: vec4f,       // refraction, dispersion, chroma, magnification
    @location(6) m3: vec4f,       // highlight, fusion (local frame), light, reduced quality
    @location(7) m4: vec4f,       // scale (px per window pt), field time, strain, blur level
    @location(8) ca: vec4f,       // spectrum, encoded sRGB
    @location(9) cb: vec4f,
    @location(10) cc: vec4f,
    @location(11) f1: vec4f,      // pointer (pt), pressure, window width (pt)
    @location(12) f2: vec4f,      // pulse origin (pt), pulse age (s)
};

struct WavesOut {
    @builtin(position) pos: vec4f,
    @location(0) @interpolate(flat) rect: vec4f,
    @location(1) @interpolate(flat) xform: vec4f,
    @location(2) @interpolate(flat) extra: vec4f,
    @location(3) @interpolate(flat) region: vec4f,
    @location(4) @interpolate(flat) m1: vec4f,
    @location(5) @interpolate(flat) m2: vec4f,
    @location(6) @interpolate(flat) m3: vec4f,
    @location(7) @interpolate(flat) m4: vec4f,
    @location(8) @interpolate(flat) ca: vec4f,
    @location(9) @interpolate(flat) cb: vec4f,
    @location(10) @interpolate(flat) cc: vec4f,
    @location(11) @interpolate(flat) f1: vec4f,
    @location(12) @interpolate(flat) f2: vec4f,
};

@vertex
fn waves_vs(@builtin(vertex_index) vi: u32, i: WavesIn) -> WavesOut {
    let a = i.xform.x; let b = i.xform.y; let c = i.xform.z; let d = i.xform.w;
    let px_scale = max(sqrt(abs(a * d - b * c)), 1e-4);
    // Margin: antialiasing (the mask starts 0.65 pt outside the shape).
    let margin = (2.0 + i.m4.x) / px_scale;
    let lo = i.rect.xy - vec2f(margin);
    let size = i.rect.zw + vec2f(2.0 * margin);
    let local = lo + corner(vi) * size;
    let px = vec2f(a * local.x + c * local.y + i.extra.x, b * local.x + d * local.y + i.extra.y);
    let n = px / globals.viewport * 2.0 - 1.0;
    var o: WavesOut;
    o.pos = vec4f(n.x, -n.y, 0.0, 1.0);
    o.rect = i.rect;
    o.xform = i.xform;
    o.extra = i.extra;
    o.region = i.region;
    o.m1 = i.m1;
    o.m2 = i.m2;
    o.m3 = i.m3;
    o.m4 = i.m4;
    o.ca = i.ca;
    o.cb = i.cb;
    o.cc = i.cc;
    o.f1 = i.f1;
    o.f2 = i.f2;
    return o;
}

fn srgb_encode(c: vec3f) -> vec3f {
    let x = max(c, vec3f(0.0));
    return select(1.055 * pow(x, vec3f(1.0 / 2.4)) - 0.055, x * 12.92, x <= vec3f(0.0031308));
}

fn srgb_decode(c: vec3f) -> vec3f {
    let x = max(c, vec3f(0.0));
    return select(pow((x + 0.055) / 1.055, vec3f(2.4)), x / 12.92, x <= vec3f(0.04045));
}

fn sq(x: f32) -> f32 {
    return x * x;
}

// Everything a surface needs to evaluate the prototype's functions at a window point.
struct Surf {
    // Window pixels → local frame.
    inv: mat2x2f,
    t: vec2f,
    // Pixels per window point, and pixels per local unit.
    s: f32,
    ps: f32,
    first: u32,
    count: u32,
    merge: f32,
    // Prototype uniforms and per-surface props.
    amplitude: f32,
    wave: f32,
    intensity: f32,
    clock: f32,
    strain: f32,
    pointer: vec2f,
    pressure: f32,
    pulse_origin: vec2f,
    pulse_age: f32,
};

// Signed distance to the surface's shapes, in points (`field` of the prototype; fusion included).
fn w_field(p: vec2f, u: Surf) -> f32 {
    let local = u.inv * (p * u.s - u.t);
    return glass_field(local, u.first, u.count, u.merge) * u.ps / u.s;
}

// The continuous wave field (`phase`).
fn w_phase(p: vec2f, u: Surf) -> f32 {
    let q = p / u.wave;
    let t = u.clock * 0.115;
    let d = distance(p, u.pulse_origin);
    let pulse = sin(d * 0.18 - u.pulse_age * 16.0) * exp(-sq((d - u.pulse_age * 175.0) / 36.0)) * exp(-u.pulse_age * 1.95);
    let local = exp(-dot(p - u.pointer, p - u.pointer) / 1800.0);
    let bend = 0.28 * sin(q.x * 1.8 + t) + 0.13 * sin(q.x * 3.1 - q.y * 2.15 - t * 0.65);
    return (q.y + bend) * 16.0 + 1.5 * sin(q.x * 1.9 + q.y * 2.6 + t) + pulse * 1.1 - u.pressure * local * 1.5
        + u.strain * 0.24 * sin(q.x * 2.0 + q.y * 2.5);
}

// Fine fibers along the waves (the `sin(p.x*0.055-p.y*0.035)` term, scaled with the wave size).
fn w_fine(p: vec2f, ph: f32, u: Surf) -> f32 {
    let k = 81.0 / u.wave;
    return sin(ph * 3.5 + 0.8 * sin((p.x * 0.055 - p.y * 0.035) * k));
}

// Height of the surface (`relief`).
fn w_relief(p: vec2f, u: Surf) -> f32 {
    let d = max(0.0, -w_field(p, u));
    let edge = 4.8 * (1.0 - exp(-d / 5.8));
    let ph = w_phase(p, u);
    let fold = pow(sin(ph) * 0.5 + 0.5, 2.4);
    let fine = w_fine(p, ph, u);
    return edge + (1.45 * fold + 0.12 * fine) * u.amplitude * u.intensity
        - u.pressure * 1.4 * exp(-dot(p - u.pointer, p - u.pointer) / 1400.0);
}

// The backdrop at window point `q`, encoded sRGB (`sceneAt`), and its alpha.
fn w_scene(q: vec2f, s: f32, lf: f32, region: vec4f) -> vec4f {
    let k = i32(floor(lf));
    let b = blurred(q * s, k, lf - floor(lf), region);
    return vec4f(srgb_encode(b.rgb / max(b.a, 1e-4)), b.a);
}

@fragment
fn waves_fs(i: WavesOut) -> @location(0) vec4f {
    let a = i.xform.x; let b = i.xform.y; let c = i.xform.z; let dd = i.xform.w;
    let det = a * dd - b * c;
    var u: Surf;
    u.inv = mat2x2f(vec2f(dd, -b), vec2f(-c, a)) * (1.0 / select(det, 1e-6, abs(det) < 1e-6));
    u.t = i.extra.xy;
    u.s = max(i.m4.x, 1e-4);
    u.ps = max(sqrt(abs(det)), 1e-4);
    u.first = u32(i.extra.z + 0.5);
    u.count = u32(i.extra.w + 0.5);
    u.merge = i.m3.y;
    u.amplitude = i.m1.x;
    u.wave = max(i.m1.y, 1.0);
    u.intensity = i.m1.z;
    u.clock = i.m4.y;
    u.strain = i.m4.z;
    u.pointer = i.f1.xy;
    u.pressure = i.f1.z;
    u.pulse_origin = i.f2.xy;
    u.pulse_age = i.f2.z;

    let p = i.pos.xy / u.s;
    let d = -w_field(p, u);
    let opacity = i.m1.w;
    let mask = smoothstep(-0.65, 0.8, d) * opacity;
    if (mask <= 0.0) {
        discard;
    }
    let chroma = i.m2.z;
    let lens = i.m2.w;
    let highlight = i.m3.x;
    let light_mode = i.m3.z;
    let low = i.m3.w > 0.5;
    let lf = clamp(i.m4.w, 0.0, 7.0);

    // ---- optics
    let edge = exp(-max(d, 0.0) / 6.0);
    let rim = exp(-sq((d - 1.6) / 1.05));
    let ph = w_phase(p, u);
    let ridge = pow(sin(ph) * 0.5 + 0.5, 5.0) * u.amplitude * u.intensity;
    var fiber = 0.0;
    if (!low) {
        fiber = pow(w_fine(p, ph, u) * 0.5 + 0.5, 13.0) * u.amplitude * u.intensity;
    }
    let g = vec2f(
        w_relief(p + vec2f(0.55, 0.0), u) - w_relief(p - vec2f(0.55, 0.0), u),
        w_relief(p + vec2f(0.0, 0.55), u) - w_relief(p - vec2f(0.0, 0.55), u),
    );
    let n = normalize(vec3f(-g, 1.0));
    let l = normalize(vec3f(-0.48, -0.72, 1.0));
    let spec = pow(max(0.0, dot(n, normalize(l + vec3f(0.0, 0.0, 1.0)))), 29.0);
    let shadow = 1.0 - max(0.0, dot(n, l));
    // Center of the surface, in window points.
    let cl = i.rect.xy + i.rect.zw * 0.5;
    let center = vec2f(a * cl.x + c * cl.y + i.extra.x, b * cl.x + dd * cl.y + i.extra.y) / u.s;
    let shift = g * i.m2.x * u.intensity * (1.0 + lens * 0.32) - (p - center) * lens * 0.24;
    let split = g * i.m2.y * chroma;
    let uu = clamp(p.x / max(i.f1.w, 1.0) + 0.12 * sin(ph * 0.6), 0.0, 1.0);
    let tint = mix(mix(i.ca.rgb, i.cb.rgb, smoothstep(0.0, 0.55, uu)), i.cc.rgb, smoothstep(0.43, 1.0, uu));
    let reflection = w_scene(p - g * 29.0 + vec2f(-18.0, -22.0), u.s, lf, i.region).rgb;

    // ---- transmitted
    let q = p + shift;
    let center_sample = w_scene(q, u.s, lf, i.region);
    var col = center_sample.rgb;
    if (!low) {
        col.r = w_scene(q + split, u.s, lf, i.region).r;
        col.b = w_scene(q - split, u.s, lf, i.region).b;
    }

    // ---- paint
    let neutral = mix(vec3f(0.17, 0.17, 0.20), vec3f(0.91, 0.90, 0.93), light_mode);
    col = mix(col, neutral, 0.10 + 0.08 * edge);
    col = mix(col, tint, chroma * (0.03 + 0.13 * edge + 0.10 * ridge + 0.035 * fiber));
    col *= 1.0 - shadow * 0.13;
    col += mix(vec3f(0.93, 0.92, 0.97), reflection, 0.5) * spec * (0.065 + 0.16 * edge) * highlight;
    col += rim * (vec3f(0.11) + tint * chroma * 0.15) * highlight;
    col += mix(vec3f(0.6), tint, chroma) * fiber * 0.03;
    col = clamp(col, vec3f(0.0), vec3f(1.0));

    // The backdrop may be transparent (a window over Mica or vibrancy): the surface keeps some body.
    let body = mix(center_sample.a, 1.0, 0.25);
    let alpha = mask * body;
    return vec4f(srgb_decode(col) * alpha, alpha);
}
