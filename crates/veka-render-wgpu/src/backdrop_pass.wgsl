// Reading of the backdrop (step 6): the blur pyramid.
//
// The pyramid covers the whole window; only the captured area is computed (scissor). Level k has the size
// ceil(size / 2^k), and its texel j matches the pixels [j·2^k, (j+1)·2^k) of the window. Level 0: sharp copy.
// Levels 1…: reduction (2×2 average) from the previous level, then separable gaussian blur (σ ≈ 1.5 texel, so
// ≈ 1.6 · 2^k pixels in all).

// ---------------------------------------------------------------- Passes of the pyramid

struct Pass {
    // Size of the texture read, in texels.
    src_size: vec2f,
    // Direction of the gaussian blur (1, 0) or (0, 1); (0, 0) for a reduction.
    dir: vec2f,
    // Readable area in the texture read, in texels: min.xy, max.xy.
    bounds: vec4f,
};

@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(1) var src_sampler: sampler;
@group(1) @binding(0) var<uniform> pass_u: Pass;

@vertex
fn full_vs(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4f {
    let uv = vec2f(f32((vi << 1u) & 2u), f32(vi & 2u));
    return vec4f(uv * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0), 0.0, 1.0);
}

// Reads `src` at the point `t` (in texels), without leaving the captured area.
fn tap(t: vec2f) -> vec4f {
    let c = clamp(t, pass_u.bounds.xy + vec2f(0.5), pass_u.bounds.zw - vec2f(0.5));
    return textureSampleLevel(src, src_sampler, c / pass_u.src_size, 0.0);
}

// Reduction: the output texel covers 2×2 texels of the input (read with a single bilinear tap at the common
// corner, plus the four centers to soften: Kawase kernel).
@fragment
fn down_fs(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let c = pos.xy * 2.0;
    var sum = tap(c) * 4.0;
    sum += tap(c + vec2f(-0.5, -0.5));
    sum += tap(c + vec2f(0.5, -0.5));
    sum += tap(c + vec2f(-0.5, 0.5));
    sum += tap(c + vec2f(0.5, 0.5));
    return sum / 8.0;
}

// Gaussian blur of a level (σ ≈ 1.5 texel), over 9 taps.
@fragment
fn gauss_fs(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let w = array<f32, 5>(0.2270, 0.1945, 0.1216, 0.0540, 0.0162);
    var sum = tap(pos.xy) * w[0];
    for (var i = 1; i < 5; i++) {
        let o = pass_u.dir * f32(i);
        sum += (tap(pos.xy + o) + tap(pos.xy - o)) * w[i];
    }
    return sum / (w[0] + 2.0 * (w[1] + w[2] + w[3] + w[4]));
}

