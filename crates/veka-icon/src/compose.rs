//! The pixels of an icon: the background, then each layer with its shadow and its glass, inside a square
//! with round corners. Pure arithmetic: the layers and the matter come already drawn.

use crate::model::{Icon, Kind, Layer, Rgb};

/// The tile of a macOS icon, on its 1024 pixel grid.
const MAC_TILE: f32 = 824.0;

/// Pixels in RGBA, 8 bits, alpha not premultiplied, line after line.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Picture {
    /// The pixel at (`x`, `y`) from the top left.
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let i = (y as usize * self.width as usize + x as usize) * 4;
        std::array::from_fn(|c| self.rgba[i + c])
    }

    /// The picture turned by `degrees`, clockwise around its center, in the box that holds it whole.
    pub fn turned(&self, degrees: f32) -> Picture {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let (w, h) = (self.width as f32, self.height as f32);
        let width = ((w * cos.abs() + h * sin.abs()).ceil() as u32).max(1);
        let height = ((w * sin.abs() + h * cos.abs()).ceil() as u32).max(1);
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                let dx = x as f32 + 0.5 - width as f32 / 2.0;
                let dy = y as f32 + 0.5 - height as f32 / 2.0;
                // Where this pixel comes from, between four pixels.
                let sx = dx * cos + dy * sin + w / 2.0 - 0.5;
                let sy = dy * cos - dx * sin + h / 2.0 - 0.5;
                let (left, top) = (sx.floor(), sy.floor());
                let mut sum = [0.0f32; 4];
                for (px, wx) in [(left, 1.0 - (sx - left)), (left + 1.0, sx - left)] {
                    for (py, wy) in [(top, 1.0 - (sy - top)), (top + 1.0, sy - top)] {
                        if px < 0.0 || py < 0.0 || px >= w || py >= h {
                            continue;
                        }
                        let [r, g, b, a] = self.pixel(px as u32, py as u32).map(f32::from);
                        let alpha = a / 255.0 * wx * wy;
                        sum[0] += r * alpha;
                        sum[1] += g * alpha;
                        sum[2] += b * alpha;
                        sum[3] += alpha;
                    }
                }
                let a = sum[3];
                let color = |v: f32| if a > 0.0 { byte(v / a) } else { 0 };
                rgba.extend([color(sum[0]), color(sum[1]), color(sum[2]), byte(a * 255.0)]);
            }
        }
        Picture { width, height, rgba }
    }

    /// The picture at another size: areas are averaged when it shrinks, and interpolated when it grows.
    pub fn resized(&self, width: u32, height: u32) -> Picture {
        let (width, height) = (width.max(1), height.max(1));
        let columns = weights(self.width, width);
        let rows = weights(self.height, height);
        // Premultiplied, so that clear pixels add no color.
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        for row in &rows {
            for column in &columns {
                let mut sum = [0.0f32; 4];
                for &(y, wy) in row {
                    for &(x, wx) in column {
                        let [r, g, b, a] = self.pixel(x, y).map(f32::from);
                        let w = wx * wy;
                        let alpha = a / 255.0 * w;
                        sum[0] += r * alpha;
                        sum[1] += g * alpha;
                        sum[2] += b * alpha;
                        sum[3] += alpha;
                    }
                }
                let a = sum[3];
                let color = |v: f32| if a > 0.0 { byte(v / a) } else { 0 };
                rgba.extend([color(sum[0]), color(sum[1]), color(sum[2]), byte(a * 255.0)]);
            }
        }
        Picture { width, height, rgba }
    }
}

/// The Abstract Waves of an icon, each a picture of the whole tile: behind the layers, and inside each layer
/// made of it (in the order of the layers).
#[derive(Clone, Debug, Default)]
pub struct Matter {
    pub background: Option<Picture>,
    pub layers: Vec<Option<Picture>>,
}

fn byte(v: f32) -> u8 {
    (v + 0.5).clamp(0.0, 255.0) as u8
}

/// For each of `to` pixels along an axis, the pixels of `from` it is made of, with their weights (their sum
/// is 1).
fn weights(from: u32, to: u32) -> Vec<Vec<(u32, f32)>> {
    let step = from as f32 / to as f32;
    (0..to)
        .map(|i| {
            if step <= 1.0 {
                let at = ((i as f32 + 0.5) * step - 0.5).clamp(0.0, (from - 1) as f32);
                let low = at.floor() as u32;
                let t = at - low as f32;
                return vec![(low, 1.0 - t), ((low + 1).min(from - 1), t)];
            }
            let (start, end) = (i as f32 * step, (i as f32 + 1.0) * step);
            (start.floor() as u32..(end.ceil() as u32).min(from))
                .map(|s| (s, (end.min(s as f32 + 1.0) - start.max(s as f32)) / step))
                .collect()
        })
        .collect()
}

/// A square of one value per pixel.
#[derive(Clone)]
struct Plane {
    side: usize,
    v: Vec<f32>,
}

impl Plane {
    fn new(side: usize) -> Self {
        Plane {
            side,
            v: vec![0.0; side * side],
        }
    }

    /// The value at (`x`, `y`), 0 outside.
    fn at(&self, x: isize, y: isize) -> f32 {
        let n = self.side as isize;
        if x < 0 || y < 0 || x >= n || y >= n {
            return 0.0;
        }
        self.v[(y * n + x) as usize]
    }

    /// Three box blurs of `radius`, close to a Gaussian blur.
    fn blurred(&self, radius: usize) -> Plane {
        let mut out = self.clone();
        if radius == 0 {
            return out;
        }
        let n = self.side;
        let mut line = vec![0.0; n];
        for _ in 0..3 {
            for (stride, step) in [(1, n), (n, 1)] {
                for l in 0..n {
                    let first = l * step;
                    for (i, v) in line.iter_mut().enumerate() {
                        *v = out.v[first + i * stride];
                    }
                    // A running sum; past an end, the end's value goes on.
                    let get = |i: isize| line[i.clamp(0, n as isize - 1) as usize];
                    let r = radius as isize;
                    let mut sum: f32 = (-r..=r).map(get).sum();
                    for i in 0..n as isize {
                        out.v[first + i as usize * stride] = sum / (2 * r + 1) as f32;
                        sum += get(i + r + 1) - get(i - r);
                    }
                }
            }
        }
        out
    }
}

/// How much of the pixel at (`x`, `y`) is inside the tile of `side` pixels: a square whose corners are
/// continuous curves, as Apple's icons.
fn tile_coverage(x: f32, y: f32, side: f32) -> f32 {
    const EXPONENT: f32 = 2.6;
    let corner = side * 0.26;
    let half = side * 0.5;
    let qx = ((x - half).abs() - (half - corner)).max(0.0);
    let qy = ((y - half).abs() - (half - corner)).max(0.0);
    if qx == 0.0 || qy == 0.0 {
        return 1.0;
    }
    let d = (qx.powf(EXPONENT) + qy.powf(EXPONENT)).powf(1.0 / EXPONENT) - corner;
    (0.5 - d).clamp(0.0, 1.0)
}

/// The square tile of the icon, `side` pixels, clear around its round corners. `sprites` holds the drawing of
/// each layer at the size of its box (`None`: nothing to draw), and `matter` the Abstract Waves of this side.
pub fn compose(icon: &Icon, sprites: &[Option<Picture>], matter: &Matter, side: u32) -> Picture {
    let side = side.max(1);
    let n = side as usize;
    let [top, bottom] = [icon.background.top, icon.background.bottom].map(|c| c.0.map(f32::from));
    // The color, red, green and blue apart; the tile is opaque inside its shape.
    let mut color: [Plane; 3] = std::array::from_fn(|_| Plane::new(n));
    let waves = matter
        .background
        .as_ref()
        .filter(|p| icon.background.waves && p.width == side);
    let along: Vec<f32> = (0..n * n)
        .map(|i| {
            let at = |v: usize| (v as f32 + 0.5) / n as f32;
            icon.background.along(at(i % n), at(i / n))
        })
        .collect();
    let gradient = |c: usize, i: usize| top[c] + (bottom[c] - top[c]) * along[i];
    for (c, plane) in color.iter_mut().enumerate() {
        for (i, v) in plane.v.iter_mut().enumerate() {
            *v = gradient(c, i);
        }
        if let Some(waves) = waves {
            for (i, v) in plane.v.iter_mut().enumerate() {
                *v = f32::from(waves.rgba[i * 4 + c]);
            }
        }
    }
    // What glass looks through: over a background of waves, their color without their lines, so that they stay
    // behind the layers instead of running across them.
    let mut seen = waves.map(|waves| {
        std::array::from_fn::<Plane, 3, _>(|c| {
            let tint = (0..n * n)
                .map(|i| f32::from(waves.rgba[i * 4 + c]) - gradient(c, i))
                .sum::<f32>()
                / (n * n) as f32;
            let mut plane = Plane::new(n);
            for (i, v) in plane.v.iter_mut().enumerate() {
                *v = (gradient(c, i) + tint).clamp(0.0, 255.0);
            }
            plane
        })
    });
    for (i, (layer, sprite)) in icon.layers.iter().zip(sprites).enumerate() {
        if let Some(sprite) = sprite
            && !layer.hidden
            && layer.opacity > 0.0
        {
            let waves = matter.layers.get(i).and_then(Option::as_ref);
            let waves = waves.filter(|p| p.width == side);
            let turned = (layer.rotation != 0.0).then(|| sprite.turned(layer.rotation));
            let sprite = turned.as_ref().unwrap_or(sprite);
            draw_layer(&mut color, seen.as_mut(), layer, sprite, waves);
        }
    }
    let mut rgba = Vec::with_capacity(n * n * 4);
    for y in 0..n {
        for x in 0..n {
            let inside = tile_coverage(x as f32 + 0.5, y as f32 + 0.5, side as f32);
            let i = y * n + x;
            rgba.extend([
                byte(color[0].v[i]),
                byte(color[1].v[i]),
                byte(color[2].v[i]),
                byte(inside * 255.0),
            ]);
        }
    }
    Picture {
        width: side,
        height: side,
        rgba,
    }
}

/// `layer`, drawn as `sprite` and made of the Abstract Waves `waves`, over the icon (`color`) and over what
/// glass looks through (`seen`, when it differs from the icon).
fn draw_layer(
    color: &mut [Plane; 3],
    mut seen: Option<&mut [Plane; 3]>,
    layer: &Layer,
    sprite: &Picture,
    waves: Option<&Picture>,
) {
    let n = color[0].side;
    let side = n as f32;
    let left = ((0.5 + layer.x) * side - sprite.width as f32 * 0.5).round() as isize;
    let top = ((0.5 + layer.y) * side - sprite.height as f32 * 0.5).round() as isize;
    // A layer's waves lie on its own color, often white, where the highlights of the matter barely show: they
    // also set how strongly what the waves add to that color stands out (as drawn at 1).
    let base = layer.color.unwrap_or(Rgb::WHITE).0.map(f32::from);
    let strength = 1.0 + 0.6 * (layer.waves_style.highlights - 1.0);
    // The layer's coverage and color, on the icon's grid.
    let mut alpha = Plane::new(n);
    let mut paint = vec![[0.0f32; 3]; n * n];
    for sy in 0..sprite.height {
        for sx in 0..sprite.width {
            let (x, y) = (left + sx as isize, top + sy as isize);
            if x < 0 || y < 0 || x >= n as isize || y >= n as isize {
                continue;
            }
            let [r, g, b, a] = sprite.pixel(sx, sy).map(f32::from);
            let i = y as usize * n + x as usize;
            alpha.v[i] = a / 255.0;
            paint[i] = match waves.filter(|_| layer.waves && layer.kind != Kind::Image) {
                Some(waves) => {
                    // Mirrored: its bands run the other way than the background's, never as if those went
                    // on across the layer.
                    let pixel = waves.pixel((n - 1 - x as usize) as u32, y as u32).map(f32::from);
                    let [wr, wg, wb] = std::array::from_fn(|c| {
                        (base[c] + (pixel[c] - base[c]) * strength).clamp(0.0, 255.0)
                    });
                    match layer.color {
                        // The matter of its color.
                        Some(_) => [wr, wg, wb],
                        // Its own colors, seen through white matter.
                        None => [r * wr / 255.0, g * wg / 255.0, b * wb / 255.0],
                    }
                }
                None => [r, g, b],
            };
        }
    }
    // What the glass shows through: the icon before this layer and its shadow, out of focus.
    let behind = ((layer.glass || layer.waves) && layer.kind != Kind::Image).then(|| {
        let through = seen.as_deref().unwrap_or(color);
        std::array::from_fn::<Plane, 3, _>(|c| through[c].blurred((side * 0.02).round() as usize))
    });
    if layer.shadow > 0.0 {
        let soft = alpha.blurred((side * 0.015).round() as usize);
        let drop = (side * 0.02).round() as isize;
        let strength = layer.shadow * layer.opacity * 0.6;
        for y in 0..n {
            for x in 0..n {
                let shade = soft.at(x as isize, y as isize - drop) * strength;
                for plane in color.iter_mut().chain(seen.iter_mut().flat_map(|s| s.iter_mut())) {
                    plane.v[y * n + x] *= 1.0 - shade;
                }
            }
        }
    }
    // The width of the lit edges.
    let rim = ((side * 0.008).round() as isize).max(1);
    let height = sprite.height.max(2) as f32 - 1.0;
    for y in 0..n {
        for x in 0..n {
            let i = y * n + x;
            let a = alpha.v[i];
            if a <= 0.0 {
                continue;
            }
            let mut pixel = paint[i];
            if let Some(behind) = &behind {
                let (x, y) = (x as isize, y as isize);
                let v = ((y - top) as f32 / height).clamp(0.0, 1.0);
                // An edge is where the layer stops just above, or just below.
                let above = ((a - alpha.at(x, y - rim)) / a).max(0.0);
                let below = ((a - alpha.at(x, y + rim)) / a).max(0.0);
                // Waves keep more of their own matter than clear glass.
                let body = if layer.waves { 0.9 } else { 0.72 };
                let sheen = if layer.waves { 0.08 } else { 0.22 } * (1.0 - v);
                let light = (sheen + 0.8 * above + 0.35 * below).min(1.0);
                for (c, value) in pixel.iter_mut().enumerate() {
                    let seen = behind[c].v[i];
                    let tinted = seen + (*value - seen) * body;
                    *value = tinted + (255.0 - tinted) * light;
                }
            }
            let cover = a * layer.opacity;
            for planes in std::iter::once(&mut *color).chain(seen.as_deref_mut()) {
                for (c, plane) in planes.iter_mut().enumerate() {
                    plane.v[i] += (pixel[c] - plane.v[i]) * cover;
                }
            }
        }
    }
}

/// The icon on the grid of macOS, `side` pixels: the tile takes 824 of 1024, with a soft shadow in its
/// margin. `sprites` and `matter` are drawn for a tile of [`mac_tile_side`].
pub fn mac_framed(icon: &Icon, sprites: &[Option<Picture>], matter: &Matter, side: u32) -> Picture {
    let side = side.max(1);
    let tile_side = mac_tile_side(side);
    let tile = compose(icon, sprites, matter, tile_side);
    let n = side as usize;
    let margin = ((side - tile_side) / 2) as usize;
    let unit = side as f32 / 1024.0;
    let mut shape = Plane::new(n);
    for y in 0..tile_side as usize {
        for x in 0..tile_side as usize {
            shape.v[(y + margin) * n + x + margin] = f32::from(tile.pixel(x as u32, y as u32)[3]) / 255.0;
        }
    }
    let soft = shape.blurred((unit * 10.0).round() as usize);
    let drop = (unit * 10.0).round() as isize;
    let mut rgba = Vec::with_capacity(n * n * 4);
    for y in 0..n {
        for x in 0..n {
            let shadow = soft.at(x as isize, y as isize - drop) * 0.3;
            let inside = x >= margin
                && y >= margin
                && x < margin + tile_side as usize
                && y < margin + tile_side as usize;
            let [r, g, b, a] = if inside {
                tile.pixel((x - margin) as u32, (y - margin) as u32)
                    .map(f32::from)
            } else {
                [0.0; 4]
            };
            // The tile over its black shadow.
            let a = a / 255.0;
            let out = a + shadow * (1.0 - a);
            let color = |v: f32| if out > 0.0 { byte(v * a / out) } else { 0 };
            rgba.extend([color(r), color(g), color(b), byte(out * 255.0)]);
        }
    }
    Picture {
        width: side,
        height: side,
        rgba,
    }
}

/// The side of the tile of a macOS icon of `side` pixels.
pub fn mac_tile_side(side: u32) -> u32 {
    ((side as f32 * MAC_TILE / 1024.0).round() as u32).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Background, Icon, Kind, Layer, WavesStyle};

    /// A red background, so that what a layer lets through shows.
    fn red() -> Icon {
        Icon {
            background: Background {
                top: Rgb::new(255, 0, 0),
                bottom: Rgb::new(255, 0, 0),
                ..Background::default()
            },
            layers: Vec::new(),
        }
    }

    fn square(side: u32, rgba: [u8; 4]) -> Picture {
        Picture {
            width: side,
            height: side,
            rgba: rgba.repeat((side * side) as usize),
        }
    }

    /// A plain layer (no glass, no shadow) of a fifth of the icon.
    fn flat() -> Layer {
        Layer {
            size: 0.2,
            glass: false,
            shadow: 0.0,
            ..Layer::symbol("square")
        }
    }

    fn plain() -> Matter {
        Matter::default()
    }

    #[test]
    fn abstract_waves_give_the_background_and_a_layer_their_matter() {
        let mut icon = red();
        icon.background.waves = true;
        icon.layers = vec![Layer {
            waves: true,
            ..flat()
        }];
        let matter = Matter {
            background: Some(square(100, [0, 0, 255, 255])),
            layers: vec![Some(square(100, [0, 255, 0, 255]))],
        };
        let p = compose(&icon, &[Some(square(20, [255, 255, 255, 255]))], &matter, 100);
        assert_eq!(p.pixel(10, 50), [0, 0, 255, 255], "the background's matter");
        let [r, g, b, _] = p.pixel(50, 50);
        assert!(
            g > 150 && g > r && g > b,
            "the layer shows its matter: {r} {g} {b}"
        );
    }

    #[test]
    fn a_layer_s_waves_run_the_other_way_than_the_background_s() {
        let mut icon = red();
        icon.background.waves = true;
        icon.layers = vec![Layer {
            waves: true,
            shadow: 0.0,
            ..flat()
        }];
        // The matter of one look is the same picture: red on the left, blue on the right.
        let mut halves = square(100, [255, 0, 0, 255]);
        for (i, p) in halves.rgba.chunks_exact_mut(4).enumerate() {
            if i % 100 >= 50 {
                p.copy_from_slice(&[0, 0, 255, 255]);
            }
        }
        let matter = Matter {
            background: Some(halves.clone()),
            layers: vec![Some(halves)],
        };
        let p = compose(&icon, &[Some(square(60, [255, 255, 255, 255]))], &matter, 100);
        assert_eq!(p.pixel(10, 50), [255, 0, 0, 255], "the background, as drawn");
        let [left, right] = [p.pixel(35, 50), p.pixel(65, 50)];
        assert!(
            left[2] > left[0] && right[0] > right[2],
            "mirrored on the layer, so that it never goes on from the background: {left:?} {right:?}"
        );
    }

    #[test]
    fn highlights_show_on_a_white_layer_of_waves() {
        // White matter with faint upright bands, as the waves of a white layer.
        let mut bands = square(100, [255, 255, 255, 255]);
        for (i, p) in bands.rgba.chunks_exact_mut(4).enumerate() {
            if (i % 100) / 10 % 2 == 1 {
                p.copy_from_slice(&[235, 235, 235, 255]);
            }
        }
        let matter = Matter {
            background: None,
            layers: vec![Some(bands)],
        };
        let contrast = |highlights: f32| {
            let mut icon = red();
            icon.layers = vec![Layer {
                waves: true,
                shadow: 0.0,
                waves_style: WavesStyle {
                    highlights,
                    ..WavesStyle::default()
                },
                ..flat()
            }];
            let p = compose(&icon, &[Some(square(60, [255, 255, 255, 255]))], &matter, 100);
            p.pixel(45, 50)[1].abs_diff(p.pixel(55, 50)[1])
        };
        let (none, usual, most) = (contrast(0.0), contrast(1.0), contrast(2.0));
        assert!(none < usual / 2 + 2, "{none} {usual} {most}");
        assert!(most >= usual + 8, "{none} {usual} {most}");
    }

    #[test]
    fn glass_keeps_the_background_waves_behind_it() {
        let mut icon = red();
        icon.background.waves = true;
        icon.layers = vec![Layer {
            glass: true,
            shadow: 0.0,
            ..flat()
        }];
        // Upright stripes, red and blue, as the waves.
        let mut stripes = square(100, [255, 0, 0, 255]);
        for (i, p) in stripes.rgba.chunks_exact_mut(4).enumerate() {
            if (i % 100) / 10 % 2 == 1 {
                p.copy_from_slice(&[0, 0, 255, 255]);
            }
        }
        let matter = Matter {
            background: Some(stripes),
            layers: Vec::new(),
        };
        let p = compose(&icon, &[Some(square(60, [255, 255, 255, 255]))], &matter, 100);
        assert_ne!(p.pixel(5, 50), p.pixel(15, 50), "around the layer, the waves");
        let [r, g, b, _] = p.pixel(45, 50);
        let beside = p.pixel(55, 50);
        assert!(
            r.abs_diff(beside[0]) <= 2 && b.abs_diff(beside[2]) <= 2,
            "no stripes on the layer: {:?} {beside:?}",
            p.pixel(45, 50)
        );
        assert!(b > g, "their color is still seen through it: {r} {g} {b}");
    }

    #[test]
    fn the_background_fills_a_rounded_square_with_clear_corners() {
        let icon = Icon {
            background: Background {
                top: Rgb::new(200, 0, 0),
                bottom: Rgb::new(0, 0, 200),
                ..Background::default()
            },
            layers: Vec::new(),
        };
        let p = compose(&icon, &[], &plain(), 100);
        assert_eq!((p.width, p.height), (100, 100));
        for (x, y) in [(0, 0), (99, 0), (0, 99), (99, 99)] {
            assert_eq!(p.pixel(x, y)[3], 0, "corner {x},{y}");
        }
        assert_eq!(p.pixel(50, 50)[3], 255);
        assert_eq!(p.pixel(0, 50)[3], 255, "the sides are straight");
        let (top, bottom) = (p.pixel(50, 0), p.pixel(50, 99));
        assert!(top[0] > 190 && top[2] < 10, "{top:?}");
        assert!(bottom[2] > 190 && bottom[0] < 10, "{bottom:?}");
    }

    #[test]
    fn the_background_follows_its_angle() {
        let mut icon = red();
        icon.background.top = Rgb::new(0, 0, 0);
        icon.background.bottom = Rgb::new(255, 255, 255);
        icon.background.angle = 90.0;
        let p = compose(&icon, &[], &plain(), 64);
        assert!(p.pixel(4, 32)[0] < 30 && p.pixel(59, 32)[0] > 225);
        assert_eq!(p.pixel(20, 20), p.pixel(20, 44), "the same from top to bottom");
        icon.background.angle = 0.0;
        let p = compose(&icon, &[], &plain(), 64);
        assert!(p.pixel(32, 4)[0] > 225 && p.pixel(32, 59)[0] < 30, "upward");
    }

    #[test]
    fn a_turned_picture_keeps_its_colors_and_its_center() {
        // A bar: red on the left, blue on the right.
        let bar = Picture {
            width: 40,
            height: 10,
            rgba: (0..400)
                .flat_map(|i| {
                    if i % 40 < 20 {
                        [255, 0, 0, 255]
                    } else {
                        [0, 0, 255, 255]
                    }
                })
                .collect(),
        };
        let up = bar.turned(90.0);
        assert!(up.height >= 40 && up.width <= 11, "{} x {}", up.width, up.height);
        assert_eq!(
            up.pixel(5, 5),
            [255, 0, 0, 255],
            "clockwise: the left end goes up"
        );
        assert_eq!(up.pixel(5, 35), [0, 0, 255, 255]);
        let slanted = bar.turned(45.0);
        assert_eq!(slanted.pixel(0, slanted.height - 1)[3], 0, "clear around it");
    }

    #[test]
    fn a_layer_sits_at_its_offset_from_the_center() {
        let mut icon = red();
        icon.layers = vec![Layer { x: 0.25, ..flat() }];
        let p = compose(&icon, &[Some(square(20, [0, 255, 0, 255]))], &plain(), 100);
        assert_eq!(p.pixel(75, 50), [0, 255, 0, 255]);
        assert_eq!(p.pixel(66, 41), [0, 255, 0, 255]);
        assert_eq!(p.pixel(50, 50), [255, 0, 0, 255]);
    }

    #[test]
    fn a_hidden_layer_does_not_show_and_a_faded_one_mixes() {
        let green = Some(square(20, [0, 255, 0, 255]));
        let mut icon = red();
        icon.layers = vec![Layer {
            hidden: true,
            ..flat()
        }];
        assert_eq!(
            compose(&icon, std::slice::from_ref(&green), &plain(), 100).pixel(50, 50),
            [255, 0, 0, 255]
        );
        icon.layers = vec![Layer {
            opacity: 0.5,
            ..flat()
        }];
        let [r, g, _, a] = compose(&icon, &[green], &plain(), 100).pixel(50, 50);
        assert!(
            (126..=129).contains(&r) && (126..=129).contains(&g) && a == 255,
            "{r} {g} {a}"
        );
    }

    #[test]
    fn a_shadow_falls_below_a_layer() {
        let sprite = [Some(square(20, [255, 255, 255, 255]))];
        let mut icon = red();
        icon.layers = vec![Layer {
            shadow: 1.0,
            ..flat()
        }];
        let p = compose(&icon, &sprite, &plain(), 100);
        let below = p.pixel(50, 61)[0];
        let above = p.pixel(50, 38)[0];
        assert!(below < 230, "darker under the layer: {below}");
        assert!(below < above, "it falls downwards: {below} {above}");
        assert_eq!(p.pixel(50, 90), [255, 0, 0, 255]);
    }

    #[test]
    fn glass_lets_the_background_through_and_catches_the_light_on_top() {
        let mut icon = red();
        icon.layers = vec![Layer {
            size: 0.5,
            glass: true,
            shadow: 0.0,
            ..Layer::symbol("square")
        }];
        let p = compose(&icon, &[Some(square(100, [255, 255, 255, 255]))], &plain(), 200);
        let center = p.pixel(100, 100)[1];
        let top = p.pixel(100, 50)[1];
        assert!(
            (100..=235).contains(&center),
            "translucent white over red: {center}"
        );
        assert!(top > center + 30, "a lit edge: {top} {center}");
        assert_eq!(p.pixel(100, 180), [255, 0, 0, 255], "nothing outside the layer");
    }

    #[test]
    fn an_image_is_shown_as_it_is_without_glass() {
        let mut icon = red();
        // As read from a file that doesn't say `glass = false`.
        icon.layers = vec![Layer {
            glass: true,
            ..Layer {
                kind: Kind::Image,
                ..flat()
            }
        }];
        let p = compose(&icon, &[Some(square(20, [0, 255, 0, 255]))], &plain(), 100);
        assert_eq!(p.pixel(50, 40), [0, 255, 0, 255]);
    }

    #[test]
    fn the_mac_icon_keeps_a_margin_around_its_tile() {
        let p = mac_framed(&red(), &[], &plain(), 1024);
        assert_eq!((p.width, p.height), (1024, 1024));
        assert_eq!(p.pixel(20, 512)[3], 0, "the margin is clear");
        assert_eq!(p.pixel(110, 512), [255, 0, 0, 255], "the tile starts at 100 px");
        assert_eq!(p.pixel(912, 512), [255, 0, 0, 255]);
        let shadow = p.pixel(512, 930);
        assert!(shadow[3] > 0 && shadow[3] < 255 && shadow[0] < 100, "{shadow:?}");
    }

    #[test]
    fn resizing_averages_the_pixels() {
        let mut p = square(4, [0, 0, 0, 0]);
        // The left half opaque white.
        for y in 0..4 {
            for x in 0..2 {
                let i = (y * 4 + x) * 4;
                p.rgba[i..i + 4].copy_from_slice(&[255, 255, 255, 255]);
            }
        }
        let half = p.resized(2, 2);
        assert_eq!(half.pixel(0, 0), [255, 255, 255, 255]);
        assert_eq!(half.pixel(1, 0)[3], 0);
        let one = p.resized(1, 1);
        assert_eq!(
            one.pixel(0, 0),
            [255, 255, 255, 128],
            "clear pixels don't darken the color"
        );
        assert_eq!(p.resized(8, 8).pixel(0, 0), [255, 255, 255, 255]);
    }
}
