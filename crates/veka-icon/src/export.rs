//! The files an icon gives a project: a PNG for macOS and an ICO for Windows.

use std::fs;
use std::io::Cursor;

use veka_project::Project;

use crate::compose::{Picture, compose, mac_framed, mac_tile_side};
use crate::model::Icon;
use crate::render::Renderer;

/// The icon's source, in the project.
pub const ICON_FILE: &str = "Ressources/AppIcon.vkicon";
/// The SVG and image files its layers use.
pub const ASSETS_DIR: &str = "Ressources/AppIcon.assets";
/// The icon of macOS, which the project's `icone` names.
pub const PNG_FILE: &str = "Ressources/AppIcon.png";
/// The icon of Windows.
pub const ICO_FILE: &str = "Ressources/AppIcon.ico";
/// The sizes a Windows icon holds, in pixels.
pub const ICO_SIZES: [u32; 7] = [16, 24, 32, 48, 64, 128, 256];

/// The PNG text chunk that says who wrote a file.
const MARK: (&str, &str) = ("Software", "Veka Icon Creator");

/// `picture` as a PNG that says Icon Creator wrote it.
pub fn png_file(picture: &Picture) -> Vec<u8> {
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, picture.width, picture.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .add_text_chunk(MARK.0.into(), MARK.1.into())
        .and_then(|()| encoder.write_header()?.write_image_data(&picture.rgba))
        .expect("a picture's pixels fill its size, and memory takes them");
    file
}

/// An ICO of `pictures` (256 pixels at most each), each stored as a PNG.
pub fn ico(pictures: &[Picture]) -> Vec<u8> {
    let count = pictures.len() as u16;
    let mut header = [0u16, 1, count]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect::<Vec<u8>>();
    let mut data = Vec::new();
    let mut at = 6 + 16 * pictures.len() as u32;
    for p in pictures {
        let png = png_file(p);
        // Width and height on a byte (0 stands for 256), no palette, one plane, 32 bits.
        header.extend([p.width as u8, p.height as u8, 0, 0, 1, 0, 32, 0]);
        header.extend((png.len() as u32).to_le_bytes());
        header.extend(at.to_le_bytes());
        at += png.len() as u32;
        data.extend(png);
    }
    header.extend(data);
    header
}

/// Whether Icon Creator wrote `file`, a PNG or an ICO of PNGs.
fn is_ours(file: &[u8]) -> bool {
    let png = match file {
        // The first picture of an ICO.
        [0, 0, 1, 0, ..] => file
            .get(18..22)
            .and_then(|at| file.get(u32::from_le_bytes(at.try_into().ok()?) as usize..)),
        _ => Some(file),
    };
    png.and_then(|png| png::Decoder::new(Cursor::new(png)).read_info().ok())
        .is_some_and(|reader| {
            reader
                .info()
                .uncompressed_latin1_text
                .iter()
                .any(|t| t.keyword == MARK.0 && t.text == MARK.1)
        })
}

/// What writing the icons would replace that Icon Creator didn't write, to ask before.
pub fn replaced(project: &Project) -> Option<String> {
    if let Some(icon) = &project.manifest.icone
        && icon != PNG_FILE
    {
        return Some(icon.clone());
    }
    [PNG_FILE, ICO_FILE]
        .into_iter()
        .find(|f| fs::read(project.resolve(f)).is_ok_and(|bytes| !is_ours(&bytes)))
        .map(str::to_owned)
}

/// Writes the icon's source, its PNG and its ICO into the project, and makes the PNG the project's icon.
/// Nothing is written when a layer cannot be drawn.
pub fn write_icons(project: &mut Project, icon: &Icon, renderer: &mut Renderer) -> Result<(), String> {
    let assets = project.resolve(ASSETS_DIR);
    let mut draw = |side: u32| {
        let (pictures, mut errors) = renderer.pictures(icon, &assets, side);
        let (matter, more) = renderer.matter(icon, side);
        errors.extend(more);
        if errors.is_empty() {
            Ok((pictures, matter))
        } else {
            Err(errors.join("\n"))
        }
    };
    let (pictures, matter) = draw(mac_tile_side(1024))?;
    let mac = mac_framed(icon, &pictures, &matter, 1024);
    let (pictures, matter) = draw(256)?;
    let largest = compose(icon, &pictures, &matter, 256);
    let windows: Vec<Picture> = ICO_SIZES.iter().map(|&s| largest.resized(s, s)).collect();
    icon.save(&project.resolve(ICON_FILE))?;
    for (file, bytes) in [(PNG_FILE, png_file(&mac)), (ICO_FILE, ico(&windows))] {
        let path = project.resolve(file);
        fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    project.manifest.icone = Some(PNG_FILE.to_owned());
    project
        .save()
        .map_err(|e| format!("{}: {e:?}", project.manifest_path().display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Layer;
    use veka_project::Layout;

    fn project(name: &str) -> Project {
        let dir = std::env::temp_dir().join(format!("veka-icon-export-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Project::create(&dir, "Meteo", Layout::Folder).unwrap()
    }

    #[test]
    fn an_ico_holds_a_png_for_each_size() {
        let pictures: Vec<Picture> = [16u32, 256]
            .iter()
            .map(|&s| Picture {
                width: s,
                height: s,
                rgba: vec![255; (s * s * 4) as usize],
            })
            .collect();
        let file = ico(&pictures);
        assert_eq!(&file[..6], [0, 0, 1, 0, 2, 0]);
        // The first entry: its size, 32 bits, then the length and place of its data.
        assert_eq!((file[6], file[7]), (16, 16));
        assert_eq!((file[22], file[23]), (0, 0), "0 stands for 256");
        let length = u32::from_le_bytes(file[14..18].try_into().unwrap()) as usize;
        let at = u32::from_le_bytes(file[18..22].try_into().unwrap()) as usize;
        assert_eq!(at, 6 + 2 * 16);
        let first = veka::graphics::Image::decode(&file[at..at + length]).unwrap();
        assert_eq!((first.width, first.height), (16, 16));
    }

    #[test]
    fn the_project_gets_its_icons() {
        let mut p = project("write");
        assert_eq!(replaced(&p), None);
        // An image layer needs no graphics device: the files are checked everywhere.
        let assets = p.resolve(ASSETS_DIR);
        std::fs::create_dir_all(&assets).unwrap();
        std::fs::write(assets.join("dot.png"), png_of(&[0, 255, 0, 255], 4)).unwrap();
        let icon = Icon {
            layers: vec![Layer::image("dot.png")],
            ..Icon::default()
        };
        write_icons(&mut p, &icon, &mut Renderer::new()).unwrap();
        let png = std::fs::read(p.resolve("Ressources/AppIcon.png")).unwrap();
        let png = veka::graphics::Image::decode(&png).unwrap();
        assert_eq!((png.width, png.height), (1024, 1024));
        assert_eq!(png.pixels[3], 0, "the margin of macOS");
        let ico = std::fs::read(p.resolve("Ressources/AppIcon.ico")).unwrap();
        assert_eq!(ico[4], 7);
        // Saved in the manifest; writing again replaces only what Icon Creator wrote.
        assert_eq!(
            Project::open(p.root()).unwrap().manifest.icone.as_deref(),
            Some("Ressources/AppIcon.png")
        );
        assert_eq!(replaced(&p), None);
    }

    #[test]
    fn an_icon_of_someone_else_is_told_about() {
        let mut p = project("other");
        std::fs::write(p.resolve("Ressources/AppIcon.png"), png_of(&[1, 2, 3, 255], 1)).unwrap();
        assert!(replaced(&p).unwrap().contains("AppIcon.png"));
        std::fs::remove_file(p.resolve("Ressources/AppIcon.png")).unwrap();
        p.manifest.icone = Some("Ressources/Logo.png".into());
        assert!(replaced(&p).unwrap().contains("Ressources/Logo.png"));
    }

    #[test]
    fn a_layer_that_cannot_be_drawn_writes_nothing() {
        let mut p = project("broken");
        let broken = Icon {
            layers: vec![Layer::symbol("no.such.symbol")],
            ..Icon::default()
        };
        let e = write_icons(&mut p, &broken, &mut Renderer::new()).unwrap_err();
        assert!(e.contains("no.such.symbol"), "{e}");
        assert!(!p.resolve("Ressources/AppIcon.png").exists());
        assert_eq!(p.manifest.icone, None);
    }

    /// A PNG without the mark of Icon Creator.
    fn png_of(pixel: &[u8], side: u32) -> Vec<u8> {
        let mut file = Vec::new();
        {
            let mut png = png::Encoder::new(&mut file, side, side);
            png.set_color(png::ColorType::Rgba);
            png.set_depth(png::BitDepth::Eight);
            png.write_header()
                .unwrap()
                .write_image_data(&pixel.repeat((side * side) as usize))
                .unwrap();
        }
        file
    }
}
