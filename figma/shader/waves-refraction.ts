// Veka Abstract Waves, refraction (Figma effect shader). Port of crates/veka-render-wgpu/src/waves.wgsl
// with its default constants. To add it to a Figma file, give this code to Figma's agent and keep the name
// "Waves refraction": the Veka plugin looks for it. It draws the whole surface when its two corner
// handles are at the corners of the layer, and bends what is behind when the layer also has the glass effect.
// After porting a change of waves.wgsl, set the line below to the "shader" value of figma/kit.json.
// ported-from: 6dda2ca4f3b52a29
import { defineProperties } from "figma:shaders"

export default function Effect() {}

export function setup(device: any, frame: any) {
  frame.state.module = device.createShaderModule({ code: `diagnostic(off,derivative_uniformity);

struct U {
  size: vec4f,   // layer texture width and height (px), pixels per point, field clock (s)
  rect: vec4f,   // surface: x, y, width, height (points)
  shape: vec4f,  // corner radius, opacity, light (0 dark, 1 light), intensity
  wave: vec4f,   // amplitude, wave size, refraction, dispersion
  look: vec4f,   // chroma, highlight, magnification, pressure
  ca: vec4f,
  cb: vec4f,
  cc: vec4f,
  place: vec4f,  // press point (points), field offset (points)
  extra: vec4f,  // spectrum width (points)
};

@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var input_tex: texture_2d<f32>;

// Veka's default 'WavesTuning'.
const FREQUENCY = 0.953;
const BEND = 1.08;
const FOLD_HEIGHT = 2.423;
const FIBER_HEIGHT = 0.173;
const FIBER_FREQUENCY = 2.335;
const BEZEL_HEIGHT = 16.0;
const BEZEL_WIDTH = 0.5;
const PRESSURE_DEPTH = 0.714;
const REFLECTION = 2.0;
const REFLECTION_OFFSET = 17.802;
const SHININESS = 58.865;
const SPECULAR = 0.387;
const RIM = 0.799;
const SHADOW = 0.0;
const TINT = 1.442;
const VEIL = 0.094;
const LENS = 4.0;
const EDGE_REFRACTION = 9.0;
const EDGE_WIDTH = 11.0;
const FOLD_LIGHT = 1.0;
const EDGE_LIGHT = 1.0;

// The farthest, in points, that a surface's edge reads from where it is, and its two colors apart.
const W_RIM_REACH = 32.0;
const W_RIM_SPLIT = 6.0;

@vertex
fn vs_main(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4f {
  let uv = vec2f(f32((vi << 1u) & 2u), f32(vi & 2u));
  return vec4f(uv * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0), 0.0, 1.0);
}

fn srgb_encode(c: vec3f) -> vec3f {
  let x = max(c, vec3f(0.0));
  return select(1.055 * pow(x, vec3f(1.0 / 2.4)) - 0.055, x * 12.92, x <= vec3f(0.0031308));
}

fn srgb_decode(c: vec3f) -> vec3f {
  let x = max(c, vec3f(0.0));
  return select(pow((x + 0.055) / 1.055, vec3f(2.4)), x / 12.92, x <= vec3f(0.04045));
}

fn sq(x: f32) -> f32 { return x * x; }

// 'v', no longer than 'most'.
fn w_within(v: vec2f, most: f32) -> vec2f {
  return v * min(1.0, most / max(length(v), 1e-4));
}

// Signed distance to the surface, in points.
fn field(p: vec2f) -> f32 {
  let half = u.rect.zw * 0.5;
  let r = min(u.shape.x, min(half.x, half.y));
  let q = abs(p - u.rect.xy - half) - half + vec2f(r);
  return length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

// The continuous wave field. 'p' is in layer points; the field itself may be offset.
fn phase(p: vec2f) -> f32 {
  let w = p + u.place.zw;
  let q = w / max(u.wave.y, 1.0) * FREQUENCY;
  let t = u.size.w * 0.115;
  let near = exp(-dot(p - u.place.xy, p - u.place.xy) / 1800.0);
  let bend = (0.28 * sin(q.x * 1.8 + t) + 0.13 * sin(q.x * 3.1 - q.y * 2.15 - t * 0.65)) * BEND;
  return (q.y + bend) * 16.0 + 1.5 * sin(q.x * 1.9 + q.y * 2.6 + t) - u.look.w * near * 1.5 * PRESSURE_DEPTH;
}

fn fine(p: vec2f, ph: f32) -> f32 {
  let w = p + u.place.zw;
  let k = 81.0 / max(u.wave.y, 1.0) * FREQUENCY;
  return sin(ph * FIBER_FREQUENCY + 0.8 * sin((w.x * 0.055 - w.y * 0.035) * k));
}

// Height of the rounded edge where the signed distance is 'f'.
fn bezel(f: f32) -> f32 {
  return BEZEL_HEIGHT * (1.0 - exp(-max(0.0, -f) / BEZEL_WIDTH));
}

// Height of the surface without its rounded edge.
fn waves(p: vec2f) -> f32 {
  let ph = phase(p);
  let fold = pow(sin(ph) * 0.5 + 0.5, 2.4);
  return (FOLD_HEIGHT * fold + FIBER_HEIGHT * fine(p, ph)) * u.wave.x * u.shape.w
    - u.look.w * 1.4 * PRESSURE_DEPTH * exp(-dot(p - u.place.xy, p - u.place.xy) / 1400.0);
}

// One texel of the layer, linear and premultiplied.
fn texel(c: vec2i) -> vec4f {
  let v = textureLoad(input_tex, clamp(c, vec2i(0), vec2i(u.size.xy) - vec2i(1)), 0);
  return vec4f(srgb_decode(v.rgb / max(v.a, 1e-4)) * v.a, v.a);
}

// What the layer holds at point 'q', filtered in linear light as Veka does, returned encoded sRGB.
fn scene(q: vec2f) -> vec4f {
  // Veka only captures what the surface can reach around itself: same limit, so the outermost pixels match.
  let lens = u.look.z * LENS;
  let reach = (abs(u.wave.z) * 1.6 * (1.0 + 0.32 * lens) + REFLECTION_OFFSET * 1.5) * (BEZEL_HEIGHT / 4.8)
    + 28.5 + 0.12 * max(u.rect.z, u.rect.w) * lens + EDGE_REFRACTION * 1.6;
  let lo = max(floor((u.rect.xy - vec2f(reach)) * u.size.z), vec2f(0.0)) + vec2f(0.5);
  let hi = min(ceil((u.rect.xy + u.rect.zw + vec2f(reach)) * u.size.z), u.size.xy) - vec2f(0.5);
  let px = clamp(q * u.size.z, lo, max(lo, hi)) - vec2f(0.5);
  let i = vec2i(floor(px));
  let f = fract(px);
  let top = mix(texel(i), texel(i + vec2i(1, 0)), f.x);
  let bottom = mix(texel(i + vec2i(0, 1)), texel(i + vec2i(1, 1)), f.x);
  let c = mix(top, bottom, f.y);
  return vec4f(srgb_encode(c.rgb / max(c.a, 1e-4)), c.a);
}

@fragment
fn fs_main(@builtin(position) pos: vec4f) -> @location(0) vec4f {
  let p = pos.xy / u.size.z;
  let below = textureLoad(input_tex, vec2i(pos.xy), 0);
  let d = -field(p);
  let mask = smoothstep(-0.65, 0.8, d) * u.shape.y;
  if (mask <= 0.0) { return below; }

  let chroma = u.look.x;
  let lens = u.look.z * LENS;
  let highlight = u.look.y;

  let edge = exp(-max(d, 0.0) / 6.0);
  let rim = exp(-sq((d - 1.6) / 1.05));
  let ph = phase(p);
  let ridge = pow(sin(ph) * 0.5 + 0.5, 5.0) * u.wave.x * u.shape.w;
  let fiber = pow(fine(p, ph) * 0.5 + 0.5, 13.0) * u.wave.x * u.shape.w;
  let dx = vec2f(0.55, 0.0);
  let dy = vec2f(0.0, 0.55);
  let around = vec4f(field(p + dx), field(p - dx), field(p + dy), field(p - dy));
  let g_waves = vec2f(waves(p + dx) - waves(p - dx), waves(p + dy) - waves(p - dy));
  let g = g_waves + vec2f(bezel(around.x) - bezel(around.y), bezel(around.z) - bezel(around.w));
  let n = normalize(vec3f(-g, 1.0));
  let l = normalize(vec3f(-0.48, -0.72, 1.0));
  let spec = pow(max(0.0, dot(n, normalize(l + vec3f(0.0, 0.0, 1.0)))), SHININESS);
  let shadow = 1.0 - max(0.0, dot(n, l));
  let center = u.rect.xy + u.rect.zw * 0.5;
  // The steep bezel bends light very far at the very edge; a bend past W_RIM_REACH shows what is right
  // outside that edge instead.
  // The edge lens, the same on every surface: a large one brings in what is outside, a small one bends its
  // inside. The waves give way to it, and the crests of the folds carry it farther.
  let half = 0.5 * min(u.rect.z, u.rect.w);
  let lens_width = min(EDGE_WIDTH, max(0.6 * half, 0.1));
  let turn = 2.0 * smoothstep(22.0, 32.0, half) - 1.0;
  let crest = pow(sin(ph) * 0.5 + 0.5, 3.0);
  let near = clamp(1.0 - max(d, 0.0) / lens_width, 0.0, 1.0);
  let across = vec2f(around.x - around.y, around.z - around.w);
  let edge_shift = across / max(length(across), 1e-3) * EDGE_REFRACTION * turn * lens_width / EDGE_WIDTH
    * (0.45 + 1.1 * crest) * near * near;
  let g_bend = g_waves * (1.0 - near);
  let bend = g_bend * u.wave.z * u.shape.w * (1.0 + lens * 0.32);
  let shift = w_within(bend, W_RIM_REACH) + edge_shift - (p - center) * lens * 0.24;
  let leaves = smoothstep(W_RIM_REACH, 2.0 * W_RIM_REACH, length(bend));
  let split = w_within(g_bend * u.wave.w * chroma, W_RIM_SPLIT) + edge_shift * 0.1;
  let width = select(u.rect.z, u.extra.x, u.extra.x > 0.0);
  let uu = clamp((p.x + u.place.z) / max(width, 1.0) + 0.12 * sin(ph * 0.6), 0.0, 1.0);
  let tint = mix(mix(u.ca.rgb, u.cb.rgb, smoothstep(0.0, 0.55, uu)), u.cc.rgb, smoothstep(0.43, 1.0, uu));
  let reflection = scene(p - w_within(g * REFLECTION_OFFSET, W_RIM_REACH) + vec2f(-18.0, -22.0)).rgb;

  let q = p + shift;
  var through = scene(q);
  var col = through.rgb;
  col.r = scene(q + split).r;
  col.b = scene(q - split).b;
  if (leaves > 0.0) {
    let beside = scene(p - normalize(bend) * (max(d, 0.0) + 2.0));
    col = mix(col, beside.rgb, leaves);
    through = mix(through, beside, leaves);
  }

  let neutral = mix(vec3f(0.17, 0.17, 0.20), vec3f(0.91, 0.90, 0.93), u.shape.z);
  col = mix(col, neutral, clamp(VEIL + 0.08 * edge, 0.0, 1.0));
  col = mix(col, tint, clamp(chroma * TINT * (0.03 + 0.13 * edge + 0.10 * ridge + 0.035 * fiber), 0.0, 1.0));
  // The folds are seen by themselves: lit crests, deeper troughs, and a rim.
  let force = FOLD_LIGHT * clamp(u.wave.x * u.shape.w / 0.9, 0.0, 1.0) * mix(0.6, 1.0, chroma);
  let lit = mix(mix(vec3f(0.80, 0.82, 0.90), vec3f(1.0), u.shape.z), tint, chroma);
  let deep = mix(mix(vec3f(0.05, 0.05, 0.09), vec3f(0.55, 0.57, 0.66), u.shape.z), tint * 0.55, chroma);
  col = mix(col, deep, clamp(0.20 * sq(0.5 - 0.5 * sin(ph)) * force, 0.0, 1.0));
  col = mix(col, lit, clamp(0.34 * crest * force, 0.0, 1.0));
  col = mix(col, lit, clamp(0.45 * rim * (1.0 - 0.75 * min(EDGE_LIGHT, 1.0)) * force * min(highlight, 1.0), 0.0, 1.0));
  col *= 1.0 - shadow * SHADOW;
  col += mix(vec3f(0.93, 0.92, 0.97), reflection, clamp(0.5 * REFLECTION, 0.0, 1.0)) * spec
    * (0.065 + 0.16 * edge) * highlight * SPECULAR;
  col += rim * RIM * (vec3f(0.11) + tint * chroma * 0.15) * highlight;
  col += mix(vec3f(0.6), tint, chroma) * fiber * 0.03;
  // The light on the edge: a thin line, brighter toward the light and where the crests of the waves reach it.
  let facing = dot(across / max(length(across), 1e-3), vec2f(-0.507, -0.862));
  let toward = 0.18 + 0.82 * pow(max(facing, 0.0), 1.5) + 0.5 * sq(max(-facing, 0.0));
  let wave = smoothstep(0.35, 1.0, 0.5 + 0.5 * sin(ph));
  let line = exp(-sq((d - 1.0) / 0.7));
  let glow = exp(-max(d, 0.0) / 6.0) * wave;
  let amount = min(EDGE_LIGHT, 1.0);
  col *= 1.0 - 0.15 * u.shape.z * amount * exp(-sq((d - 0.1) / 0.5));
  col *= 1.0 - mix(0.12, 0.06, u.shape.z) * amount * exp(-sq((d - 2.8) / 1.4));
  let light = (0.34 * line * (toward + wave) + 0.10 * glow) * EDGE_LIGHT * mix(1.0, 1.7, u.shape.z);
  col = mix(col, vec3f(1.0), clamp(light, 0.0, 1.0));
  col = clamp(col, vec3f(0.0), vec3f(1.0));

  // Composed over the layer in linear light, as Veka composes over its window.
  let alpha = mask * mix(through.a, 1.0, 0.25);
  let under = srgb_decode(below.rgb / max(below.a, 1e-4)) * below.a;
  let out_a = alpha + below.a * (1.0 - alpha);
  let out_c = srgb_decode(col) * alpha + under * (1.0 - alpha);
  return vec4f(srgb_encode(out_c / max(out_a, 1e-4)) * out_a, out_a);
}
` })
  frame.state.uniforms = device.createBuffer({ size: 160, usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST })
}

export function render(device: any, frame: any) {
  if (!frame.input || !frame.output) return
  if (frame.state.format !== frame.output.format) {
    frame.state.pipeline = device.createRenderPipeline({
      layout: "auto",
      vertex: { module: frame.state.module, entryPoint: "vs_main" },
      fragment: { module: frame.state.module, entryPoint: "fs_main", targets: [{ format: frame.output.format }] },
      primitive: { topology: "triangle-list" },
    })
    frame.state.format = frame.output.format
  }
  const v = frame.params
  const scale = frame.renderScale || 1
  const w = frame.output.width
  const h = frame.output.height
  // The two handles are percentages of the layer.
  const x = (Math.min(v.cornerA.x, v.cornerB.x) / 100) * (w / scale)
  const y = (Math.min(v.cornerA.y, v.cornerB.y) / 100) * (h / scale)
  const width = (Math.abs(v.cornerB.x - v.cornerA.x) / 100) * (w / scale)
  const height = (Math.abs(v.cornerB.y - v.cornerA.y) / 100) * (h / scale)
  device.queue.writeBuffer(frame.state.uniforms, 0, new Float32Array([
    w, h, scale, v.phase * 1.571,
    x, y, width, height,
    v.cornerRadius, 1, v.appearance, v.intensity,
    v.amplitude, v.waveSize, v.refraction, v.dispersion,
    v.chroma, v.highlight, 0, v.pressure,
    v.colorA.r, v.colorA.g, v.colorA.b, 1,
    v.colorB.r, v.colorB.g, v.colorB.b, 1,
    v.colorC.r, v.colorC.g, v.colorC.b, 1,
    x + width / 2, y + height / 2, 0, 0,
    w / scale, 0, 0, 0,
  ]))
  const bind = device.createBindGroup({
    layout: frame.state.pipeline.getBindGroupLayout(0),
    entries: [
      { binding: 0, resource: { buffer: frame.state.uniforms } },
      { binding: 1, resource: frame.input.createView() },
    ],
  })
  const encoder = device.createCommandEncoder()
  const pass = encoder.beginRenderPass({
    colorAttachments: [{ view: frame.output.createView(), loadOp: "clear", storeOp: "store" }],
  })
  pass.setPipeline(frame.state.pipeline)
  pass.setBindGroup(0, bind)
  pass.draw(3)
  pass.end()
  device.queue.submit([encoder.finish()])
}

defineProperties(Effect, {
  cornerA: { type: "point", defaultValue: { x: 20, y: 25 }, mode: "canvas_and_ui", unit: "%", name: "Surface corner" },
  cornerB: { type: "point", defaultValue: { x: 80, y: 75 }, mode: "canvas_and_ui", unit: "%", name: "Opposite corner" },
  refraction: { type: "number", defaultValue: 26.7, min: 0, max: 60, step: 0.1, control: "slider", name: "Refraction" },
  dispersion: { type: "number", defaultValue: 8, min: 0, max: 16, step: 0.1, control: "slider", name: "Dispersion" },
  cornerRadius: { type: "number", defaultValue: 32, min: 0, max: 200, step: 1, control: "slider", name: "Corner radius" },
  appearance: { type: "number", defaultValue: 0, control: "select", options: [{ label: "Dark", value: 0 }, { label: "Light", value: 1 }], name: "Appearance" },
  amplitude: { type: "number", defaultValue: 2, min: 0, max: 4, step: 0.05, control: "slider", name: "Amplitude" },
  waveSize: { type: "number", defaultValue: 81, min: 20, max: 240, step: 1, control: "slider", name: "Wave size" },
  intensity: { type: "number", defaultValue: 1, min: 0, max: 2, step: 0.05, control: "slider", name: "Intensity" },
  chroma: { type: "number", defaultValue: 1, min: 0, max: 1, step: 0.05, control: "slider", name: "Color" },
  highlight: { type: "number", defaultValue: 1, min: 0, max: 1, step: 0.05, control: "slider", name: "Highlights" },
  phase: { type: "number", defaultValue: 2, min: 0, max: 60, step: 0.1, control: "slider", name: "Phase" },
  pressure: { type: "number", defaultValue: 0, min: 0, max: 1, step: 0.05, control: "slider", name: "Pressed" },
  colorA: { type: "color", defaultValue: { r: 0.0392, g: 0.4706, b: 1, a: 1 }, name: "Color A" },
  colorB: { type: "color", defaultValue: { r: 0.0706, g: 0.7059, b: 1, a: 1 }, name: "Color B" },
  colorC: { type: "color", defaultValue: { r: 0, g: 0.9412, b: 0.8157, a: 1 }, name: "Color C" },
})
