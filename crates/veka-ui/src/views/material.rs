//! Veka Material System: graphic materials placed behind a view (`.material`, `.material_group`).
//!
//! A material reads what is drawn behind the view and transforms it with its own shader. The list of
//! materials is closed ([`Material`]); each one shares capture, shapes, fusion and groups with the glass.

use veka_colora::{Paint, Token};
use veka_foundation::{Color, ColorScheme, Rect};
use veka_graphics::{
    AbstractWavesMaterial, BackdropEffect, DrawCommand, MAX_GLASS_SHAPES, MaterialEffect, MaterialKind, Shape,
};

use crate::element::Element;
use crate::env::{BackdropQuality, Environment};
use crate::primitive::{PaintCx, Primitive};

/// A material of the Veka Material System.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Material {
    /// A translucent, refractive, undulating matter (reference: the Flow 6.0 prototype).
    AbstractWaves(AbstractWaves),
}

impl Material {
    /// Abstract Waves with the prototype's settings.
    pub fn abstract_waves() -> AbstractWaves {
        AbstractWaves::default()
    }

    fn shape(&self) -> Shape {
        match self {
            Material::AbstractWaves(w) => w
                .shape
                .unwrap_or(Shape::RoundedRectangle(veka_graphics::CornerRadii::all(16.0))),
        }
    }

    /// The renderer's settings, colors resolved in `env`.
    fn effect(&self, env: &Environment) -> MaterialEffect {
        let low = env.backdrop_quality == BackdropQuality::Low;
        match self {
            Material::AbstractWaves(w) => {
                let mut e = MaterialEffect::new(MaterialKind::AbstractWaves(w.settings(env)));
                e.low_quality = low;
                e
            }
        }
    }

    /// Without transparency: a solid tone.
    fn fallback(&self, env: &Environment) -> Color {
        let base = env.resolve(&Paint::from(Token::WindowBackground)).average();
        match self {
            Material::AbstractWaves(_) => base.mix(AbstractWavesMaterial::ORIGINAL[1], 0.12),
        }
    }

    /// The field moves: the host must draw new frames.
    fn animates(&self, env: &Environment) -> bool {
        match self {
            Material::AbstractWaves(w) => w.speed > 0.0 && !env.reduces_motion(),
        }
    }

    fn animatable(&self) -> veka_anima::AnimatableData {
        let mut d = veka_anima::AnimatableData::new();
        match self {
            Material::AbstractWaves(w) => {
                d.push(w.amplitude)
                    .push(w.wave_size)
                    .push(w.speed)
                    .push(w.intensity)
                    .push(w.refraction)
                    .push(w.dispersion)
                    .push(w.highlight)
                    .push(w.magnification)
                    .push(w.blur)
                    .push(w.opacity);
            }
        }
        d
    }

    fn with_animatable(&self, data: &veka_anima::AnimatableData) -> Material {
        let mut r = data.reader();
        match self {
            Material::AbstractWaves(w) => Material::AbstractWaves(AbstractWaves {
                amplitude: r.f32(),
                wave_size: r.f32(),
                speed: r.f32(),
                intensity: r.f32(),
                refraction: r.f32(),
                dispersion: r.f32(),
                highlight: r.f32(),
                magnification: r.f32(),
                blur: r.f32(),
                opacity: r.f32(),
                ..w.clone()
            }),
        }
    }
}

impl From<AbstractWaves> for Material {
    fn from(w: AbstractWaves) -> Self {
        Material::AbstractWaves(w)
    }
}

/// Abstract Waves: a translucent matter whose continuous wave field bends, colors and lights what is
/// behind it. The field is shared by the whole window: waves flow from one surface to the next.
#[derive(Clone, Debug, PartialEq)]
pub struct AbstractWaves {
    /// Height of the waves, from 0 to 1.
    pub amplitude: f32,
    /// Size of the waves, in points.
    pub wave_size: f32,
    /// Speed of the field: 1 normal, 0 frozen.
    pub speed: f32,
    /// Relief of this surface (1: the prototype's panel; small controls use less).
    pub intensity: f32,
    /// Displacement of the background by the relief.
    pub refraction: f32,
    /// Separation of colors by the relief.
    pub dispersion: f32,
    /// Specular highlights and rim, from 0 to 1.
    pub highlight: f32,
    /// Magnifying lens, from 0 to 1 (a slider thumb).
    pub magnification: f32,
    /// Slight blur of what is seen through, in points.
    pub blur: f32,
    /// Opacity of the matter, from 0 to 1.
    pub opacity: f32,
    /// Shape (otherwise a rounded rectangle of 16 points).
    pub shape: Option<Shape>,
}

impl Default for AbstractWaves {
    fn default() -> Self {
        let m = AbstractWavesMaterial::default();
        Self {
            amplitude: m.amplitude,
            wave_size: m.wave_size,
            speed: m.speed,
            intensity: m.intensity,
            refraction: m.refraction,
            dispersion: m.dispersion,
            highlight: m.highlight,
            magnification: m.magnification,
            blur: m.blur,
            opacity: 1.0,
            shape: None,
        }
    }
}

macro_rules! setters {
    ($($name:ident),*) => {
        $(
            pub fn $name(self, $name: f32) -> Self {
                Self { $name, ..self }
            }
        )*
    };
}

impl AbstractWaves {
    setters!(
        amplitude,
        wave_size,
        speed,
        intensity,
        refraction,
        dispersion,
        highlight,
        magnification,
        blur,
        opacity
    );

    pub fn shape(self, shape: Shape) -> Self {
        Self {
            shape: Some(shape),
            ..self
        }
    }

    fn settings(&self, env: &Environment) -> AbstractWavesMaterial {
        AbstractWavesMaterial {
            amplitude: self.amplitude.max(0.0),
            wave_size: self.wave_size.max(1.0),
            speed: if env.reduces_motion() { 0.0 } else { self.speed },
            intensity: self.intensity.max(0.0),
            refraction: self.refraction,
            dispersion: self.dispersion.max(0.0),
            highlight: self.highlight.max(0.0),
            magnification: self.magnification.clamp(0.0, 1.0),
            blur: self.blur.max(0.0),
            light: if env.color_scheme == ColorScheme::Light {
                1.0
            } else {
                0.0
            },
            ..AbstractWavesMaterial::default()
        }
    }
}

fn no_transparency(env: &Environment) -> bool {
    env.reduce_transparency || env.backdrop_quality == BackdropQuality::Off
}

/// A material behind the view (`.material`). In a group (`material_group`, `glass_group`), it gives its
/// shape to the group.
#[derive(Clone, Debug, PartialEq)]
pub struct MaterialPrim {
    pub material: Material,
}

fn opacity(m: &Material) -> f32 {
    match m {
        Material::AbstractWaves(w) => w.opacity.clamp(0.0, 1.0),
    }
}

/// Draws `effect` at the given opacity (a layer when below 1).
fn push_with_opacity(cx: &mut PaintCx<'_>, opacity: f32, command: DrawCommand) {
    if opacity < 1.0 {
        cx.list().push(DrawCommand::PushLayer { opacity });
        cx.list().push(command);
        cx.list().push(DrawCommand::PopLayer);
    } else {
        cx.list().push(command);
    }
}

impl Primitive for MaterialPrim {
    fn name(&self) -> &'static str {
        "material"
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        let env: &Environment = cx.env();
        let shape = self.material.shape();
        let alpha = opacity(&self.material);
        if env.in_glass_group {
            // The group takes the shape.
            cx.list().backdrop(shape, rect, BackdropEffect::GlassMember);
        } else if no_transparency(env) {
            let fill = self.material.fallback(env).opacity(alpha);
            cx.list().fill(shape, rect, fill);
        } else if alpha > 0.0 {
            let animates = self.material.animates(env);
            let effect = self.material.effect(env);
            push_with_opacity(
                cx,
                alpha,
                DrawCommand::Backdrop {
                    shape,
                    rect,
                    effect: BackdropEffect::Material(Box::new(effect)),
                },
            );
            cx.list().waves.animated |= animates;
        }
        cx.paint_children();
    }

    fn animatable(&self, _env: &Environment) -> Option<veka_anima::AnimatableData> {
        Some(self.material.animatable())
    }

    fn with_animatable(
        &self,
        _env: &Environment,
        data: &veka_anima::AnimatableData,
    ) -> Option<std::rc::Rc<dyn Primitive>> {
        Some(std::rc::Rc::new(MaterialPrim {
            material: self.material.with_animatable(data),
        }))
    }
}

/// One material for every `.material()` (and `.glass()`) of the subtree: their shapes fuse like drops
/// when they come closer than `smoothness` points, with one continuous matter (`.material_group`).
#[derive(Clone, Debug, PartialEq)]
pub struct MaterialGroup {
    pub smoothness: f32,
    pub material: Material,
}

impl Primitive for MaterialGroup {
    fn name(&self) -> &'static str {
        "materialGroup"
    }

    fn update_env(&self, env: &mut Environment) -> bool {
        let changed = !env.in_glass_group;
        env.in_glass_group = true;
        changed
    }

    fn paint(&self, cx: &mut PaintCx<'_>, _rect: Rect) {
        let start = cx.list().commands.len();
        cx.paint_children();
        let env: &Environment = cx.env();
        let alpha = opacity(&self.material);
        let flat = no_transparency(env);
        let fill = self.material.fallback(env).opacity(alpha);
        let animates = self.material.animates(env);
        let mut effect = self.material.effect(env);
        let shapes = super::effects::collect_members(cx.list(), start);
        if shapes.is_empty() {
            return;
        }
        if flat {
            let list = cx.list();
            for (i, s) in shapes.into_iter().enumerate() {
                list.commands.insert(
                    start + i,
                    DrawCommand::FillShape {
                        shape: s.shape,
                        rect: s.rect,
                        paint: fill.into(),
                    },
                );
            }
            return;
        }
        let n = shapes.len().min(MAX_GLASS_SHAPES);
        let mut bounds = shapes[0].rect;
        for (i, s) in shapes.iter().take(n).enumerate() {
            effect.shapes[i] = *s;
            bounds = bounds.union(&s.rect);
        }
        effect.count = n as u8;
        effect.smoothness = self.smoothness.max(0.0);
        let command = DrawCommand::Backdrop {
            shape: Shape::Rectangle,
            rect: bounds,
            effect: BackdropEffect::Material(Box::new(effect)),
        };
        let list = cx.list();
        if alpha < 1.0 {
            list.commands.splice(
                start..start,
                [
                    DrawCommand::PushLayer { opacity: alpha },
                    command,
                    DrawCommand::PopLayer,
                ],
            );
        } else {
            list.commands.insert(start, command);
        }
        list.waves.animated |= animates;
    }

    fn animatable(&self, _env: &Environment) -> Option<veka_anima::AnimatableData> {
        let mut d = self.material.animatable();
        d.push(self.smoothness);
        Some(d)
    }

    fn with_animatable(
        &self,
        _env: &Environment,
        data: &veka_anima::AnimatableData,
    ) -> Option<std::rc::Rc<dyn Primitive>> {
        let material = self.material.with_animatable(data);
        let mut r = data.reader();
        // The smoothness comes after the material's values.
        let n = self.material.animatable().len();
        for _ in 0..n {
            r.f32();
        }
        Some(std::rc::Rc::new(MaterialGroup {
            smoothness: r.f32(),
            material,
        }))
    }
}

impl Element {
    /// Places a material behind the view (Veka Material System).
    pub fn material(self, material: impl Into<Material>) -> Element {
        self.wrap(MaterialPrim {
            material: material.into(),
        })
    }

    /// Fuses the `.material()` and `.glass()` of the subtree into one surface of `material`.
    pub fn material_group(self, smoothness: f32, material: impl Into<Material>) -> Element {
        self.wrap(MaterialGroup {
            smoothness,
            material: material.into(),
        })
    }
}
