// Liquid glass (as 27), for `backdropEffect`. Lengths that follow the screen (the bright line) are in
// pixels.
//
// lens: blur, refraction. edge: width of the curved edge, separation of the colors. light: highlight, saturation.
// rim: dark ring, inner light. shade: shadow, its radius.

fn glass_color(c: vec4f) -> vec3f { return c.rgb / max(c.a, 1e-4); }

fn effect(position: vec2f, lens: vec2f, edge: vec2f, light: vec2f, rim: vec2f, shade: vec2f) -> vec4f {
    let px = pixel();
    let dist = shape_distance(position);
    let coverage = clamp(0.5 - dist / px, 0.0, 1.0);

    // Drop shadow, soft and moved down a little, only outside the glass.
    var shadow = 0.0;
    if (shade.x > 0.0 && shade.y > 0.0) {
        let below = shape_distance(position - vec2f(0.0, shade.y * 0.35));
        shadow = shade.x * (1.0 - smoothstep(-shade.y * 0.5, shade.y, below)) * (1.0 - coverage);
    }
    if (coverage <= 0.0) { return vec4f(0.0, 0.0, 0.0, shadow); }

    // Outward normal.
    var n = vec2f(
        shape_distance(position + vec2f(px, 0.0)) - shape_distance(position - vec2f(px, 0.0)),
        shape_distance(position + vec2f(0.0, px)) - shape_distance(position - vec2f(0.0, px)),
    );
    n = n / max(length(n), 1e-4);

    // The edge bends the background, above all at the very edge.
    let inside = max(-dist, 0.0);
    let bezel = max(edge.x, px);
    let slope = 1.0 - clamp(inside / bezel, 0.0, 1.0);
    let offset = n * lens.y * slope * slope;
    let center = behind(position + offset, lens.x);
    var col = glass_color(center);
    if (edge.y > 0.001 && !reduced()) {
        col.r = glass_color(behind(position + offset * (1.0 + edge.y), lens.x)).r;
        col.b = glass_color(behind(position + offset * (1.0 - edge.y), lens.x)).b;
    }
    let veil = tint();
    col = mix(vec3f(dot(col, vec3f(0.2126, 0.7152, 0.0722))), col, light.y);
    col = mix(col, veil.rgb, veil.a);

    // What is behind may be transparent (a window over Mica or vibrancy): the body keeps its opacity, plus the
    // tint, and the light adds on top.
    let body = mix(center.a, 1.0, veil.a);

    // Light of the glass itself: brighter at the top.
    let inner = rim.y * 0.14 * (1.0 - clamp(position.y / max(view_size().y, 1e-4), 0.0, 1.0));

    // Dark ring: a sharp line a little inside the highlight (which would hide it at the very edge), then a wide
    // shadow that fades inwards.
    let line = (inside - max(bezel * 0.07, 2.5)) / max(bezel * 0.06, 1.5);
    let ring = clamp(rim.x * 1.1 * (0.75 * exp(-line * line) + 0.4 * exp(-inside / max(bezel * 0.45, px))), 0.0, 0.6);
    col = (col + vec3f(inner)) * (1.0 - ring);

    // Highlight: a bright line at the very edge, turned towards the light (the pointer, otherwise the top left).
    let at = pointer();
    var to_light = normalize(vec2f(-0.55, -1.0));
    if (at.z > 0.5) { to_light = normalize(at.xy - position + vec2f(1e-3)); }
    let facing = clamp(dot(n, to_light), 0.0, 1.0);
    let back = clamp(dot(n, -to_light), 0.0, 1.0);
    let line_light = exp(-inside / (1.6 * px));
    var spec = light.x * (line_light * (0.25 + 0.75 * facing + 0.35 * back) + 0.18 * pow(slope, 3.0) * facing);
    // Interactive glass: a soft glow under the pointer, and the nearest edge lights up.
    if (at.z > 0.5) {
        let size = view_size();
        let r = max(min(size.x, size.y) * 0.6, 24.0 * px);
        let d = at.xy - position;
        let near = exp(-dot(d, d) / (r * r));
        spec += light.x * (0.16 * near + 0.9 * line_light * near);
    }

    // Premultiplied: body, then light (and ring) where the background is transparent.
    let glow = spec + inner * (1.0 - body);
    let alpha = clamp(body + (1.0 - body) * (clamp(spec + inner, 0.0, 1.0) + ring * 0.6), 0.0, 1.0) * coverage;
    let color = (max(col, vec3f(0.0)) * body + vec3f(glow)) * coverage;
    return vec4f(color, alpha + shadow * (1.0 - alpha));
}
