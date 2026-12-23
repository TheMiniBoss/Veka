//! Each layer's picture: symbols and SVG drawn by Veka's renderer, images decoded.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;

use veka::prelude::*;
use veka::symbols::Variants;
use veka::text::Weight;
use veka_render_wgpu::Gpu;

use crate::compose::Picture;
use crate::model::{Icon, Kind, Layer, Rgb};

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

/// Draws layers, keeping what it drew: moving a layer or fading it draws nothing again. The graphics
/// device is opened for the first symbol or SVG: images and the background need none.
#[derive(Default)]
pub struct Renderer {
    gpu: Option<Gpu>,
    drawn: HashMap<Key, Result<Picture, String>>,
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
        let gpu = match &mut self.gpu {
            Some(gpu) => gpu,
            none => none
                .insert(Gpu::headless().map_err(|e| format!("no graphics device to draw the icon: {e:?}"))?),
        };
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
        let (_, list) = ImageRenderer::new(view)
            .is_opaque(false)
            .proposed_size(Some(points), Some(points))
            .draw_list();
        let rgba = veka_render_wgpu::render_to_rgba(
            gpu,
            &list,
            veka_render::FrameInfo {
                width: side,
                height: side,
                scale: 1.0,
            },
        );
        Ok(Picture {
            width: side,
            height: side,
            rgba,
        })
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
