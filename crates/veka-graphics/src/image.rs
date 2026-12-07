//! Les images : des pixels décodés (PNG, JPEG) que la liste de dessin pose dans un rectangle.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// Une image décodée : pixels RGBA 8 bits, alpha non prémultiplié (sRGB), ligne après ligne.
///
/// Elle se clone sans copier les pixels. Chaque image a un `id` : le renderer garde la texture d'une
/// image tant qu'il la revoit.
#[derive(Clone)]
pub struct Image {
    pub id: u64,
    pub width: u32,
    pub height: u32,
    pub pixels: Arc<[u8]>,
    /// A texture the host owns (host mode): no pixels here, the renderer gets the texture by `id`
    /// (`Painter::set_texture`). Nothing is drawn while the renderer does not know it.
    pub external: bool,
}

impl std::fmt::Debug for Image {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Image#{}({}×{})", self.id, self.width, self.height)
    }
}

impl PartialEq for Image {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

impl Image {
    /// Une image à partir de pixels RGBA (4 octets par pixel, `width × height` pixels).
    pub fn from_rgba(width: u32, height: u32, pixels: Vec<u8>) -> Result<Image, String> {
        let expected = (width as usize)
            .checked_mul(height as usize)
            .and_then(|n| n.checked_mul(4))
            .ok_or("image trop grande")?;
        if width == 0 || height == 0 {
            return Err("image vide".into());
        }
        if pixels.len() != expected {
            return Err(format!(
                "{} octets pour une image {width}×{height} (attendu : {expected})",
                pixels.len()
            ));
        }
        Ok(Image {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            width,
            height,
            pixels: pixels.into(),
            external: false,
        })
    }

    /// Décode un PNG ou un JPEG (reconnus à leur début, pas à une extension).
    pub fn decode(bytes: &[u8]) -> Result<Image, String> {
        if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
            decode_png(bytes)
        } else if bytes.starts_with(&[0xFF, 0xD8]) {
            decode_jpeg(bytes)
        } else {
            Err("format d'image inconnu (PNG et JPEG seulement)".into())
        }
    }

    /// A texture of the host, `width` × `height` pixels, known to the renderer by the returned `id`.
    pub fn external(width: u32, height: u32) -> Image {
        Image {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            width: width.max(1),
            height: height.max(1),
            pixels: Arc::from(Vec::new()),
            external: true,
        }
    }

    /// Le rapport largeur / hauteur.
    pub fn aspect(&self) -> f32 {
        self.width as f32 / self.height as f32
    }
}

fn decode_png(bytes: &[u8]) -> Result<Image, String> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    // Tout en 8 bits : palettes dépliées, 16 bits réduits, gris étendus.
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|e| format!("PNG : {e}"))?;
    let mut buf = vec![0; reader.output_buffer_size().ok_or("PNG : image trop grande")?];
    let info = reader.next_frame(&mut buf).map_err(|e| format!("PNG : {e}"))?;
    let data = &buf[..info.buffer_size()];
    let rgba: Vec<u8> = match info.color_type {
        png::ColorType::Rgba => data.to_vec(),
        png::ColorType::Rgb => data
            .chunks_exact(3)
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        png::ColorType::GrayscaleAlpha => data
            .chunks_exact(2)
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        png::ColorType::Grayscale => data.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return Err("PNG : palette non dépliée".into()),
    };
    Image::from_rgba(info.width, info.height, rgba)
}

fn decode_jpeg(bytes: &[u8]) -> Result<Image, String> {
    use zune_jpeg::JpegDecoder;
    use zune_jpeg::zune_core::colorspace::ColorSpace;
    use zune_jpeg::zune_core::options::DecoderOptions;
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA);
    let mut decoder = JpegDecoder::new_with_options(bytes, options);
    let pixels = decoder.decode().map_err(|e| format!("JPEG : {e:?}"))?;
    let info = decoder.info().ok_or("JPEG : pas d'en-tête")?;
    Image::from_rgba(u32::from(info.width), u32::from(info.height), pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgba_verifie_la_taille() {
        assert!(Image::from_rgba(2, 2, vec![0; 16]).is_ok());
        assert!(Image::from_rgba(2, 2, vec![0; 15]).is_err());
        assert!(Image::from_rgba(0, 2, vec![]).is_err());
    }

    #[test]
    fn png_se_decode() {
        // Un PNG 2×1 : un pixel rouge, un pixel vert à moitié transparent.
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, 2, 1);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut w = enc.write_header().unwrap();
            w.write_image_data(&[255, 0, 0, 255, 0, 255, 0, 128]).unwrap();
        }
        let img = Image::decode(&out).unwrap();
        assert_eq!((img.width, img.height), (2, 1));
        assert_eq!(&*img.pixels, &[255, 0, 0, 255, 0, 255, 0, 128]);
    }

    #[test]
    fn un_format_inconnu_est_refuse() {
        assert!(Image::decode(b"GIF89a").unwrap_err().contains("inconnu"));
    }
}
