//! The glass of the `veka/glass` plugin without the plugin: its settings (`look.rs`) and its shader given to
//! `.backdrop_effect`, and a scene that uses them over a colored background.
#![allow(dead_code)]

#[path = "../../../../plugins/glass/src/look.rs"]
pub mod look;

pub use look::Glass;
use veka::prelude::*;
use veka::ui::views::BackdropShader;

/// The effect the plugin gives to `.backdrop_effect`, in a capsule.
pub fn effect(glass: Glass) -> BackdropShader {
    let o = glass.optics(false);
    let shader = o
        .args
        .iter()
        .fold(Shader::new(look::SOURCE), |s, [x, y]| s.float2(*x, *y));
    BackdropShader::new(shader)
        .blur(o.blur)
        .reach(o.reach)
        .margin(o.margin)
        .tint(Token::WindowBackground, o.tint_amount)
        .shape(Shape::Capsule)
}

/// The same, as the renderer receives it, over white; `shapes` merge within 16 points.
pub fn drawn(glass: Glass, shapes: Vec<veka_graphics::SurfaceShape>) -> veka_graphics::BackdropEffect {
    let e = effect(glass);
    veka_graphics::BackdropEffect::Shader(Box::new(veka_graphics::BackdropShaderEffect {
        shader: e.shader,
        blur: e.blur,
        reach: e.reach,
        margin: e.margin,
        tint: Color::White,
        tint_amount: e.tint_amount,
        interactive: false,
        low_quality: false,
        smoothness: 16.0,
        shapes,
    }))
}

fn frosted(radius: f32) -> BackdropBlur {
    BackdropBlur::default()
        .radius(radius)
        .shape(Shape::RoundedRectangle(CornerRadii::all(16.0)))
        .tint(Token::WindowBackground, 0.35)
        .saturation(1.6)
        .noise(0.035)
}

/// A bright background: gradient and dots that turn slowly.
pub fn background() -> impl View {
    let t = TimelineState::playing(
        Timeline::new()
            .track(
                "angle",
                [
                    Keyframe::new(0.0, 0.0).curve(Curve::Linear),
                    Keyframe::new(20.0, 360.0),
                ],
            )
            .length(20.0)
            .looping(true),
    );
    let a = t.value("angle");
    let pastille = |c: Token, d: f32, x: f32, y: f32| {
        Circle()
            .fill(RadialGradient::new(
                [Ink::from(c), Ink::from(Color::Clear)],
                d * 0.5,
            ))
            .frame(d, d)
            .offset(x, y)
    };
    ZStack![
        Rectangle().fill(
            LinearGradient::new([Token::Indigo, Token::Teal])
                .from(UnitPoint::TOP_LEADING)
                .to(UnitPoint::BOTTOM_TRAILING)
        ),
        ZStack![
            pastille(Token::Pink, 320.0, -180.0, -90.0),
            pastille(Token::Orange, 260.0, 190.0, 110.0),
            pastille(Token::Yellow, 200.0, 40.0, -150.0),
        ]
        .rotation_effect(a),
        // Sharp lines that go behind the panel and the bar: the blur shows.
        veka::ui::views::stack(
            Axis::Horizontal,
            Some(14.0),
            (0..40)
                .map(|i| {
                    Capsule()
                        .fill(if i % 2 == 0 { Color::White } else { Color::Black })
                        .frame(6, 260)
                })
                .collect(),
        )
        .rotation_effect(-20.0),
        HStack![spacing: 18;
            Text("Veka").font(Font::Title).foreground(Color::White),
            Text("verre").font(Font::Title).foreground(Color::Black),
        ]
        .offset(-300.0, 230.0),
    ]
}

pub fn panneau() -> impl View {
    let flou = State::new(true);
    let f = flou.get();
    VStack![spacing: 10;
        Text("Verre dépoli").font(Font::Title2),
        Text("Le fond est flouté, teinté et un peu granuleux.").font(Font::Footnote),
        Button(if f { "Flou léger" } else { "Flou fort" }, move || {
            with_animation(Animation::smooth(), || flou.toggle())
        }),
    ]
    .padding(20)
    .frame(300, 150)
    .backdrop(frosted(if f { 30.0 } else { 8.0 }))
}

/// A tab bar in liquid glass: three buttons that merge when they come close.
pub fn bar() -> impl View {
    let serre = State::new(false);
    let sr = serre.get();
    let onglet = |nom: &'static str| {
        Text(nom)
            .padding_hv(18.0, 10.0)
            .backdrop_effect(effect(Glass::REGULAR).interactive(true))
    };
    VStack![spacing: 12;
        HStack![spacing: if sr { 2.0 } else { 18.0 };
            onglet("Accueil"),
            onglet("Recherche"),
            onglet("Réglages"),
        ]
        .backdrop_effect_group(14.0, effect(Glass::REGULAR).interactive(true)),
        Button(if sr { "Écarter" } else { "Rapprocher" }, move || {
            with_animation(Animation::spring(0.5, 0.7), || serre.toggle())
        }),
    ]
}

/// A card in clear glass: the edge bends the background, the highlight follows the pointer.
pub fn card() -> impl View {
    let clarte = State::new(1usize);
    let niveaux = [0.0f32, 0.4, 0.9];
    let noms = ["Teinté", "Par défaut", "Clair"];
    let c = clarte.get();
    VStack![spacing: 10;
        Text("Liquid Glass").font(Font::Title2),
        Text(format!("Clarté : {}", noms[c])).font(Font::Footnote),
        Button("Changer", move || {
            with_animation(Animation::smooth(), || clarte.update(|v| *v = (*v + 1) % 3))
        }),
    ]
    .padding(22)
    .frame(240, 150)
    .backdrop_effect(
        effect(Glass {
            clarity: niveaux[c],
            ..Glass::REGULAR
        })
        .shape(Shape::RoundedRectangle(CornerRadii::all(28.0)))
        .interactive(true),
    )
}

/// A drop of clear glass.
pub fn drop_shape() -> impl View {
    Text("Eau")
        .font(Font::Headline)
        .frame(110, 110)
        .backdrop_effect(effect(Glass::CLEAR).shape(Shape::Circle))
}

fn glasses() -> Element {
    VStack![spacing: 28;
        HStack![spacing: 28;
            component(panneau),
            component(card),
            component(drop_shape),
        ],
        component(bar),
    ]
    .into_element()
}

pub fn view() -> impl View {
    ZStack![component(background), glasses()]
}
