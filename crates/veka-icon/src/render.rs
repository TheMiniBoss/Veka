//! Each layer's picture: symbols and SVG drawn by Veka's renderer, images decoded. And the Abstract Waves
//! of the icon, drawn still.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;

use veka::graphics::CornerRadii;
use veka::prelude::*;
use veka::symbols::Variants;
use veka::text::Weight;
use veka::ui::views::{Chroma, Material, WavesPalette};
use veka_render_wgpu::{Gpu, OffscreenRenderer};

use crate::compose::{Matter, Picture};
use crate::model::{Background, Icon, Kind, Layer, Rgb, WavesColors, WavesStyle};

/// What makes a layer's picture: the same key gives the same pixels.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Key {
    kind: Kind,
    source: String,
    color: Option<Rgb>,
    weight: u16,
    side: u32,
    modified: Option<SystemTime>,
}

/// The side, in points, that the waves are drawn on before being scaled to the icon: at every size they
/// look as on a surface of that side.
const WAVES_POINTS: f32 = 200.0;

/// The seconds of the moving matter that [`WavesStyle::variation`] goes through: about one of its cycles.
const VARIATION_SECONDS: f32 = 54.0;

/// What makes a picture of waves: the colors under them, their look (its numbers by their bits) and the side.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct WavesKey {
    top: Rgb,
    bottom: Rgb,
    ends: [[u32; 2]; 2],
    colors: WavesColors,
    color: Rgb,
    numbers: [u32; 4],
    side: u32,
}

/// The palette of `colors`; `None` for a color of one's own.
fn palette(colors: WavesColors) -> Option<WavesPalette> {
    Some(match colors {
        WavesColors::Veka => WavesPalette::Veka,
        WavesColors::Original => WavesPalette::Original,
        WavesColors::Amethyst => WavesPalette::Amethyst,
        WavesColors::Ocean => WavesPalette::Ocean,
        WavesColors::Aurora => WavesPalette::Aurora,
        WavesColors::Sunset => WavesPalette::Sunset,
        WavesColors::Silver => WavesPalette::Silver,
        WavesColors::Custom => return None,
    })
}

/// Draws layers, keeping what it drew: moving a layer or fading it draws nothing again. The graphics
/// device is opened for the first symbol, SVG or waves: images and plain colors need none.
#[derive(Default)]
pub struct Renderer {
    /// Kept from a picture to the next: making one builds its pipelines, far longer than drawing with it.
    painter: Option<OffscreenRenderer>,
    drawn: HashMap<Key, Result<Picture, String>>,
    waves: HashMap<WavesKey, Result<Picture, String>>,
}

impl std::fmt::Debug for Renderer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Renderer({} pictures)", self.drawn.len())
    }
}

impl Renderer {
    pub fn new() -> Self {
        Renderer::default()
    }

    /// The picture of each layer of `icon` for a tile of `side` pixels, and why some have none. Files are
    /// read in `assets`. Hidden layers have no picture.
    pub fn pictures(&mut self, icon: &Icon, assets: &Path, side: u32) -> (Vec<Option<Picture>>, Vec<String>) {
        let mut errors = Vec::new();
        // Past a few edits, what was drawn for other settings is dropped.
        if self.drawn.len() > 64 {
            self.drawn.clear();
        }
        let pictures = icon
            .layers
            .iter()
            .map(|layer| {
                if layer.hidden {
                    return None;
                }
                let key = Key {
                    kind: layer.kind,
                    source: layer.source.clone(),
                    color: layer.color,
                    weight: if layer.kind == Kind::Symbol {
                        layer.weight
                    } else {
                        400
                    },
                    side: ((layer.size * side as f32).round() as u32).clamp(1, 4096),
                    modified: (layer.kind != Kind::Symbol)
                        .then(|| {
                            std::fs::metadata(assets.join(&layer.source))
                                .ok()?
                                .modified()
                                .ok()
                        })
                        .flatten(),
                };
                if !self.drawn.contains_key(&key) {
                    let picture = self.draw(layer, assets, key.side);
                    self.drawn.insert(key.clone(), picture);
                }
                match &self.drawn[&key] {
                    Ok(p) => Some(p.clone()),
                    Err(e) => {
                        errors.push(e.clone());
                        None
                    }
                }
            })
            .collect();
        (pictures, errors)
    }

    /// The Abstract Waves of `icon` for a tile of `side` pixels, and why some are missing.
    pub fn matter(&mut self, icon: &Icon, side: u32) -> (Matter, Vec<String>) {
        let mut errors = Vec::new();
        let mut over = |top: Rgb, bottom: Rgb, ends: [[f32; 2]; 2], style: WavesStyle| {
            let key = WavesKey {
                top,
                bottom,
                ends: ends.map(|p| p.map(f32::to_bits)),
                colors: style.colors,
                color: style.color,
                numbers: [style.size, style.relief, style.highlights, style.variation].map(f32::to_bits),
                side,
            };
            // Past a few changes of look or size, what was drawn is dropped.
            if self.waves.len() > 8 {
                self.waves.clear();
            }
            if !self.waves.contains_key(&key) {
                let picture = self.draw_waves([top, bottom], ends, style, side);
                self.waves.insert(key, picture);
            }
            match &self.waves[&key] {
                Ok(p) => Some(p.clone()),
                Err(e) => {
                    errors.push(e.clone());
                    None
                }
            }
        };
        let background = &icon.background;
        let behind = background
            .waves
            .then(|| {
                over(
                    background.top,
                    background.bottom,
                    background.ends(),
                    background.waves_style,
                )
            })
            .flatten();
        let made_of_waves = |l: &Layer| l.waves && !l.hidden && l.kind != Kind::Image;
        let layers = if icon.layers.iter().any(made_of_waves) {
            icon.layers
                .iter()
                .map(|l| {
                    // Original colors are seen through white matter.
                    let color = l.color.unwrap_or(Rgb::WHITE);
                    made_of_waves(l)
                        .then(|| over(color, color, Background::default().ends(), l.waves_style))
                        .flatten()
                })
                .collect()
        } else {
            Vec::new()
        };
        let matter = Matter {
            background: behind,
            layers,
        };
        (matter, errors)
    }

    /// Abstract Waves over a gradient of two colors between `ends`, still: the same each time.
    fn draw_waves(
        &mut self,
        [top, bottom]: [Rgb; 2],
        [from, to]: [[f32; 2]; 2],
        style: WavesStyle,
        side: u32,
    ) -> Result<Picture, String> {
        let bright = |c: Rgb| {
            let [r, g, b] = c.0.map(f32::from);
            0.2126 * r + 0.7152 * g + 0.0722 * b > 127.0
        };
        let scheme = if bright(top) || bright(bottom) {
            ColorScheme::Light
        } else {
            ColorScheme::Dark
        };
        let veka = veka::ui::views::AbstractWaves::default();
        // An icon has no control's edge: its waves fill it, as they always did.
        let tuning = veka::ui::WavesTuning {
            edge_refraction: 0.0,
            fold_light: 0.0,
            edge_light: 0.0,
            ..veka.tuning
        };
        let matter = Material::abstract_waves()
            .wave_size(veka.wave_size * style.size)
            .amplitude(veka.amplitude * style.relief)
            .highlight(veka.highlight * style.highlights)
            // The field keeps one moment, its speed times the time of the drawing (one second, below).
            .speed(style.variation * VARIATION_SECONDS)
            .chroma(Chroma::Always)
            .tuning(tuning)
            .shape(Shape::RoundedRectangle(CornerRadii::all(WAVES_POINTS * 0.22)));
        let matter = match palette(style.colors) {
            Some(palette) => matter.palette(palette),
            None => matter.spectrum(style.color.color()),
        };
        let view = Rectangle()
            .fill(
                LinearGradient::new([top.color(), bottom.color()])
                    .from(UnitPoint::new(from[0], from[1]))
                    .to(UnitPoint::new(to[0], to[1])),
            )
            .frame(WAVES_POINTS, WAVES_POINTS)
            .overlay(Text("").frame(WAVES_POINTS, WAVES_POINTS).material(matter))
            .preferred_color_scheme(Some(scheme));
        self.picture(view, WAVES_POINTS, side)
    }

    /// `view`, `points` points wide and high, drawn on `side` pixels, its moving matter one second in.
    fn picture(&mut self, view: Element, points: f32, side: u32) -> Result<Picture, String> {
        let painter = match &mut self.painter {
            Some(painter) => painter,
            none => none.insert(OffscreenRenderer::new(
                Gpu::headless().map_err(|e| format!("no graphics device to draw the icon: {e:?}"))?,
            )),
        };
        let (_, mut list) = ImageRenderer::new(view)
            .is_opaque(false)
            .proposed_size(Some(points), Some(points))
            .draw_list();
        list.waves.time = 1.0;
        let rgba = painter.render_rgba(
            &list,
            veka_render::FrameInfo {
                width: side,
                height: side,
                scale: side as f32 / points,
            },
        );
        Ok(Picture {
            width: side,
            height: side,
            rgba,
        })
    }

    fn draw(&mut self, layer: &Layer, assets: &Path, side: u32) -> Result<Picture, String> {
        match layer.kind {
            Kind::Symbol => {
                if veka::symbols::glyph(&layer.source, Variants::NONE).is_none() {
                    return Err(format!("there is no symbol named `{}`", layer.source));
                }
                self.symbol(&layer.source, layer, side)
            }
            Kind::Svg => {
                let file = asset(assets, &layer.source)?;
                let svg = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", layer.source))?;
                let mut hasher = DefaultHasher::new();
                svg.hash(&mut hasher);
                // A name of its own, apart from the symbols of the library.
                let name = format!("veka-icon.svg.{:016x}", hasher.finish());
                let symbol =
                    veka::symbols::import_svg(&name, &svg).map_err(|e| format!("{}: {e}", layer.source))?;
                veka::symbols::register(&name, symbol.glyph);
                self.symbol(&name, layer, side)
            }
            Kind::Image => {
                let file = asset(assets, &layer.source)?;
                let bytes = std::fs::read(&file).map_err(|e| format!("{}: {e}", layer.source))?;
                let image =
                    veka::graphics::Image::decode(&bytes).map_err(|e| format!("{}: {e}", layer.source))?;
                let (w, h) = (image.width, image.height);
                let scale = side as f32 / w.max(h) as f32;
                let picture = Picture {
                    width: w,
                    height: h,
                    rgba: image.pixels.to_vec(),
                };
                Ok(picture.resized(
                    (w as f32 * scale).round() as u32,
                    (h as f32 * scale).round() as u32,
                ))
            }
        }
    }

    fn symbol(&mut self, name: &str, layer: &Layer, side: u32) -> Result<Picture, String> {
        let mode = match layer.color {
            Some(_) => SymbolRenderingMode::Monochrome,
            None => SymbolRenderingMode::Multicolor,
        };
        let points = side as f32;
        let view = SystemImage(name)
            .resizable()
            .symbol_rendering_mode(mode)
            .foreground(layer.color.unwrap_or(Rgb::WHITE).color())
            .font_weight(Weight(f32::from(layer.weight)))
            .frame(points, points);
        self.picture(view, points, side)
    }
}

/// The file `name` of the assets folder. A name is a file of that folder, never a path out of it.
fn asset(assets: &Path, name: &str) -> Result<PathBuf, String> {
    let mut parts = Path::new(name).components();
    match (parts.next(), parts.next()) {
        (Some(Component::Normal(_)), None) => Ok(assets.join(name)),
        _ => Err(format!("`{name}` is not a file of the icon's assets")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Background, WavesColors, WavesStyle};

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("veka-icon-render-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn one(layer: Layer, assets: &Path) -> (Option<Picture>, Vec<String>) {
        let icon = Icon {
            layers: vec![layer],
            ..Icon::default()
        };
        let (mut pictures, errors) = Renderer::new().pictures(&icon, assets, 200);
        (pictures.remove(0), errors)
    }

    /// Drawing symbols needs a graphics device, which the Linux CI runner doesn't have: there these tests
    /// stop here, as the renderer's own do. Windows (WARP) and macOS always have one.
    fn no_gpu() -> bool {
        let none = cfg!(target_os = "linux") && Gpu::headless().is_err();
        if none {
            eprintln!("skipped: no graphics device");
        }
        none
    }

    #[test]
    fn a_symbol_is_drawn_in_its_color_in_a_box_of_its_size() {
        if no_gpu() {
            return;
        }
        let dir = folder("symbol");
        let layer = Layer {
            size: 0.5,
            color: Some(Rgb::new(255, 0, 0)),
            ..Layer::symbol("circle.fill")
        };
        let (p, errors) = one(layer, &dir);
        let p = p.unwrap();
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!((p.width, p.height), (100, 100));
        assert_eq!(p.pixel(50, 50), [255, 0, 0, 255]);
        assert_eq!(p.pixel(1, 1)[3], 0);
    }

    #[test]
    fn abstract_waves_are_drawn_over_the_colors_given() {
        if no_gpu() {
            return;
        }
        let mut icon = Icon {
            layers: vec![Layer {
                waves: true,
                ..Layer::symbol("star.fill")
            }],
            ..Icon::default()
        };
        icon.background.waves = true;
        let mut renderer = Renderer::new();
        let (matter, errors) = renderer.matter(&icon, 200);
        assert!(errors.is_empty(), "{errors:?}");
        let background = matter.background.clone().unwrap();
        assert_eq!((background.width, background.height), (200, 200));
        let reds = (20..180).map(|x| background.pixel(x, 100)[0]);
        let range = reds.clone().max().unwrap() - reds.min().unwrap();
        assert!(range > 20, "waves across a row: {range}");
        let [r, _, b, a] = background.pixel(100, 100);
        assert!(b > r && a == 255, "blue, as the background: {r} {b} {a}");
        assert_eq!(matter.layers.len(), 1);
        assert!(matter.layers[0].is_some());
        assert_eq!(
            renderer.matter(&icon, 200).0.background,
            Some(background),
            "the same each time"
        );
        // Without waves, nothing is drawn for them.
        let (none, _) = renderer.matter(&Icon::default(), 200);
        assert!(none.background.is_none() && none.layers.is_empty());
    }

    #[test]
    fn a_renderer_draws_after_others_as_a_new_one_would() {
        if no_gpu() {
            return;
        }
        let icon = |variation, symbol: &str| Icon {
            background: Background {
                waves: true,
                waves_style: WavesStyle {
                    variation,
                    ..WavesStyle::default()
                },
                ..Background::default()
            },
            layers: vec![Layer::symbol(symbol)],
        };
        let drawn = |r: &mut Renderer, icon: &Icon| {
            (
                r.pictures(icon, Path::new("."), 200).0,
                r.matter(icon, 200).0.background,
            )
        };
        let mut used = Renderer::new();
        drawn(&mut used, &icon(0.7, "bolt.fill"));
        drawn(&mut used, &icon(0.3, "heart.fill"));
        let last = icon(0.5, "star.fill");
        assert_eq!(drawn(&mut used, &last), drawn(&mut Renderer::new(), &last));
    }

    #[test]
    fn each_setting_of_the_waves_changes_them() {
        if no_gpu() {
            return;
        }
        let over_white = |waves_style| {
            let icon = Icon {
                background: Background {
                    top: Rgb::WHITE,
                    bottom: Rgb::WHITE,
                    angle: 180.0,
                    waves: true,
                    waves_style,
                },
                ..Icon::default()
            };
            let (matter, errors) = Renderer::new().matter(&icon, 200);
            assert!(errors.is_empty(), "{errors:?}");
            matter.background.unwrap()
        };
        let base = WavesStyle::default();
        let veka = over_white(base);
        let changed = [
            (
                "colors",
                WavesStyle {
                    colors: WavesColors::Sunset,
                    ..base
                },
            ),
            ("size", WavesStyle { size: 2.0, ..base }),
            ("relief", WavesStyle { relief: 2.0, ..base }),
            (
                "highlights",
                WavesStyle {
                    highlights: 0.0,
                    ..base
                },
            ),
            (
                "variation",
                WavesStyle {
                    variation: 0.5,
                    ..base
                },
            ),
        ];
        for (what, style) in changed {
            assert!(over_white(style) != veka, "{what}");
        }
        // A color of your own colors the waves.
        let red = over_white(WavesStyle {
            colors: WavesColors::Custom,
            color: Rgb::new(220, 30, 30),
            ..base
        });
        let reddest = |p: &Picture| {
            (0..200 * 200)
                .map(|i| {
                    let [r, g, b, _] = p.pixel(i % 200, i / 200);
                    i32::from(r) - i32::from(g.max(b))
                })
                .max()
                .unwrap()
        };
        assert!(reddest(&red) > 40, "{}", reddest(&red));
        assert!(reddest(&veka) < 20, "{}", reddest(&veka));
        // Two layers of one color, each with its own look.
        let sunset = Layer {
            waves: true,
            waves_style: WavesStyle {
                colors: WavesColors::Sunset,
                ..base
            },
            ..Layer::symbol("star.fill")
        };
        let icon = Icon {
            layers: vec![
                Layer {
                    waves: true,
                    ..Layer::symbol("star.fill")
                },
                sunset,
            ],
            ..Icon::default()
        };
        let (matter, _) = Renderer::new().matter(&icon, 200);
        assert!(matter.layers[0] != matter.layers[1]);
    }

    #[test]
    fn an_svg_keeps_its_colors_until_one_is_chosen() {
        if no_gpu() {
            return;
        }
        let dir = folder("svg");
        std::fs::write(
            dir.join("logo.svg"),
            r##"<svg viewBox="0 0 24 24"><rect x="2" y="2" width="20" height="20" fill="#00ff00"/></svg>"##,
        )
        .unwrap();
        let (own, errors) = one(Layer::svg("logo.svg"), &dir);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(own.unwrap().pixel(60, 60), [0, 255, 0, 255]);
        let blue = Layer {
            color: Some(Rgb::new(0, 0, 255)),
            ..Layer::svg("logo.svg")
        };
        assert_eq!(one(blue, &dir).0.unwrap().pixel(60, 60), [0, 0, 255, 255]);
    }

    #[test]
    fn an_image_fits_its_box_with_its_proportions() {
        let dir = folder("image");
        let mut file = Vec::new();
        {
            let mut png = png::Encoder::new(&mut file, 4, 2);
            png.set_color(png::ColorType::Rgba);
            png.set_depth(png::BitDepth::Eight);
            let mut w = png.write_header().unwrap();
            w.write_image_data(&[9, 99, 199, 255].repeat(8)).unwrap();
        }
        std::fs::write(dir.join("photo.png"), file).unwrap();
        let (p, errors) = one(
            Layer {
                size: 0.5,
                ..Layer::image("photo.png")
            },
            &dir,
        );
        let p = p.unwrap();
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!((p.width, p.height), (100, 50));
        assert_eq!(p.pixel(50, 25), [9, 99, 199, 255]);
    }

    #[test]
    fn what_cannot_be_drawn_is_said() {
        let dir = folder("errors");
        for (layer, expected) in [
            (Layer::symbol("no.such.symbol"), "no.such.symbol"),
            (Layer::svg("missing.svg"), "missing.svg"),
            (Layer::image("../outside.png"), "outside.png"),
        ] {
            let (p, errors) = one(layer, &dir);
            assert!(p.is_none());
            assert!(errors.len() == 1 && errors[0].contains(expected), "{errors:?}");
        }
    }
}
