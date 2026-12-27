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
    @location(12) f2: vec4f,      // pulse origin (pt), pulse age (s), interactive (1) + focus mode (2)
    @location(13) f3: vec4f,      // focus: from, to, since (field time); first tuning record
    @location(14) f4: vec4f,      // previous pulse origin (pt), field time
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
    @location(13) @interpolate(flat) f3: vec4f,
    @location(14) @interpolate(flat) f4: vec4f,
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
    o.f3 = i.f3;
    o.f4 = i.f4;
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

// Everything a surface needs to evaluate the prototype's functions at a window point. Plain private
// values rather than a struct holding a matrix: some shader compilers (HLSL) handle those poorly.
// Window pixels → local frame: two columns, and the translation.
var<private> s_inv0: vec2f;
var<private> s_inv1: vec2f;
var<private> s_t: vec2f;
// Pixels per window point, and pixels per local unit.
var<private> s_scale: f32;
var<private> s_ps: f32;
var<private> s_first: u32;
var<private> s_count: u32;
var<private> s_merge: f32;
// Prototype uniforms and per-surface props.
var<private> s_amplitude: f32;
var<private> s_wave: f32;
var<private> s_intensity: f32;
var<private> s_clock: f32;
var<private> s_strain: f32;
var<private> s_pointer: vec2f;
var<private> s_pressure: f32;
var<private> s_pulse_origin: vec2f;
var<private> s_pulse_age: f32;
// The finer constants (`WavesTuning`): three records of the shapes buffer.
var<private> k_wave: vec4f;     // frequency, bend, fold height, fiber height
var<private> k_relief: vec4f;   // fiber frequency, bezel height, bezel width, pressure
var<private> k_pulse: vec4f;    // pulse strength, speed (pt/s), width (pt), decay (1/s)
var<private> k_light: vec4f;    // reflection, reflection offset, shininess, specular
var<private> k_paint: vec4f;    // rim, shadow, tint, veil
var<private> k_more: vec4f;     // clarity, lens, edge lens: reach (signed, pt), width (pt)
var<private> k_fold: vec4f;     // fold light, edge lens on (1), edge light, legible

// Signed distance to the surface's shapes, in points (`field` of the prototype; fusion included).
fn w_field(p: vec2f) -> f32 {
    let v = p * s_scale - s_t;
    let local = s_inv0 * v.x + s_inv1 * v.y;
    return glass_field(local, s_first, s_count, s_merge) * s_ps / s_scale;
}

// The continuous wave field (`phase`).
fn w_phase(p: vec2f) -> f32 {
    let q = p / s_wave * k_wave.x;
    let t = s_clock * 0.115;
    let d = distance(p, s_pulse_origin);
    let pulse = sin(d * 0.18 - s_pulse_age * 16.0) * exp(-sq((d - s_pulse_age * k_pulse.y) / k_pulse.z))
        * exp(-s_pulse_age * k_pulse.w);
    let local = exp(-dot(p - s_pointer, p - s_pointer) / 1800.0);
    let bend = (0.28 * sin(q.x * 1.8 + t) + 0.13 * sin(q.x * 3.1 - q.y * 2.15 - t * 0.65)) * k_wave.y;
    return (q.y + bend) * 16.0 + 1.5 * sin(q.x * 1.9 + q.y * 2.6 + t) + pulse * 1.1 * k_pulse.x
        - s_pressure * local * 1.5 * k_relief.w
        + s_strain * 0.24 * sin(q.x * 2.0 + q.y * 2.5);
}

// Fine fibers along the waves (the `sin(p.x*0.055-p.y*0.035)` term, scaled with the wave size).
fn w_fine(p: vec2f, ph: f32) -> f32 {
    let k = 81.0 / s_wave * k_wave.x;
    return sin(ph * k_relief.x + 0.8 * sin((p.x * 0.055 - p.y * 0.035) * k));
}

// Height of the rounded edge where the signed distance is `f`.
fn w_bezel(f: f32) -> f32 {
    return k_relief.y * (1.0 - exp(-max(0.0, -f) / k_relief.z));
}

// Height of the surface without its rounded edge (`relief` is the sum of the two).
fn w_waves(p: vec2f) -> f32 {
    let ph = w_phase(p);
    let fold = pow(sin(ph) * 0.5 + 0.5, 2.4);
    let fine = w_fine(p, ph);
    return (k_wave.z * fold + k_wave.w * fine) * s_amplitude * s_intensity
        - s_pressure * 1.4 * k_relief.w * exp(-dot(p - s_pointer, p - s_pointer) / 1400.0);
}

// The farthest, in window points, that a surface's edge reads from where it is, and its two colors apart.
const W_RIM_REACH: f32 = 32.0;
const W_RIM_SPLIT: f32 = 6.0;

// `v`, no longer than `most`.
fn w_within(v: vec2f, most: f32) -> vec2f {
    return v * min(1.0, most / max(length(v), 1e-4));
}

// The backdrop at window point `q`, encoded sRGB (`sceneAt`), and its alpha.
fn w_scene(q: vec2f, s: f32, lf: f32, region: vec4f) -> vec4f {
    let k = i32(floor(lf));
    let b = blurred(q * s, k, lf - floor(lf), region);
    return vec4f(srgb_encode(b.rgb / max(b.a, 1e-4)), b.a);
}

// `v` below `most`: untouched up to `start` of it (0 to 1), then closer and closer to it.
fn w_soft_limit(v: f32, most: f32, start: f32) -> f32 {
    let knee = start * most;
    let rest = most - knee;
    return select(v, most - rest * exp(-(v - knee) / rest), v > knee);
}

// The most light behind light text (dark mode), and the most darkness behind dark text: small text on it keeps a
// contrast of 4.5 at least.
const W_MOST_LIGHT: f32 = 0.15;
const W_MOST_DARK: f32 = 0.72;
// The same behind a faint text, such as the placeholder of a field.
const W_MOST_LIGHT_FAINT: f32 = 0.07;
const W_MOST_DARK_FAINT: f32 = 0.48;

// `col` (encoded sRGB) kept dark enough, or in light mode light enough, for text on it. Its hue stays. `faint`: 1 when
// that text is a faint one.
fn w_legible(col: vec3f, light_mode: f32, faint: f32) -> vec3f {
    let most_light = mix(W_MOST_LIGHT, W_MOST_LIGHT_FAINT, faint);
    let most_dark = mix(W_MOST_DARK, W_MOST_DARK_FAINT, faint);
    let c = srgb_decode(clamp(col, vec3f(0.0), vec3f(1.0)));
    let l = dot(c, vec3f(0.2126, 0.7152, 0.0722));
    // The stricter limit starts late, so that a field on a gray sheet keeps its own tone.
    let start = mix(0.5, 0.95, faint);
    let darker = c * (w_soft_limit(l, most_light, start) / max(l, 1e-4));
    let lighter = 1.0 - (1.0 - c) * (w_soft_limit(1.0 - l, most_dark, start) / max(1.0 - l, 1e-4));
    return srgb_encode(mix(darker, lighter, light_mode));
}

@fragment
fn waves_fs(i: WavesOut) -> @location(0) vec4f {
    let a = i.xform.x; let b = i.xform.y; let c = i.xform.z; let dd = i.xform.w;
    let det = a * dd - b * c;
    let inv_det = 1.0 / select(det, 1e-6, abs(det) < 1e-6);
    s_inv0 = vec2f(dd, -b) * inv_det;
    s_inv1 = vec2f(-c, a) * inv_det;
    s_t = i.extra.xy;
    s_scale = max(i.m4.x, 1e-4);
    s_ps = max(sqrt(abs(det)), 1e-4);
    s_first = u32(i.extra.z + 0.5);
    s_count = u32(i.extra.w + 0.5);
    s_merge = i.m3.y;
    s_amplitude = i.m1.x;
    s_wave = max(i.m1.y, 1.0);
    s_intensity = i.m1.z;
    s_clock = i.m4.y;
    // Strain of a surface being resized, relaxing since it was measured.
    s_strain = i.m4.z * exp(-8.0 * max(i.f4.z - i.f4.w, 0.0));
    s_pointer = i.f1.xy;
    s_pressure = i.f1.z;
    s_pulse_origin = i.f2.xy;
    s_pulse_age = i.f2.z;
    let tk = u32(i.f3.w + 0.5);
    k_wave = glass_shapes[tk].rect;
    k_relief = glass_shapes[tk].radii;
    k_pulse = glass_shapes[tk].kind;
    k_light = glass_shapes[tk + 1u].rect;
    k_paint = glass_shapes[tk + 1u].radii;
    k_more = glass_shapes[tk + 1u].kind;
    k_fold = glass_shapes[tk + 2u].rect;
    let flags = u32(i.f2.w + 0.5);
    let interactive = (flags & 1u) != 0u;
    let focus_mode = (flags & 2u) != 0u;
    if (!interactive) {
        // Not interactive: no dent, no pulse.
        s_pressure = 0.0;
        s_pulse_age = 10.0;
    }

    let p = i.pos.xy / s_scale;
    let d = -w_field(p);
    let opacity = i.m1.w;
    let mask = smoothstep(-0.65, 0.8, d) * opacity;
    if (mask <= 0.0) {
        discard;
    }
    var chroma = i.m2.z;
    if (focus_mode) {
        // Chromatic focus: keyboard focus, or (interactive) the last press landed inside this surface. Both ease in and
        // out with the prototype's constant.
        let time = i.f4.z;
        let kf = mix(i.f3.x, i.f3.y, 1.0 - exp(-8.0 * max(time - i.f3.z, 0.0)));
        var kp = 0.0;
        if (interactive) {
            let was = select(0.0, 1.0, w_field(i.f4.xy) < 0.0);
            let now = select(0.0, 1.0, w_field(i.f2.xy) < 0.0);
            kp = mix(was, now, 1.0 - exp(-8.0 * max(i.f2.z, 0.0)));
        }
        chroma = max(chroma, max(kf, kp));
    }
    let lens = i.m2.w * k_more.y;
    let highlight = i.m3.x;
    let light_mode = i.m3.z;
    let low = i.m3.w > 0.5;
    let lf = clamp(i.m4.w, 0.0, 7.0);

    // ---- optics
    let edge = exp(-max(d, 0.0) / 6.0);
    let rim = exp(-sq((d - 1.6) / 1.05));
    let ph = w_phase(p);
    let ridge = pow(sin(ph) * 0.5 + 0.5, 5.0) * s_amplitude * s_intensity;
    var fiber = 0.0;
    if (!low) {
        fiber = pow(w_fine(p, ph) * 0.5 + 0.5, 13.0) * s_amplitude * s_intensity;
    }
    let dx = vec2f(0.55, 0.0);
    let dy = vec2f(0.0, 0.55);
    let around = vec4f(w_field(p + dx), w_field(p - dx), w_field(p + dy), w_field(p - dy));
    let g_waves = vec2f(w_waves(p + dx) - w_waves(p - dx), w_waves(p + dy) - w_waves(p - dy));
    let g = g_waves + vec2f(w_bezel(around.x) - w_bezel(around.y), w_bezel(around.z) - w_bezel(around.w));
    let n = normalize(vec3f(-g, 1.0));
    let l = normalize(vec3f(-0.48, -0.72, 1.0));
    let spec = pow(max(0.0, dot(n, normalize(l + vec3f(0.0, 0.0, 1.0)))), k_light.z);
    let shadow = 1.0 - max(0.0, dot(n, l));
    // Center of the surface, in window points.
    let cl = i.rect.xy + i.rect.zw * 0.5;
    let center = vec2f(a * cl.x + c * cl.y + i.extra.x, b * cl.x + dd * cl.y + i.extra.y) / s_scale;
    // The steep bezel bends light very far at the very edge (a hundred points and more), and what it reads
    // from far around (the text of another row) shows as fragments along the rim. A bend past
    // `W_RIM_REACH` shows what is right outside that edge instead.
    // With an edge lens, the bezel only catches the light: the lens bends instead, the same on every surface,
    // and the waves give way to it. The crests of the folds carry it farther, so the edge undulates too.
    let lens_on = k_fold.y > 0.5;
    let crest = pow(sin(ph) * 0.5 + 0.5, 3.0);
    let near = clamp(1.0 - max(d, 0.0) / max(k_more.w, 1e-3), 0.0, 1.0);
    let across = vec2f(around.x - around.y, around.z - around.w);
    let outward = across / max(length(across), 1e-3);
    let edge_shift = select(vec2f(0.0), outward * k_more.z * (0.45 + 1.1 * crest) * near * near, lens_on);
    let g_bend = select(g, g_waves * (1.0 - near), lens_on);
    let bend = g_bend * i.m2.x * s_intensity * (1.0 + lens * 0.32);
    let shift = w_within(bend, W_RIM_REACH) + edge_shift - (p - center) * lens * 0.24;
    let leaves = smoothstep(W_RIM_REACH, 2.0 * W_RIM_REACH, length(bend));
    let split = w_within(g_bend * i.m2.y * chroma, W_RIM_SPLIT) + edge_shift * 0.1;
    let uu = clamp(p.x / max(i.f1.w, 1.0) + 0.12 * sin(ph * 0.6), 0.0, 1.0);
    let tint = mix(mix(i.ca.rgb, i.cb.rgb, smoothstep(0.0, 0.55, uu)), i.cc.rgb, smoothstep(0.43, 1.0, uu));
    let reflection = w_scene(p - w_within(g * k_light.y, W_RIM_REACH) + vec2f(-18.0, -22.0), s_scale, lf, i.region).rgb;

    // ---- transmitted
    let q = p + shift;
    var center_sample = w_scene(q, s_scale, lf, i.region);
    var col = center_sample.rgb;
    if (!low) {
        col.r = w_scene(q + split, s_scale, lf, i.region).r;
        col.b = w_scene(q - split, s_scale, lf, i.region).b;
    }
    if (leaves > 0.0) {
        let beside = w_scene(p - normalize(bend) * (max(d, 0.0) + 2.0), s_scale, lf, i.region);
        col = mix(col, beside.rgb, leaves);
        center_sample = mix(center_sample, beside, leaves);
    }

    // ---- paint
    let neutral = mix(vec3f(0.17, 0.17, 0.20), vec3f(0.91, 0.90, 0.93), light_mode);
    let seen = col;
    col = mix(col, neutral, clamp(k_paint.w + 0.08 * edge, 0.0, 1.0));
    col = mix(col, tint, clamp(chroma * k_paint.z * (0.03 + 0.13 * edge + 0.10 * ridge + 0.035 * fiber), 0.0, 1.0));
    if (k_fold.x > 0.0) {
        // The folds are seen by themselves: lit crests, deeper troughs, and a rim, in the color of the
        // spectrum or in a neutral light. A flat surface has none.
        let force = k_fold.x * clamp(s_amplitude * s_intensity / 0.9, 0.0, 1.0) * mix(0.6, 1.0, chroma);
        let lit = mix(mix(vec3f(0.80, 0.82, 0.90), vec3f(1.0), light_mode), tint, chroma);
        let deep = mix(mix(vec3f(0.05, 0.05, 0.09), vec3f(0.55, 0.57, 0.66), light_mode), tint * 0.55, chroma);
        col = mix(col, deep, clamp(0.20 * sq(0.5 - 0.5 * sin(ph)) * force, 0.0, 1.0));
        col = mix(col, lit, clamp(0.34 * crest * force, 0.0, 1.0));
        col = mix(col, lit, clamp(0.45 * rim * (1.0 - 0.75 * min(k_fold.z, 1.0)) * force * min(highlight, 1.0), 0.0, 1.0));
    }
    col *= 1.0 - shadow * k_paint.y;
    col += mix(vec3f(0.93, 0.92, 0.97), reflection, clamp(0.5 * k_light.x, 0.0, 1.0)) * spec
        * (0.065 + 0.16 * edge) * highlight * k_light.w;
    col += rim * k_paint.x * (vec3f(0.11) + tint * chroma * 0.15) * highlight;
    col += mix(vec3f(0.6), tint, chroma) * fiber * 0.03;
    if (k_fold.w > 0.0) {
        col = mix(col, w_legible(col, light_mode, clamp(k_fold.w - 1.0, 0.0, 1.0)), min(k_fold.w, 1.0));
    }
    if (k_fold.z > 0.0) {
        // The light on the edge: one even line, brighter at the top and never broken along the sides. A darker
        // hairline outside it draws the edge on white, where a light alone does not show.
        let amount = k_fold.z;
        let top = 0.5 - 0.5 * outward.y;
        let high = clamp(0.5 - (p.y - center.y) / max(i.rect.w, 1.0), 0.0, 1.0);
        let dark_line = exp(-sq((d - 0.9) / 0.7)) * mix(0.10, 0.24, top) * mix(0.75, 1.0, high);
        let light_line = exp(-sq((d - 1.9) / 0.8)) * 0.8 * top;
        let hair = exp(-sq((d - 0.2) / 0.6)) * mix(0.40, 0.28, top);
        col *= 1.0 - clamp(light_mode * hair * amount, 0.0, 1.0);
        col = mix(col, vec3f(1.0), clamp(mix(dark_line, light_line, light_mode) * amount, 0.0, 1.0));
    }
    // Clarity: toward what is seen through, refracted, without veil, tint or light.
    col = mix(col, seen, k_more.x);
    col = clamp(col, vec3f(0.0), vec3f(1.0));

    // The backdrop may be transparent (a window over Mica or vibrancy): the surface keeps some body.
    let body = mix(center_sample.a, 1.0, 0.25);
    let alpha = mask * body;
    return vec4f(srgb_decode(col) * alpha, alpha) * clip_coverage(i.pos.xy);
}
