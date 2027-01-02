//! The settings of the glass, and what its shader (`glass.wgsl`) makes of them.

/// The function that draws the glass.
pub const SOURCE: &str = include_str!("glass.wgsl");

/// A liquid glass (as Liquid Glass 27). Lengths are in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glass {
    /// From 0 (tinted: the background shows little) to 1 (clear), as the slider of the OS.
    pub clarity: f32,
    /// Displacement of the background at the edge.
    pub refraction: f32,
    /// Width of the curved edge.
    pub bezel: f32,
    /// Separation of the colors, from 0 to 1.
    pub aberration: f32,
    /// Highlight of the edge, from 0 to 1.
    pub highlight: f32,
    /// Drop shadow, from 0 to 1.
    pub shadow: f32,
}

/// What `veka_backdrop_effect` takes for a [`Glass`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Optics {
    /// The arguments of the shader, in pairs.
    pub args: [[f32; 2]; 5],
    pub blur: f32,
    pub reach: f32,
    pub margin: f32,
    pub tint_amount: f32,
}

impl Glass {
    /// The "Default" setting of 27: slightly tinted, readable over any background.
    pub const REGULAR: Glass = Glass {
        clarity: 0.4,
        refraction: 22.0,
        bezel: 18.0,
        aberration: 0.3,
        highlight: 0.8,
        shadow: 0.2,
    };

    /// Clearer: the background shows distinctly, only the edge bends it.
    pub const CLEAR: Glass = Glass {
        clarity: 0.9,
        ..Glass::REGULAR
    };

    /// `tinted`: a tint was chosen (otherwise that of the window background, discreet).
    pub fn optics(&self, tinted: bool) -> Optics {
        const SHADOW_RADIUS: f32 = 14.0;
        let c = self.clarity.clamp(0.0, 1.0);
        let lerp = |a: f32, b: f32| a + (b - a) * c;
        let blur = lerp(9.0, 1.5);
        let aberration = self.aberration.clamp(0.0, 1.0);
        Optics {
            args: [
                [blur, self.refraction],
                [self.bezel.max(1.0), aberration],
                [self.highlight.max(0.0), lerp(1.15, 1.35)],
                [lerp(0.25, 0.4), lerp(0.35, 0.6)],
                [self.shadow.clamp(0.0, 1.0), SHADOW_RADIUS],
            ],
            blur,
            reach: self.refraction.abs() * (1.0 + aberration),
            margin: SHADOW_RADIUS * 1.6,
            tint_amount: if tinted { lerp(0.55, 0.22) } else { lerp(0.5, 0.04) },
        }
    }
}
