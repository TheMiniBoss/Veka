//! Effects that read the backdrop: its blur, and the shaders of the app over it.

use veka_colora::{Paint, Token};
use veka_foundation::{Color, Rect};
use veka_graphics::{
    BackdropEffect, BackdropShaderEffect, BlendMode, BlurEffect, DrawCommand, Shader, ShaderArg, Shape,
    SurfaceShape,
};

use crate::element::Element;
use crate::env::{BackdropQuality, Environment};
use crate::primitive::{PaintCx, Primitive};

/// Blur of what is drawn behind the view, cut out to `shape`, tinted (`.backdrop_blur`).
#[derive(Clone, Debug, PartialEq)]
pub struct BackdropBlur {
    /// Radius of the blur, in points (as CSS `blur()`).
    pub radius: f32,
    pub shape: Shape,
    /// Tint blended with the blur (a Colora token by default).
    pub tint: Paint,
    /// Share of the tint, from 0 to 1.
    pub tint_amount: f32,
    /// 1 = unchanged; above, brighter colors.
    pub saturation: f32,
    /// Grain, from 0 to 1.
    pub noise: f32,
}

impl Default for BackdropBlur {
    fn default() -> Self {
        Self {
            radius: 20.0,
            shape: Shape::Rectangle,
            tint: Token::WindowBackground.into(),
            tint_amount: 0.15,
            saturation: 1.4,
            noise: 0.0,
        }
    }
}

impl BackdropBlur {
    pub fn radius(self, radius: f32) -> Self {
        Self { radius, ..self }
    }

    pub fn shape(self, shape: Shape) -> Self {
        Self { shape, ..self }
    }

    pub fn tint(self, tint: impl Into<Paint>, amount: f32) -> Self {
        Self {
            tint: tint.into(),
            tint_amount: amount,
            ..self
        }
    }

    pub fn saturation(self, saturation: f32) -> Self {
        Self { saturation, ..self }
    }

    pub fn noise(self, noise: f32) -> Self {
        Self { noise, ..self }
    }
}

fn mix(a: Color, b: Color, t: f32) -> Color {
    Color {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: 1.0,
    }
}

impl Primitive for BackdropBlur {
    fn name(&self) -> &'static str {
        "backdropBlur"
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        let env: &Environment = cx.env();
        let tint = env.resolve(&self.tint).average();
        let amount = self.tint_amount.clamp(0.0, 1.0);
        let quality = env.backdrop_quality;
        let fallback = (env.reduce_transparency || quality == BackdropQuality::Off)
            .then(|| env.resolve(&Paint::from(Token::WindowBackground)).average());
        if let Some(base) = fallback {
            // Fallback: a plain and opaque tint, on the background of the window.
            cx.list().fill(self.shape, rect, mix(base, tint, amount));
        } else {
            let effect = BackdropEffect::Blur(BlurEffect {
                radius: self.radius.max(0.0),
                tint,
                tint_amount: amount,
                saturation: self.saturation.max(0.0),
                noise: self.noise.clamp(0.0, 1.0),
                low_quality: quality == BackdropQuality::Low,
            });
            cx.list().backdrop(self.shape, rect, effect);
        }
        cx.paint_children();
    }

    fn animatable(&self, env: &Environment) -> Option<veka_anima::AnimatableData> {
        let mut d = veka_anima::AnimatableData::new();
        d.push(self.radius)
            .push(self.tint_amount)
            .push(self.saturation)
            .push(self.noise);
        super::anima::push_shape(&mut d, &self.shape);
        super::anima::push_paint(&mut d, &env.resolve_unadjusted(&self.tint));
        Some(d)
    }

    fn with_animatable(
        &self,
        env: &Environment,
        data: &veka_anima::AnimatableData,
    ) -> Option<std::rc::Rc<dyn Primitive>> {
        let mut r = data.reader();
        let (radius, tint_amount, saturation, noise) = (r.f32(), r.f32(), r.f32(), r.f32());
        let shape = super::anima::read_shape(self.shape, &mut r);
        let tint = super::anima::read_paint(&env.resolve_unadjusted(&self.tint), &mut r);
        Some(std::rc::Rc::new(BackdropBlur {
            radius,
            shape,
            tint,
            tint_amount,
            saturation,
            noise,
        }))
    }
}

impl Element {
    /// Blurs what is drawn behind the view (rectangle, radius in points).
    pub fn backdrop_blur(self, radius: f32) -> Element {
        self.backdrop(BackdropBlur::default().radius(radius))
    }

    /// Backdrop blur with all its settings.
    pub fn backdrop(self, blur: BackdropBlur) -> Element {
        self.wrap(blur)
    }
}

// ---------------------------------------------------------------- Shaders over the backdrop

/// A surface that a WGSL function of the app draws from what is behind the view (`.backdrop_effect`): glass,
/// water, heat. Lengths are in points.
///
/// The function is `fn effect(position: vec2f, …) -> vec4f`, the arguments of the [`Shader`] following. It
/// returns the pixel, premultiplied, in linear light; nothing is cut out for it. `position` starts at the top
/// left corner of the view. It may call:
///
/// - `behind(position, blur) -> vec4f`: what is drawn behind, blurred by `blur` points;
/// - `shape_distance(position) -> f32`: how far the edge of the shape is, negative inside;
/// - `pointer() -> vec3f`: the pointer, and whether it is there (`z`), when `interactive`;
/// - `tint() -> vec4f`: the tint and its share (`a`); `view_size()`; `pixel()`, the side of a pixel;
/// - `reduced() -> bool`: the quality is [`BackdropQuality::Low`].
///
/// Without transparency ("Reduce transparency", [`BackdropQuality::Off`]) the shape is filled with the tint,
/// opaque.
#[derive(Clone, Debug, PartialEq)]
pub struct BackdropShader {
    pub shader: Shader,
    /// The strongest blur the function asks of `behind`.
    pub blur: f32,
    /// How far from a pixel the function reads what is behind.
    pub reach: f32,
    /// How far around the shape it draws (a shadow).
    pub margin: f32,
    pub shape: Shape,
    pub tint: Paint,
    /// Share of the tint, from 0 to 1.
    pub tint_amount: f32,
    /// Drawn again when the pointer moves.
    pub interactive: bool,
}

impl BackdropShader {
    /// `shader` in a rectangle, reading what is behind it up to 32 points away, without blur.
    pub fn new(shader: Shader) -> Self {
        Self {
            shader,
            blur: 0.0,
            reach: 32.0,
            margin: 0.0,
            shape: Shape::Rectangle,
            tint: Token::WindowBackground.into(),
            tint_amount: 0.15,
            interactive: false,
        }
    }

    pub fn blur(self, blur: f32) -> Self {
        Self { blur, ..self }
    }

    pub fn reach(self, reach: f32) -> Self {
        Self { reach, ..self }
    }

    pub fn margin(self, margin: f32) -> Self {
        Self { margin, ..self }
    }

    pub fn shape(self, shape: Shape) -> Self {
        Self { shape, ..self }
    }

    pub fn tint(self, tint: impl Into<Paint>, amount: f32) -> Self {
        Self {
            tint: tint.into(),
            tint_amount: amount,
            ..self
        }
    }

    pub fn interactive(self, interactive: bool) -> Self {
        Self { interactive, ..self }
    }

    fn effect(&self, env: &Environment) -> BackdropShaderEffect {
        BackdropShaderEffect {
            shader: self.shader.clone(),
            blur: self.blur.max(0.0),
            reach: self.reach.max(0.0),
            margin: self.margin.max(0.0),
            tint: env.resolve(&self.tint).average(),
            tint_amount: self.tint_amount.clamp(0.0, 1.0),
            interactive: self.interactive,
            low_quality: env.backdrop_quality == BackdropQuality::Low,
            smoothness: 0.0,
            shapes: Vec::new(),
        }
    }

    /// Without transparency: the tint on the background of the window.
    fn fallback(&self, env: &Environment) -> Color {
        let base = env.resolve(&Paint::from(Token::WindowBackground)).average();
        mix(
            base,
            env.resolve(&self.tint).average(),
            self.tint_amount.clamp(0.0, 1.0),
        )
    }

    fn animatable(&self, env: &Environment) -> veka_anima::AnimatableData {
        let mut d = veka_anima::AnimatableData::new();
        d.push(self.blur)
            .push(self.reach)
            .push(self.margin)
            .push(self.tint_amount);
        for a in &self.shader.args {
            match *a {
                ShaderArg::Float(v) => d.push(v),
                ShaderArg::Float2(x, y) => d.push(x).push(y),
                ShaderArg::Color(c) => d.push(c.r).push(c.g).push(c.b).push(c.a),
            };
        }
        super::anima::push_shape(&mut d, &self.shape);
        super::anima::push_paint(&mut d, &env.resolve_unadjusted(&self.tint));
        d
    }

    fn animated(&self, env: &Environment, r: &mut veka_anima::AnimatableReader<'_>) -> Self {
        let (blur, reach, margin, tint_amount) = (r.f32(), r.f32(), r.f32(), r.f32());
        let mut shader = self.shader.clone();
        for a in &mut shader.args {
            *a = match *a {
                ShaderArg::Float(_) => ShaderArg::Float(r.f32()),
                ShaderArg::Float2(..) => ShaderArg::Float2(r.f32(), r.f32()),
                ShaderArg::Color(_) => ShaderArg::Color(Color::rgba(r.f32(), r.f32(), r.f32(), r.f32())),
            };
        }
        Self {
            shader,
            blur,
            reach,
            margin,
            tint_amount,
            shape: super::anima::read_shape(self.shape, r),
            tint: super::anima::read_paint(&env.resolve_unadjusted(&self.tint), r),
            interactive: self.interactive,
        }
    }
}

fn no_transparency(env: &Environment) -> bool {
    env.reduce_transparency || env.backdrop_quality == BackdropQuality::Off
}

/// A [`BackdropShader`] behind the view (`.backdrop_effect`). In a group, it gives its shape to the group.
#[derive(Clone, Debug, PartialEq)]
pub struct BackdropShaderPrim {
    pub effect: BackdropShader,
}

impl Primitive for BackdropShaderPrim {
    fn name(&self) -> &'static str {
        "backdropEffect"
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        let env: &Environment = cx.env();
        let shape = self.effect.shape;
        if env.in_surface_group {
            cx.list().backdrop(shape, rect, BackdropEffect::Member);
        } else if no_transparency(env) {
            let fill = self.effect.fallback(env);
            cx.list().fill(shape, rect, fill);
        } else {
            let effect = self.effect.effect(env);
            cx.list()
                .backdrop(shape, rect, BackdropEffect::Shader(Box::new(effect)));
        }
        cx.paint_children();
    }

    fn animatable(&self, env: &Environment) -> Option<veka_anima::AnimatableData> {
        Some(self.effect.animatable(env))
    }

    fn with_animatable(
        &self,
        env: &Environment,
        data: &veka_anima::AnimatableData,
    ) -> Option<std::rc::Rc<dyn Primitive>> {
        Some(std::rc::Rc::new(BackdropShaderPrim {
            effect: self.effect.animated(env, &mut data.reader()),
        }))
    }
}

/// One surface for all the `.backdrop_effect()` of the subtree: their shapes merge like drops when they come
/// within `smoothness` points (`.backdrop_effect_group`).
#[derive(Clone, Debug, PartialEq)]
pub struct BackdropShaderGroup {
    pub smoothness: f32,
    pub effect: BackdropShader,
}

impl Primitive for BackdropShaderGroup {
    fn name(&self) -> &'static str {
        "backdropEffectGroup"
    }

    fn update_env(&self, env: &mut crate::env::EnvironmentEdit<'_>) -> bool {
        let changed = !env.in_surface_group;
        env.in_surface_group = true;
        changed
    }

    fn paint(&self, cx: &mut PaintCx<'_>, _rect: Rect) {
        let start = cx.list().commands.len();
        cx.paint_children();
        let env: &Environment = cx.env();
        let plain = no_transparency(env).then(|| self.effect.fallback(env));
        let mut effect = self.effect.effect(env);
        let shapes = collect_members(cx.list(), start);
        let commands = &mut cx.list().commands;
        if let Some(fill) = plain {
            let fills = shapes.into_iter().map(|s| DrawCommand::FillShape {
                shape: s.shape,
                rect: s.rect,
                paint: fill.into(),
            });
            commands.splice(start..start, fills);
            return;
        }
        effect.smoothness = self.smoothness.max(0.0);
        let surfaces = super::material_motion::surfaces(shapes, effect.smoothness);
        let surfaces = surfaces.into_iter().map(|shapes| DrawCommand::Backdrop {
            shape: Shape::Rectangle,
            rect: shapes[1..].iter().fold(shapes[0].rect, |b, s| b.union(&s.rect)),
            effect: BackdropEffect::Shader(Box::new(BackdropShaderEffect {
                shapes,
                ..effect.clone()
            })),
        });
        commands.splice(start..start, surfaces);
    }

    fn animatable(&self, env: &Environment) -> Option<veka_anima::AnimatableData> {
        let mut d = self.effect.animatable(env);
        d.push(self.smoothness);
        Some(d)
    }

    fn with_animatable(
        &self,
        env: &Environment,
        data: &veka_anima::AnimatableData,
    ) -> Option<std::rc::Rc<dyn Primitive>> {
        let mut r = data.reader();
        Some(std::rc::Rc::new(BackdropShaderGroup {
            effect: self.effect.animated(env, &mut r),
            smoothness: r.f32(),
        }))
    }
}

/// Removes the shapes of the members of the group (from `start`) and returns them in the space of the group
/// (the `offset` and `scale_effect` of the children applied).
pub(crate) fn collect_members(list: &mut veka_graphics::DrawList, start: usize) -> Vec<SurfaceShape> {
    use veka_foundation::{Point, Transform2D};
    use veka_graphics::DrawCommand;
    let mut out = Vec::new();
    let mut stack = vec![Transform2D::IDENTITY];
    let mut keep = Vec::with_capacity(list.commands.len() - start);
    for cmd in list.commands.drain(start..) {
        match &cmd {
            DrawCommand::PushTransform(m) => {
                let t = *stack.last().expect("pile");
                stack.push(m.then(&t));
            }
            DrawCommand::PopTransform => {
                if stack.len() > 1 {
                    stack.pop();
                }
            }
            DrawCommand::Backdrop {
                shape,
                rect,
                effect: BackdropEffect::Member,
            } => {
                let t = *stack.last().expect("pile");
                let a = t.apply(rect.origin);
                let b = t.apply(Point::new(rect.max_x(), rect.max_y()));
                let r = Rect::new(a.x.min(b.x), a.y.min(b.y), (b.x - a.x).abs(), (b.y - a.y).abs());
                out.push(SurfaceShape {
                    shape: *shape,
                    rect: r,
                });
                continue;
            }
            _ => {}
        }
        keep.push(cmd);
    }
    list.commands.extend(keep);
    out
}

impl Element {
    /// Draws a surface behind the view with a WGSL function that reads what is there ([`BackdropShader`]).
    pub fn backdrop_effect(self, effect: BackdropShader) -> Element {
        self.wrap(BackdropShaderPrim { effect })
    }

    /// Merges the `.backdrop_effect()` of the subtree into one surface, drawn by `effect`.
    pub fn backdrop_effect_group(self, smoothness: f32, effect: BackdropShader) -> Element {
        self.wrap(BackdropShaderGroup { smoothness, effect })
    }
}

/// A layer (step 8): the subtree is drawn apart, then composited as a whole over what is behind
/// (`.blend_mode`, `.compositing_group`).
#[derive(Clone, Debug, PartialEq)]
pub struct CompositingGroup {
    pub blend: BlendMode,
}

impl Primitive for CompositingGroup {
    fn name(&self) -> &'static str {
        if self.blend == BlendMode::Normal {
            "compositingGroup"
        } else {
            "blendMode"
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>, _rect: Rect) {
        if self.blend == BlendMode::Normal {
            cx.list().push(DrawCommand::PushGroup {
                blend: self.blend,
                opacity: 1.0,
            });
            cx.paint_children();
            cx.list().push(DrawCommand::PopGroup);
            return;
        }
        // As SwiftUI: the mode applies to each drawing of the subtree, one after the other (two shapes that
        // overlap also blend with each other). A `compositing_group` inside counts as a single drawing.
        let start = cx.list().commands.len();
        cx.paint_children();
        let list = cx.list();
        let drawn: Vec<DrawCommand> = list.commands.drain(start..).collect();
        let group = |out: &mut Vec<DrawCommand>, items: &mut dyn Iterator<Item = DrawCommand>| {
            out.push(DrawCommand::PushGroup {
                blend: self.blend,
                opacity: 1.0,
            });
            out.extend(items);
            out.push(DrawCommand::PopGroup);
        };
        let mut out = Vec::with_capacity(drawn.len() * 3);
        let mut it = drawn.into_iter();
        while let Some(c) = it.next() {
            match c {
                DrawCommand::FillShape { .. }
                | DrawCommand::StrokeShape { .. }
                | DrawCommand::FillPath { .. }
                | DrawCommand::StrokePath { .. }
                | DrawCommand::Glyphs(_) => {
                    group(&mut out, &mut std::iter::once(c));
                }
                DrawCommand::PushGroup { .. } | DrawCommand::PushShader { .. } => {
                    // The whole layer, up to its `PopGroup`.
                    let mut inner = vec![c];
                    let mut depth = 1;
                    for c in it.by_ref() {
                        match c {
                            DrawCommand::PushGroup { .. } | DrawCommand::PushShader { .. } => depth += 1,
                            DrawCommand::PopGroup => depth -= 1,
                            _ => {}
                        }
                        inner.push(c);
                        if depth == 0 {
                            break;
                        }
                    }
                    group(&mut out, &mut inner.into_iter());
                }
                other => out.push(other),
            }
        }
        list.commands.extend(out);
    }
}

impl Element {
    /// Blends the view with what is drawn behind it (`multiply`, `screen`…). As in SwiftUI, each drawing of
    /// the subtree blends in turn (so do the shapes that overlap); `.compositing_group().blend_mode(…)`
    /// blends the subtree as a whole.
    pub fn blend_mode(self, blend: BlendMode) -> Element {
        self.wrap(CompositingGroup { blend })
    }

    /// Draws the subtree apart before compositing it: an `.opacity` applied afterwards makes the group
    /// transparent as a whole (the overlaps no longer show).
    pub fn compositing_group(self) -> Element {
        self.wrap(CompositingGroup {
            blend: BlendMode::Normal,
        })
    }
}
