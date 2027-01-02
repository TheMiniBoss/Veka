//! Measure of the time per frame of the animated `.vk` examples, without the GPU (evaluation, layout, draw
//! list).
//!
//! `cargo test -p veka --release --test measure -- --ignored --nocapture` (or without `--release` for debug).
//! The CI prints it without a threshold: its machines vary too much to judge.

use veka::lang::Program;
use veka::prelude::*;

/// Average time of a frame (ms) over `n` frames at 60 frames/s, after 10 warm-up frames.
fn measure(nom: &str, source: &str, vue: &str, taille: Size, n: u32) -> f64 {
    let p = Program::new(source);
    assert!(p.errors().is_empty(), "{nom} : {:?}", p.errors());
    let mut s = Surface::new(p.view(vue));
    s.resize(taille, 1.0);
    let at = |i: u32| veka::foundation::Instant::from_nanos(((1.0 + f64::from(i) / 60.0) * 1e9) as u64);
    for i in 0..10 {
        s.frame_at(at(i));
    }
    let t0 = std::time::Instant::now();
    for i in 10..10 + n {
        s.frame_at(at(i));
    }
    let ms = t0.elapsed().as_secs_f64() * 1e3 / f64::from(n);
    let profil = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    eprintln!(
        "mesure {profil} : {nom:<8} {ms:6.2} ms par image ({} commandes)",
        s.draw_list().commands.len()
    );
    ms
}

#[test]
#[ignore = "mesure : à lancer avec --ignored --nocapture"]
fn time_per_frame() {
    let n = std::env::var("VEKA_MESURE_IMAGES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(120);
    let grand = Size::new(720.0, 480.0);
    measure(
        "fireworks",
        include_str!("../examples/vk/fireworks.vk"),
        "Fireworks",
        grand,
        n,
    );
    measure(
        "anima",
        include_str!("../examples/vk/anima.vk"),
        "Anima",
        Size::new(820.0, 560.0),
        n,
    );
    measure(
        "abstract_waves",
        include_str!("../examples/vk/abstract_waves.vk"),
        "AbstractWaves",
        Size::new(760.0, 565.0),
        n,
    );
}
