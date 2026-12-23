//! Atlas de glyphes : rastérisés par swash, rangés en étagères. Une texture R8 pour la couverture, teintée
//! par la couleur du texte, et une texture RGBA pour les glyphes en couleur (les emoji).

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

use swash::scale::image::Content;
use swash::scale::{Render, ScaleContext, Source, StrikeWith};
use swash::zeno::{Format, Vector};

/// Clé d'un glyphe rastérisé.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct GlyphKey {
    pub font: u64,
    pub index: u32,
    pub glyph: u32,
    /// Taille en pixels × 4.
    pub size_q: u32,
    /// Décalage horizontal sous le pixel, en quarts.
    pub subpx: u8,
    /// The instance of a variable font ([`GlyphKey::variation_of`]).
    pub variation: u64,
}

impl GlyphKey {
    /// What tells the instances of a variable font apart (0 for the others).
    pub fn variation_of(coords: &[i16]) -> u64 {
        if coords.is_empty() {
            return 0;
        }
        let mut hasher = DefaultHasher::new();
        coords.hash(&mut hasher);
        hasher.finish()
    }
}

/// Où est un glyphe dans l'atlas, et comment le placer.
#[derive(Clone, Copy, Debug)]
pub(crate) struct GlyphEntry {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub left: i32,
    pub top: i32,
    /// In the color texture, with its own colors.
    pub color: bool,
}

/// One texture of the atlas and its shelves.
pub(crate) struct Page {
    pub size: u32,
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    /// Changes with the texture: a bind group made for another one is stale.
    pub generation: u64,
    shelf_x: u32,
    shelf_y: u32,
    shelf_h: u32,
}

pub(crate) struct Atlas {
    /// Coverage, one byte per pixel.
    pub mask: Page,
    /// Color glyphs (straight alpha, sRGB), made for the first one.
    pub color: Option<Page>,
    entries: HashMap<GlyphKey, Option<GlyphEntry>>,
    scaler: ScaleContext,
    generations: u64,
}

/// L'atlas est plein : il a été agrandi et vidé, l'image doit refaire ses glyphes.
pub(crate) struct Full;

const PAD: u32 = 1;
/// The first size of the color texture: four bytes per pixel, and few emoji on a screen.
const COLOR_SIZE: u32 = 512;

impl Page {
    fn new(device: &wgpu::Device, size: u32, format: wgpu::TextureFormat, generation: u64) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("veka atlas de glyphes"),
            size: wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Self {
            size,
            texture,
            view,
            generation,
            shelf_x: 0,
            shelf_y: 0,
            shelf_h: 0,
        }
    }

    fn allocate(&mut self, w: u32, h: u32) -> Option<(u32, u32)> {
        if w + PAD > self.size || h + PAD > self.size {
            return None;
        }
        if self.shelf_x + w + PAD > self.size {
            self.shelf_y += self.shelf_h;
            self.shelf_x = 0;
            self.shelf_h = 0;
        }
        if self.shelf_y + h + PAD > self.size {
            return None;
        }
        let pos = (self.shelf_x, self.shelf_y);
        self.shelf_x += w + PAD;
        self.shelf_h = self.shelf_h.max(h + PAD);
        Some(pos)
    }

    fn clear(&mut self) {
        (self.shelf_x, self.shelf_y, self.shelf_h) = (0, 0, 0);
    }
}

impl Atlas {
    pub fn new(device: &wgpu::Device, size: u32) -> Self {
        Self {
            mask: Page::new(device, size, wgpu::TextureFormat::R8Unorm, 0),
            color: None,
            entries: HashMap::new(),
            scaler: ScaleContext::new(),
            generations: 0,
        }
    }

    /// Le glyphe (rastérisé au besoin), ou `None` s'il n'a pas de pixels (espace).
    pub fn get(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        key: GlyphKey,
        data: &[u8],
        coords: &[i16],
    ) -> Result<Option<GlyphEntry>, Full> {
        if let Some(e) = self.entries.get(&key) {
            return Ok(*e);
        }
        let Some(font) = swash::FontRef::from_index(data, key.index as usize) else {
            self.entries.insert(key, None);
            return Ok(None);
        };
        let mut scaler = self
            .scaler
            .builder(font)
            .size(key.size_q as f32 / 4.0)
            .hint(false)
            .normalized_coords(coords)
            .build();
        let image = Render::new(&[
            Source::ColorOutline(0),
            Source::ColorBitmap(StrikeWith::BestFit),
            Source::Outline,
        ])
        .format(Format::Alpha)
        .offset(Vector::new(key.subpx as f32 / 4.0, 0.0))
        .render(&mut scaler, key.glyph as u16);
        let Some(mut image) = image.filter(|i| i.placement.width > 0 && i.placement.height > 0) else {
            self.entries.insert(key, None);
            return Ok(None);
        };
        let color = image.content == Content::Color;
        // Layers of outlines come out premultiplied, bitmaps do not: the texture holds straight alpha.
        if color && matches!(image.source, Source::ColorOutline(_)) {
            unpremultiply(&mut image.data);
        }
        let (w, h) = (image.placement.width, image.placement.height);
        let generations = &mut self.generations;
        let page = if color {
            self.color.get_or_insert_with(|| {
                *generations += 1;
                Page::new(
                    device,
                    COLOR_SIZE,
                    wgpu::TextureFormat::Rgba8UnormSrgb,
                    *generations,
                )
            })
        } else {
            &mut self.mask
        };
        let Some((x, y)) = page.allocate(w, h) else {
            self.grow(device, color);
            return Err(Full);
        };
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &page.texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            &image.data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(if color { w * 4 } else { w }),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        let e = GlyphEntry {
            x,
            y,
            width: w,
            height: h,
            left: image.placement.left,
            top: image.placement.top,
            color,
        };
        self.entries.insert(key, Some(e));
        Ok(Some(e))
    }

    /// Double la taille de la texture pleine (dans la limite du GPU) et vide l'atlas.
    fn grow(&mut self, device: &wgpu::Device, color: bool) {
        let max = device.limits().max_texture_dimension_2d;
        self.generations += 1;
        let page = match (color, &mut self.color) {
            (true, Some(page)) => page,
            _ => &mut self.mask,
        };
        let format = page.texture.format();
        *page = Page::new(device, (page.size * 2).min(max), format, self.generations);
        self.mask.clear();
        if let Some(page) = &mut self.color {
            page.clear();
        }
        self.entries.clear();
    }
}

fn unpremultiply(rgba: &mut [u8]) {
    for p in rgba.chunks_exact_mut(4) {
        let a = u32::from(p[3]);
        if a > 0 && a < 255 {
            for c in &mut p[..3] {
                *c = (u32::from(*c) * 255 / a).min(255) as u8;
            }
        }
    }
}
