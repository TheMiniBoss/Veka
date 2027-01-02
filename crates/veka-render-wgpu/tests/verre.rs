//! The `verre` example rendered offscreen: the frosted panel does blur the background, and the "Reduce
//! transparency" fallback gives a plain tint.
//!
//! `VEKA_DUMP=path` writes the raw images (`path.rgba` and `path-repli.rgba`, 1800 × 1120).

use veka::prelude::*;
use veka_render_wgpu::{FrameInfo, Gpu, render_to_rgba_with_stats};

#[path = "../../veka/examples/verre.rs"]
#[allow(dead_code)]
mod verre;

#[test]
fn verre_hors_ecran() {
    let gpu = match Gpu::headless() {
        Ok(gpu) => gpu,
        Err(e) => {
            eprintln!("pas de GPU, test ignoré : {e:?}");
            return;
        }
    };
    let scale = 2.0;
    let frame = FrameInfo {
        width: 1800,
        height: 1120,
        scale,
    };
    // The classic controls: only the glass of the example reads the background.
    let mut surface = Surface::new(component(verre::vue));
    surface.set_control_style(veka::ui::ControlStyle::Classic);
    surface.resize(Size::new(900.0, 560.0), scale);
    let list = surface.frame().clone();
    let (img, stats) = render_to_rgba_with_stats(&gpu, &list, frame);
    surface.set_reduce_transparency(true);
    let list = surface.frame().clone();
    let (repli, stats_repli) = render_to_rgba_with_stats(&gpu, &list, frame);
    if let Ok(path) = std::env::var("VEKA_DUMP") {
        std::fs::write(format!("{path}.rgba"), &img).expect("écriture");
        std::fs::write(format!("{path}-repli.rgba"), &repli).expect("écriture");
    }
    // Frosted, card, drop (glass and water), bar (a single glass for its three tabs).
    assert_eq!(stats.effects, 5, "{stats:?}");
    // Each effect reads around itself an area where text was just drawn: no sharing here.
    assert!(stats.captures <= 5, "{stats:?}");
    assert_eq!(stats_repli.captures, 0);
    // In the center of the panel (under the text, left side, outside the letters): blurred, so close to the
    // average of its neighbors 20 pixels away.
    let px = |img: &[u8], x: u32, y: u32| {
        let i = ((y * 1800 + x) * 4) as usize;
        [img[i] as i32, img[i + 1] as i32, img[i + 2] as i32]
    };
    let (cx, cy) = (2 * 120, 2 * 175);
    let c = px(&img, cx, cy);
    let n = px(&img, cx + 20, cy);
    assert!(c.iter().zip(n).all(|(a, b)| (a - b).abs() < 24), "{c:?} {n:?}");
    // The fallback is plain: two points of the panel have the same color.
    assert_eq!(px(&repli, cx, cy), px(&repli, cx + 20, cy));
}
