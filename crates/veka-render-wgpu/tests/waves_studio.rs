//! The Abstract Waves Studio (`crates/veka/examples/abstract_waves_studio`): its JSON (the Flow studio's
//! format) and its window.

#[path = "../../veka/examples/abstract_waves_studio/settings.rs"]
#[allow(dead_code)]
mod settings;
#[path = "../../veka/examples/abstract_waves_studio/studio.rs"]
#[allow(dead_code)]
mod studio;

use settings::Settings;
use veka::prelude::*;
use veka::ui::WavesTuning;

/// A JSON from the Flow studio (other values than the defaults).
const FLOW: &str = r##"{
  "material": {
    "amplitude": 150, "bend": 1, "bezelHeight": 8.9, "bezelWidth": 5.8, "clarity": 0, "damping": 21,
    "dispersion": 1.9, "fiberFrequency": 3.5, "fiberHeight": 0.79, "foldHeight": 4, "frequency": 1,
    "fusion": 18, "lens": 2, "pressure": 1, "pulse": 1, "pulseDecay": 4.9, "pulseSpeed": 175,
    "pulseWidth": 12, "reflection": 1, "reflectionOffset": 29, "refraction": 65, "rim": 1, "shadow": 0.13,
    "shininess": 29, "specular": 1, "stiffness": 170, "tint": 3, "veil": 0.1, "waveSpeed": 1
  },
  "spectrum": { "colors": ["#2dded1", "#30a6fa", "#756bff"], "activation": "always" },
  "render": { "motion": true, "multilayerRefraction": true, "quality": "high" },
  "preview": { "theme": "color" }
}"##;

#[test]
fn the_defaults_are_the_prototype() {
    let s = Settings::default();
    assert_eq!(s.tuning(), WavesTuning::default());
    let w = s.waves(1.0);
    assert_eq!(w.amplitude, 0.65);
    assert_eq!(w.refraction, 26.0);
    assert_eq!(s.get("fusion"), 18.0);
}

#[test]
fn reads_and_writes_the_flow_json() {
    let mut s = Settings::default();
    s.apply_json(FLOW).unwrap();
    assert_eq!(s.get("amplitude"), 150.0);
    assert_eq!(s.get("refraction"), 65.0);
    assert_eq!(s.tuning().bezel_height, 8.9);
    assert_eq!(s.tuning().pulse_width, 12.0);
    assert_eq!(s.tuning().tint, 3.0);
    assert_eq!(s.colors[0], "#2dded1");
    assert_eq!(s.theme, "color");
    assert_eq!(s.waves(1.0).amplitude, 1.5);
    // Every key of the Flow studio is known, and written back.
    let flow: serde_json::Value = serde_json::from_str(FLOW).unwrap();
    let back: serde_json::Value = serde_json::from_str(&s.to_json()).unwrap();
    for k in flow["material"].as_object().unwrap().keys() {
        assert_eq!(flow["material"][k], back["material"][k], "{k}");
    }
    assert_eq!(flow["spectrum"], back["spectrum"]);
    assert_eq!(flow["render"], back["render"]);
    assert_eq!(flow["preview"], back["preview"]);
    // A round trip keeps everything.
    let mut again = Settings::default();
    again.apply_json(&s.to_json()).unwrap();
    assert_eq!(again, s);
    // Partial JSON: only what it has.
    let mut p = Settings::default();
    p.apply_json(r#"{"material": {"veil": 0.3}}"#).unwrap();
    assert_eq!(p.get("veil"), 0.3);
    assert_eq!(p.get("refraction"), 26.0);
    // Errors.
    assert!(Settings::default().apply_json("nope").is_err());
    assert!(
        Settings::default()
            .apply_json(r#"{"spectrum": {"colors": ["red"]}}"#)
            .is_err()
    );
}

#[test]
fn the_studio_draws_its_preview_and_inspector() {
    let mut s = Surface::new(veka::ui::component(studio::studio));
    s.resize(Size::new(1240.0, 840.0), 1.0);
    let list = s.frame().clone();
    let materials = list
        .commands
        .iter()
        .filter(|c| {
            matches!(
                c,
                veka::graphics::DrawCommand::Backdrop {
                    effect: veka::graphics::BackdropEffect::Material(_),
                    ..
                }
            )
        })
        .count();
    // The bell, the active item, the panel fused with its orb, the slider's track and thumb.
    assert_eq!(materials, 5);
    let texts = s.texts();
    for t in [
        "Copy",
        "Paste",
        "Reset V6.0",
        "Spectral Continuum",
        "Design system",
        "Activation",
        "refraction",
        "pulseDecay",
        "bezelHeight",
    ] {
        assert!(texts.iter().any(|x| x == t), "{t}: {texts:?}");
    }
    // Rendered on the GPU, when there is one.
    if let Ok(gpu) = veka_render_wgpu::Gpu::headless() {
        let frame = veka_render_wgpu::FrameInfo {
            width: 1240,
            height: 840,
            scale: 1.0,
        };
        let (img, stats) = veka_render_wgpu::render_to_rgba_with_stats(&gpu, &list, frame);
        assert_eq!(stats.effects, 5);
        if let Ok(dir) = std::env::var("VEKA_DUMP_DIR") {
            std::fs::write(format!("{dir}/studio.rgba"), &img).unwrap();
        }
    }
}
