// A frame of a video, seen flat or from inside (VR). The values stay as they are encoded in the frame.

struct Show {
    // Where the picture is in the frame: origin and size, from 0 to 1.
    eye: vec4f,
    // Flat: the size of the view over that of the picture, and the middle of the view in the picture.
    // VR: half the width and half the height of the view, one unit away.
    window: vec4f,
    // The cosine and the sine of the yaw, then of the pitch.
    turn: vec4f,
    // The size of the frame in texels, that of the view in pixels.
    sizes: vec4f,
    // 0: flat, 1: half a sphere, 2: a sphere, 3: fisheye. Then half the angle of the lens, in radians, and how
    // many quarters of a turn to the right the frame needs to stand upright.
    kind: vec4f,
}

@group(0) @binding(0) var<uniform> show: Show;
@group(0) @binding(1) var frame: texture_2d<f32>;
@group(0) @binding(2) var smooth_sampler: sampler;

const PI = 3.14159265358979;

@vertex
fn vertex(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4f(p * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0), 0.0, 1.0);
}

// Where the picture is read for a point of the view (both from 0 to 1, the origin at the top left).
fn place(at: vec2f) -> vec2f {
    let kind = i32(show.kind.x);
    if kind == 0 {
        return (at - 0.5) * show.window.xy + show.window.zw;
    }
    let p = (at - 0.5) * 2.0 * show.window.xy;
    // To the right, up, ahead.
    let d = normalize(vec3f(p.x, -p.y, 1.0));
    let y = d.y * show.turn.z + d.z * show.turn.w;
    let ahead = d.z * show.turn.z - d.y * show.turn.w;
    let x = d.x * show.turn.x + ahead * show.turn.y;
    let z = ahead * show.turn.x - d.x * show.turn.y;
    if kind == 3 {
        let side = length(vec2f(x, y));
        // The distance to the middle follows the angle.
        let r = atan2(side, z) / show.kind.y * 0.5 / max(side, 1e-6);
        return vec2f(0.5 + x * r, 0.5 - y * r);
    }
    let around = select(PI, 2.0 * PI, kind == 2);
    return vec2f(0.5 + atan2(x, z) / around, 0.5 - asin(clamp(y, -1.0, 1.0)) / PI);
}

// The place in the frame as it is stored, for a place in the upright picture.
fn stored(p: vec2f) -> vec2f {
    switch i32(show.kind.z) {
        case 1: { return vec2f(p.y, 1.0 - p.x); }
        case 2: { return 1.0 - p; }
        case 3: { return vec2f(1.0 - p.y, p.x); }
        default: { return p; }
    }
}

fn step_from(a: vec2f, b: vec2f) -> vec2f {
    var d = b - a;
    // The back of the sphere, where the two sides of the picture meet.
    if show.kind.x == 2.0 {
        d.x -= round(d.x);
    }
    return d;
}

// How much of the pixel is inside the picture.
fn inside(p: vec2f, pixel: vec2f) -> f32 {
    let kind = i32(show.kind.x);
    if kind == 2 {
        return 1.0;
    }
    if kind == 3 {
        let size = max(max(pixel.x, pixel.y), 1e-6);
        return clamp(0.5 + (0.5 - distance(p, vec2f(0.5))) / size, 0.0, 1.0);
    }
    let edge = clamp(0.5 + min(p, 1.0 - p) / max(pixel, vec2f(1e-6)), vec2f(0.0), vec2f(1.0));
    return select(edge.x * edge.y, edge.x, kind == 1);
}

@fragment
fn fragment(@builtin(position) position: vec4f) -> @location(0) vec4f {
    let view = show.sizes.zw;
    let at = position.xy / view;
    let p = place(at);
    let dx = step_from(p, place(at + vec2f(1.0 / view.x, 0.0)));
    let dy = step_from(p, place(at + vec2f(0.0, 1.0 / view.y)));
    let covered = inside(p, abs(dx) + abs(dy));
    if covered <= 0.0 {
        return vec4f(0.0, 0.0, 0.0, 1.0);
    }
    // A frame larger than the view is read at several points for each pixel: it does not shimmer.
    let upright = select(show.sizes.xy, show.sizes.yx, i32(show.kind.z) % 2 == 1);
    let texels = show.eye.zw * upright;
    let nx = clamp(i32(ceil(length(dx * texels) / 1.5)), 1, 4);
    let ny = clamp(i32(ceil(length(dy * texels) / 1.5)), 1, 4);
    // Half a texel away from the picture of the other eye.
    let half_texel = 0.5 / upright;
    let low = show.eye.xy + half_texel;
    let high = show.eye.xy + show.eye.zw - half_texel;
    var sum = vec3f(0.0);
    for (var j = 0; j < ny; j++) {
        for (var i = 0; i < nx; i++) {
            let o = vec2f((f32(i) + 0.5) / f32(nx), (f32(j) + 0.5) / f32(ny)) - 0.5;
            var q = p + dx * o.x + dy * o.y;
            if show.kind.x == 2.0 {
                q.x = fract(q.x);
            }
            let uv = clamp(show.eye.xy + q * show.eye.zw, low, high);
            sum += textureSampleLevel(frame, smooth_sampler, stored(uv), 0.0).rgb;
        }
    }
    return vec4f(sum / f32(nx * ny) * covered, 1.0);
}
