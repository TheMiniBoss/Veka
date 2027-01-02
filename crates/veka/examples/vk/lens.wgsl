// A magnifier, for `backdropEffect`: what is behind, `zoom` times larger in the middle.
fn effect(position: vec2f, zoom: f32) -> vec4f {
    let inside = clamp(0.5 - shape_distance(position) / pixel(), 0.0, 1.0);
    let middle = view_size() * 0.5;
    let away = position - middle;
    let r = clamp(length(away / middle), 0.0, 1.0);
    let seen = behind(middle + away * mix(1.0 / zoom, 1.0, r * r * r), 0.0);
    // A light rim.
    let rim = smoothstep(0.9, 1.0, r) * 0.5;
    return mix(seen, vec4f(1.0), rim) * inside;
}
