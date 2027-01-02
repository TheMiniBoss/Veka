//! The counter of `examples/c/counter.c`, written with the same functions, from Rust.

use std::ffi::{CStr, c_void};

use veka_ui::{InputEvent, PointerButton, Size, Surface, component};

use super::*;

struct Compteur {
    clics: *mut VekaState,
}

unsafe extern "C" fn incrementer(cx: *mut VekaContext, user: *mut c_void) {
    let c = unsafe { &mut *(user as *mut Compteur) };
    veka_state_set_int(cx, c.clics, veka_state_get_int(cx, c.clics) + 1);
}

unsafe extern "C" fn setup(cx: *mut VekaContext, user: *mut c_void) {
    let c = unsafe { &mut *(user as *mut Compteur) };
    c.clics = veka_state_new_int(cx, 0);
}

unsafe extern "C" fn body(cx: *mut VekaContext, user: *mut c_void) -> *mut VekaElement {
    let c = unsafe { &mut *(user as *mut Compteur) };
    let libelle = std::ffi::CString::new(format!("Clics : {}", veka_state_get_int(cx, c.clics))).unwrap();
    unsafe {
        let formes = [
            veka_frame(
                veka_fill(veka_rounded_rect(12.0), veka_rgb(0.25, 0.5, 1.0)),
                80.0,
                48.0,
            ),
            veka_frame(veka_fill(veka_capsule(), veka_rgb(1.0, 0.6, 0.2)), 96.0, 48.0),
            veka_frame(veka_fill(veka_circle(), veka_rgb(0.3, 0.8, 0.4)), 48.0, 48.0),
        ];
        let lignes = [
            veka_font(veka_text(c"Bonjour Veka".as_ptr()), VekaFont::Title),
            veka_hstack(12.0, formes.as_ptr(), formes.len()),
            veka_button(libelle.as_ptr(), Some(incrementer), user),
        ];
        veka_padding(veka_vstack(16.0, lignes.as_ptr(), lignes.len()), 24.0)
    }
}

#[test]
fn compteur_en_c() {
    let mut c = Compteur {
        clics: std::ptr::null_mut(),
    };
    let user = &mut c as *mut Compteur as *mut c_void;
    let mut surface = Surface::new(component(app::window_view(Some(setup), Some(body), user)));
    surface.resize(Size::new(480.0, 320.0), 1.0);
    surface.frame();
    assert!(
        surface.texts().contains(&"Clics : 0".to_string()),
        "{:?}",
        surface.texts()
    );
    assert_eq!(surface.rects_of("RoundedRectangle").len(), 1);
    assert_eq!(surface.rects_of("Circle").len(), 1);

    let bouton = surface.rects_of("Button")[0].center();
    for _ in 0..3 {
        surface.handle(InputEvent::PointerDown {
            position: bouton,
            button: PointerButton::Primary,
        });
        surface.handle(InputEvent::PointerUp {
            position: bouton,
            button: PointerButton::Primary,
        });
    }
    surface.frame();
    assert!(
        surface.texts().contains(&"Clics : 3".to_string()),
        "{:?}",
        surface.texts()
    );
}

#[test]
fn erreurs_sans_panique() {
    unsafe {
        // Unknown parameter: NULL and a message.
        let params = [VekaParam {
            name: c"nimporte".as_ptr(),
            value: veka_number(1.0),
        }];
        let e = veka_element(c"VStack".as_ptr(), params.as_ptr(), 1, std::ptr::null(), 0);
        assert!(e.is_null());
        let msg = CStr::from_ptr(veka_last_error()).to_str().unwrap();
        assert!(msg.contains("nimporte"), "{msg}");

        // Composant inconnu.
        assert!(veka_element(c"Truc".as_ptr(), std::ptr::null(), 0, std::ptr::null(), 0).is_null());

        // A state outside a view: NULL, no panic.
        veka_clear_error();
        assert!(veka_state_new_int(std::ptr::null_mut(), 0).is_null());
        assert!(!veka_last_error().is_null());

        // A modifier on NULL.
        assert!(veka_padding(std::ptr::null_mut(), 4.0).is_null());

        // The whole data path: VStack(spacing: 8) { Text("a") }.padding(4)
        let enfants = [veka_text(c"a".as_ptr())];
        let params = [VekaParam {
            name: c"spacing".as_ptr(),
            value: veka_number(8.0),
        }];
        let pile = veka_element(c"VStack".as_ptr(), params.as_ptr(), 1, enfants.as_ptr(), 1);
        assert!(!pile.is_null());
        let params = [VekaParam {
            name: c"all".as_ptr(),
            value: veka_number(4.0),
        }];
        let e = veka_modifier(pile, c"padding".as_ptr(), params.as_ptr(), 1);
        assert!(!e.is_null());
        veka_element_free(e);
    }
}

#[test]
fn fenetre_personnalisee() {
    unsafe {
        let lignes = [
            veka_title_bar(c"Veka".as_ptr()),
            veka_text(c"Contenu".as_ptr()),
            veka_spacer(),
        ];
        let vue = veka_vstack(0.0, lignes.as_ptr(), lignes.len());
        assert!(!vue.is_null());
        let mut s = Surface::new(Box::from_raw(vue).element);
        s.resize(Size::new(480.0, 320.0), 1.0);
        s.frame();
        assert_eq!(s.regions().len(), 4, "barre + 3 boutons");

        let fermer = veka_window_control(veka_rectangle(), VekaWindowControl::Close);
        let barre = veka_window_drag_area(veka_hstack(0.0, [fermer].as_ptr(), 1));
        assert!(!barre.is_null());
        veka_element_free(barre);
        veka_element_free(veka_window_button(VekaWindowControl::Maximize));

        let mut desc = veka_window_desc_default(c"Veka".as_ptr());
        desc.chrome = VekaChrome::Custom;
        let app = veka_app_new();
        assert_eq!(
            veka_app_add_window_ex(app, &desc, None, Some(body), std::ptr::null_mut()),
            0
        );
        veka_app_free(app);
    }
}

#[test]
fn colora_en_c() {
    use veka_colora::{ColorScheme, Paint};
    use veka_graphics::DrawCommand;

    let peintures = |e: *mut VekaElement, scheme: ColorScheme| -> Vec<Paint> {
        assert!(!e.is_null(), "{:?}", unsafe { CStr::from_ptr(veka_last_error()) });
        let mut s = Surface::new(unsafe { Box::from_raw(e) }.element);
        s.set_system_appearance(scheme, None);
        s.resize(Size::new(200.0, 200.0), 1.0);
        s.frame()
            .commands
            .iter()
            .filter_map(|c| match c {
                DrawCommand::FillShape { paint, .. } => Some(paint.clone()),
                _ => None,
            })
            .collect()
    };
    unsafe {
        // A theme: an orange Tint in light mode, and a token of its own that is a gradient.
        let theme = veka_theme_new(c"Marque".as_ptr(), std::ptr::null());
        assert_eq!(
            veka_theme_set_color(
                theme,
                c"Tint".as_ptr(),
                veka_solid(veka_hex(0xFF6A00)),
                veka_solid(veka_hex(0xFF8A33)),
            ),
            0
        );
        let couleurs = [veka_hex(0x000000), veka_hex(0xFFFFFF)];
        let degrade = veka_linear_gradient(couleurs.as_ptr(), 2, VEKA_UNIT_TOP, VEKA_UNIT_BOTTOM);
        assert_eq!(
            veka_theme_set_color(theme, c"Marque.Fond".as_ptr(), degrade, std::ptr::null_mut()),
            0
        );

        let forme = |jeton: &CStr| {
            veka_frame(
                veka_fill_paint(
                    veka_rectangle(),
                    veka_token(jeton.as_ptr(), VekaHierarchy::Primary),
                ),
                10.0,
                10.0,
            )
        };
        let vue = veka_theme(forme(c"Tint"), theme);
        let p = peintures(vue, ColorScheme::Light);
        assert_eq!(p[1], Paint::Solid(veka_foundation::Color::hex(0xFF6A00)));
        let vue = veka_color_scheme(veka_theme(forme(c"Tint"), theme), VekaColorScheme::Dark);
        let p = peintures(vue, ColorScheme::Light);
        assert_eq!(p[1], Paint::Solid(veka_foundation::Color::hex(0xFF8A33)));
        let p = peintures(veka_theme(forme(c"Marque.Fond"), theme), ColorScheme::Dark);
        assert!(matches!(p[1], Paint::Linear(_)), "{p:?}");

        // Stops as tokens, interpolation space, adjustment.
        let arrets = [
            VekaStop {
                color: veka_rgb(0.0, 0.0, 0.0),
                token: c"Blue".as_ptr(),
                hierarchy: VekaHierarchy::Primary,
                location: 0.0,
            },
            VekaStop {
                color: veka_rgb(1.0, 1.0, 1.0),
                token: std::ptr::null(),
                hierarchy: VekaHierarchy::Primary,
                location: 1.0,
            },
        ];
        let g = veka_angular_gradient(couleurs.as_ptr(), 2, VEKA_UNIT_CENTER, 0.0, 360.0);
        let g = veka_paint_space(veka_paint_stops(g, arrets.as_ptr(), 2), VekaColorSpace::OkLch);
        let p = peintures(veka_fill_paint(veka_circle(), g), ColorScheme::Light);
        match &p[1] {
            Paint::Angular(a) => {
                assert!(p[1].is_resolved());
                assert_eq!(a.gradient.space, veka_colora::ColorSpace::OkLch);
            }
            autre => panic!("{autre:?}"),
        }
        let p = peintures(
            veka_grayscale(veka_fill(veka_rectangle(), veka_hex(0xFF0000)), 1.0),
            ColorScheme::Light,
        );
        let c = p[1].solid().unwrap();
        assert!((c.r - c.g).abs() < 1e-3, "{c:?}");

        // The data path: fill(paint:) with a lent paint.
        let maille = [veka_hex(0xFF0000); 4];
        let mesh = veka_mesh_gradient(2, 2, std::ptr::null(), maille.as_ptr());
        let params = [VekaParam {
            name: c"paint".as_ptr(),
            value: veka_paint_value(mesh),
        }];
        let e = veka_modifier(veka_rectangle(), c"fill".as_ptr(), params.as_ptr(), 1);
        assert!(matches!(peintures(e, ColorScheme::Light)[1], Paint::Mesh(_)));
        veka_paint_free(mesh);

        // Errors: NULL token, mesh too small, stops on a plain color.
        assert!(veka_token(std::ptr::null(), VekaHierarchy::Primary).is_null());
        assert!(veka_mesh_gradient(1, 3, std::ptr::null(), maille.as_ptr()).is_null());
        assert!(veka_paint_stops(veka_solid(veka_hex(0)), arrets.as_ptr(), 2).is_null());
        assert!(veka_fill_paint(veka_rectangle(), std::ptr::null_mut()).is_null());

        veka_theme_free(theme);
    }
}

struct Anima {
    ouvert: *mut VekaState,
    tl: *mut VekaState,
    modele: *mut VekaTimeline,
    evenements: u32,
}

unsafe extern "C" fn ouvrir(cx: *mut VekaContext, user: *mut c_void) {
    let a = unsafe { &mut *(user as *mut Anima) };
    veka_state_set_bool(cx, a.ouvert, true);
}

unsafe extern "C" fn compter(_cx: *mut VekaContext, name: *const std::ffi::c_char, user: *mut c_void) {
    let a = unsafe { &mut *(user as *mut Anima) };
    assert_eq!(unsafe { CStr::from_ptr(name) }, c"pic");
    a.evenements += 1;
}

unsafe extern "C" fn anima_setup(cx: *mut VekaContext, user: *mut c_void) {
    let a = unsafe { &mut *(user as *mut Anima) };
    a.ouvert = veka_state_new_bool(cx, false);
    a.tl = unsafe { veka_state_new_timeline(cx, a.modele, true) };
}

unsafe extern "C" fn anima_body(cx: *mut VekaContext, user: *mut c_void) -> *mut VekaElement {
    let a = unsafe { &mut *(user as *mut Anima) };
    veka_timeline_on_event(cx, a.tl, Some(compter), user);
    let largeur = if veka_state_get_bool(cx, a.ouvert) {
        200.0
    } else {
        100.0
    };
    unsafe {
        let lignes = [
            veka_frame(veka_rectangle(), largeur, 40.0),
            veka_opacity(
                veka_frame(veka_circle(), 10.0, 10.0),
                veka_timeline_value(cx, a.tl, c"o".as_ptr()),
            ),
        ];
        veka_vstack(0.0, lignes.as_ptr(), lignes.len())
    }
}

#[test]
fn anima_en_c() {
    use veka_foundation::Instant;
    use veka_graphics::DrawCommand;

    let at = |s: &mut Surface, t: f64| {
        s.frame_at(Instant::from_nanos((t * 1e9) as u64));
    };
    let opacites = |s: &Surface| -> Vec<f32> {
        s.draw_list()
            .commands
            .iter()
            .filter_map(|c| match c {
                DrawCommand::PushLayer { opacity } => Some(*opacity),
                _ => None,
            })
            .collect()
    };
    unsafe {
        let modele = veka_timeline_new();
        veka_timeline_key(modele, c"o".as_ptr(), 0.0, 0.0, VekaCurve::Linear);
        veka_timeline_key(modele, c"o".as_ptr(), 1.0, 1.0, VekaCurve::Linear);
        veka_timeline_event(modele, 0.5, c"pic".as_ptr());
        let mut a = Anima {
            ouvert: std::ptr::null_mut(),
            tl: std::ptr::null_mut(),
            modele,
            evenements: 0,
        };
        let user = &mut a as *mut Anima as *mut c_void;
        let mut s = Surface::new(component(app::window_view(
            Some(anima_setup),
            Some(anima_body),
            user,
        )));
        s.resize(Size::new(400.0, 300.0), 1.0);
        at(&mut s, 10.0);
        assert!(veka_timeline_is_playing(context(), a.tl));
        veka_with_animation(context(), veka_animation_linear(1.0), Some(ouvrir), user);
        at(&mut s, 10.0);
        at(&mut s, 10.5);
        let w = s.rects_of("Rectangle")[0].width();
        assert!((w - 150.0).abs() < 0.01, "{w}");
        let o = opacites(&s);
        assert!(o.len() == 1 && (o[0] - 0.5).abs() < 0.01, "{o:?}");
        assert_eq!(a.evenements, 1);
        at(&mut s, 11.5);
        assert!(!veka_timeline_is_playing(context(), a.tl));
        assert!(!s.is_animating());
        veka_timeline_free(modele);
    }
}

#[test]
fn anima_c_comme_rust() {
    use veka_ui::prelude::*;
    let rust = Circle()
        .frame(20, 20)
        .opacity(0.5)
        .offset(3.0, 4.0)
        .scale_effect(1.5)
        .rotation_effect(45.0)
        .animation(Animation::snappy().delay(0.2), 1)
        .transition(Transition::asymmetric(
            Transition::push(Edge::Top).combined(Transition::scale(0.5)),
            Transition::opacity(),
        ))
        .matched_geometry_effect("a")
        .ignore_reduce_motion();
    unsafe {
        let mut e = veka_frame(veka_circle(), 20.0, 20.0);
        e = veka_opacity(e, 0.5);
        e = veka_offset(e, 3.0, 4.0);
        e = veka_scale_effect(e, 1.5);
        e = veka_rotation_effect(e, 45.0);
        let spec = veka_animation_delay(veka_animation_snappy(), 0.2);
        e = veka_animation(e, &spec, 1);
        let t = veka_transition_asymmetric(
            veka_transition_combined(veka_transition_push(VekaEdge::Top), veka_transition_scale(0.5)),
            veka_transition_opacity(),
        );
        e = veka_transition(e, t);
        e = veka_matched_geometry_effect(e, c"a".as_ptr());
        e = veka_ignore_reduce_motion(e);
        assert!(!e.is_null(), "{:?}", CStr::from_ptr(veka_last_error()));
        let c = Box::from_raw(e).element;
        let mut a = Surface::new(rust);
        let mut b = Surface::new(c);
        for s in [&mut a, &mut b] {
            s.resize(Size::new(100.0, 100.0), 1.0);
            s.frame();
        }
        assert_eq!(a.draw_list().to_string(), b.draw_list().to_string());
        assert_eq!(Animation::from(spec), Animation::snappy().delay(0.2));

        // Specs there and back.
        for a in [
            Animation::linear(1.0),
            Animation::ease_in(0.3).repeat(3, true),
            Animation::circ_ease_in_out(2.0).repeat_forever(false).speed(2.0),
            Animation::timing_curve(0.3, 1.6, 0.6, 1.0, 1.0),
            Animation::bouncy(),
        ] {
            assert_eq!(Animation::from(VekaAnimation::from(a)), a);
        }
        // Erreurs.
        assert!(veka_transition(veka_rectangle(), std::ptr::null_mut()).is_null());
        assert!(veka_transition_combined(veka_transition_opacity(), std::ptr::null_mut()).is_null());
        assert!(veka_state_new_timeline(std::ptr::null_mut(), std::ptr::null(), false).is_null());
        veka_with_animation(
            std::ptr::null_mut(),
            veka_animation_smooth(),
            None,
            std::ptr::null_mut(),
        );
        assert!(!veka_last_error().is_null());
    }
}

// --- The .vk language from C ----------------------------------------------------------------------

const BOUTIQUE_VK: &std::ffi::CStr = c"view Boutique {
    @Event acheter(String)
    VStack {
        ForEach(model.articles) { a in
            Button(\"\\(a.nom) : \\(a.prix) or\") {
                emit acheter(a.nom)
            }
        }
    }
}
";

unsafe extern "C" fn recu(
    view: *const c_char,
    event: *const c_char,
    value: *const VekaData,
    user: *mut c_void,
) {
    let out = unsafe { &mut *(user as *mut Vec<String>) };
    let mut buf = [0 as c_char; 64];
    unsafe { veka_data_text(value, buf.as_mut_ptr(), buf.len()) };
    let s = |p: *const c_char| unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned();
    out.push(format!("{}.{}({})", s(view), s(event), s(buf.as_ptr())));
}

#[test]
fn vk_depuis_le_c() {
    unsafe {
        let vk = veka_vk_load(BOUTIQUE_VK.as_ptr());
        assert!(!vk.is_null());
        let model = veka_data_record();
        let articles = veka_data_array();
        for (nom, prix) in [(c"Épée", 12), (c"Arc", 9)] {
            let a = veka_data_record();
            assert_eq!(
                veka_data_set(a, c"nom".as_ptr(), veka_data_string(nom.as_ptr())),
                0
            );
            assert_eq!(veka_data_set(a, c"prix".as_ptr(), veka_data_int(prix)), 0);
            assert_eq!(veka_data_push(articles, a), 0);
        }
        assert_eq!(veka_data_len(articles), 2);
        assert_eq!(
            veka_data_as_int(veka_data_get(veka_data_at(articles, 1), c"prix".as_ptr())),
            9
        );
        assert_eq!(veka_data_kind(veka_data_at(articles, 0)), VekaDataKind::Record);
        assert_eq!(veka_data_set(model, c"articles".as_ptr(), articles), 0);
        assert_eq!(veka_vk_set_model(vk, model), 0);
        let mut events: Vec<String> = Vec::new();
        assert_eq!(
            veka_vk_on_event(vk, Some(recu), &mut events as *mut Vec<String> as *mut c_void),
            0
        );
        let view = take(veka_vk_view(vk, c"Boutique".as_ptr())).unwrap();
        let mut s = Surface::new(view);
        s.resize(Size::new(300.0, 200.0), 1.0);
        s.frame();
        assert_eq!(s.texts(), ["Épée : 12 or", "Arc : 9 or"]);
        let p = s.rects_of("Button")[1].center();
        s.handle(InputEvent::PointerDown {
            position: p,
            button: PointerButton::Primary,
        });
        s.handle(InputEvent::PointerUp {
            position: p,
            button: PointerButton::Primary,
        });
        assert_eq!(events, ["Boutique.acheter(Arc)"]);
        // An error: NULL and a message with its position.
        assert!(veka_vk_load(c"view A {\n    Txt(\"x\")\n}\n".as_ptr()).is_null());
        let e = CStr::from_ptr(veka_last_error()).to_string_lossy().into_owned();
        assert!(e.starts_with("2:5") && e.contains("`Text`"), "{e}");
        assert!(veka_vk_view(vk, c"Absente".as_ptr()).is_null());
        drop(s);
        veka_vk_free(vk);
    }
}

#[test]
fn flou_d_arriere_plan_en_c() {
    use veka_ui::prelude::*;
    let dessin = |e: Element| {
        let mut s = Surface::new(e);
        s.resize(Size::new(200.0, 100.0), 1.0);
        s.frame().to_string()
    };
    unsafe {
        let mut b = veka_backdrop_default();
        b.radius = 12.0;
        b.shape = VekaBackdropShape::Capsule;
        let c = veka_backdrop(veka_text(c"Barre".as_ptr()), &b, std::ptr::null_mut());
        let rs = Text("Barre").backdrop(BackdropBlur::default().radius(12.0).shape(Shape::Capsule));
        let d = dessin(Box::from_raw(c).element);
        assert!(d.contains("backdrop Capsule"), "{d}");
        assert_eq!(d, dessin(rs));

        let app = veka_app_new();
        assert_eq!(veka_app_set_backdrop_quality(app, VekaBackdropQuality::Low), 0);
        veka_app_free(app);
        assert!(veka_backdrop(veka_text(c"x".as_ptr()), std::ptr::null(), std::ptr::null_mut()).is_null());
    }
}

#[test]
fn backdrop_shaders_in_c() {
    use veka_ui::prelude::*;
    use veka_ui::views::BackdropShader;
    let drawn = |e: Element| {
        let mut s = Surface::new(e);
        s.resize(Size::new(300.0, 100.0), 1.0);
        s.frame().to_string()
    };
    const SOURCE: &CStr = c"fn effect(p: vec2f, zoom: f32) -> vec4f { return behind(p / zoom, 4.0); }";
    let args = [VekaShaderArg {
        kind: VekaShaderArgKind::Float,
        value: [2.0, 0.0, 0.0, 0.0],
    }];
    unsafe {
        let mut e = veka_backdrop_shader_default();
        e.shader.source = SOURCE.as_ptr();
        e.shader.args = args.as_ptr();
        e.shader.arg_count = args.len();
        e.blur = 4.0;
        e.interactive = 1;
        e.shape = VekaBackdropShape::Circle;
        let c = veka_backdrop_effect(veka_text(c"A".as_ptr()), &e, std::ptr::null_mut());
        let rs = BackdropShader::new(Shader::new(SOURCE.to_str().unwrap()).float(2.0))
            .blur(4.0)
            .interactive(true)
            .shape(Shape::Circle);
        assert_eq!(
            drawn(Box::from_raw(c).element),
            drawn(Text("A").backdrop_effect(rs))
        );

        // A group: a single surface for two members.
        let member = |t: &CStr| veka_backdrop_effect(veka_text(t.as_ptr()), &e, std::ptr::null_mut());
        let row = veka_hstack(4.0, [member(c"A"), member(c"B")].as_ptr(), 2);
        let group = veka_backdrop_effect_group(row, 12.0, &e, std::ptr::null_mut());
        assert!(!group.is_null());
        let d = drawn(Box::from_raw(group).element);
        assert_eq!(d.matches("backdrop").count(), 1, "{d}");

        // Errors, the element and the tint taken back.
        assert!(veka_backdrop_effect(std::ptr::null_mut(), &e, std::ptr::null_mut()).is_null());
        let tint = veka_solid(veka_hex(0xFF0000));
        assert!(veka_backdrop_effect(veka_text(c"A".as_ptr()), std::ptr::null(), tint).is_null());
    }
}

#[test]
fn modes_de_fusion_en_c() {
    use veka_ui::prelude::*;
    let dessin = |e: Element| {
        let mut s = Surface::new(e);
        s.resize(Size::new(200.0, 100.0), 1.0);
        s.frame().to_string()
    };
    // The C enumeration follows the order of the modes.
    assert_eq!(
        VekaBlendMode::PlusLighter as usize,
        BlendMode::PlusLighter as usize
    );
    assert_eq!(
        VekaBlendMode::DestinationOut as usize,
        BlendMode::DestinationOut as usize
    );
    unsafe {
        let c = veka_blend_mode(veka_text(c"A".as_ptr()), VekaBlendMode::Multiply);
        assert!(!c.is_null());
        let d = dessin(Box::from_raw(c).element);
        assert_eq!(d, dessin(Text("A").blend_mode(BlendMode::Multiply)));
        assert!(d.contains("group multiply"), "{d}");

        let c = veka_opacity(veka_compositing_group(veka_text(c"B".as_ptr())), 0.5);
        assert_eq!(
            dessin(Box::from_raw(c).element),
            dessin(Text("B").compositing_group().opacity(0.5))
        );
    }
}

/// The form of `examples/c/sign_up_form.c`, from Rust: typing in the fields (Tab goes from one to the next),
/// Enter submits, Escape clears, and the keys and the focus in C.
mod formulaire {
    use super::*;
    use veka_ui::prelude::{KeyEquivalent, Modifiers};

    struct Formulaire {
        nom: *mut VekaState,
        email: *mut VekaState,
        mdp: *mut VekaState,
        message: *mut VekaState,
        focus: *mut VekaState,
        touches: *mut VekaState,
    }

    fn texte(cx: *mut VekaContext, s: *mut VekaState) -> String {
        unsafe { CStr::from_ptr(veka_state_get_string(cx, s)) }
            .to_str()
            .unwrap()
            .to_owned()
    }

    unsafe extern "C" fn valider(cx: *mut VekaContext, user: *mut c_void) {
        let f = unsafe { &*(user as *const Formulaire) };
        let (nom, email) = (texte(cx, f.nom), texte(cx, f.email));
        let message = if nom.is_empty() {
            "Il manque le nom.".to_owned()
        } else {
            format!("Bienvenue, {nom} ({email}) !")
        };
        let message = std::ffi::CString::new(message).unwrap();
        unsafe { veka_state_set_string(cx, f.message, message.as_ptr()) };
    }

    unsafe extern "C" fn effacer(cx: *mut VekaContext, user: *mut c_void) {
        let f = unsafe { &*(user as *const Formulaire) };
        unsafe {
            for s in [f.nom, f.email, f.mdp] {
                veka_state_set_string(cx, s, c"".as_ptr());
            }
            veka_state_set_string(cx, f.message, c"Formulaire effacé.".as_ptr());
        }
    }

    unsafe extern "C" fn compter(cx: *mut VekaContext, user: *mut c_void) {
        let f = unsafe { &*(user as *const Formulaire) };
        veka_state_set_int(cx, f.touches, veka_state_get_int(cx, f.touches) + 1);
    }

    unsafe extern "C" fn setup(cx: *mut VekaContext, user: *mut c_void) {
        let f = unsafe { &mut *(user as *mut Formulaire) };
        unsafe {
            f.nom = veka_state_new_string(cx, c"".as_ptr());
            f.email = veka_state_new_string(cx, c"".as_ptr());
            f.mdp = veka_state_new_string(cx, c"".as_ptr());
            f.message = veka_state_new_string(cx, c"Remplissez le formulaire.".as_ptr());
        }
        f.focus = veka_state_new_int(cx, 0);
        f.touches = veka_state_new_int(cx, 0);
    }

    unsafe extern "C" fn body(cx: *mut VekaContext, user: *mut c_void) -> *mut VekaElement {
        let f = unsafe { &*(user as *const Formulaire) };
        let focus = std::ffi::CString::new(format!(
            "Focus : {} · F2 : {}",
            veka_state_get_int(cx, f.focus),
            veka_state_get_int(cx, f.touches)
        ))
        .unwrap();
        unsafe {
            let boutons = [
                veka_keyboard_shortcut(
                    veka_button(c"Effacer".as_ptr(), Some(effacer), user),
                    c"escape".as_ptr(),
                    0,
                ),
                veka_button(c"Valider".as_ptr(), Some(valider), user),
            ];
            let message = veka_text(veka_state_get_string(cx, f.message));
            let lignes = [
                veka_focused(veka_text_field(c"Nom".as_ptr(), f.nom), f.focus, 1),
                veka_focused(veka_text_field(c"E-mail".as_ptr(), f.email), f.focus, 2),
                veka_focused(veka_secure_field(std::ptr::null(), f.mdp), f.focus, 3),
                message,
                veka_text(focus.as_ptr()),
                veka_hstack(12.0, boutons.as_ptr(), boutons.len()),
            ];
            let vue = veka_vstack(12.0, lignes.as_ptr(), lignes.len());
            let vue = veka_on_key_press(vue, c"f2".as_ptr(), Some(compter), user);
            veka_padding(veka_on_submit(vue, Some(valider), user), 24.0)
        }
    }

    fn touche(s: &mut Surface, key: KeyEquivalent) {
        s.handle(InputEvent::Key {
            key,
            modifiers: Modifiers::NONE,
            pressed: true,
            repeat: false,
        });
        s.frame();
    }

    fn taper(s: &mut Surface, texte: &str) {
        for ch in texte.chars() {
            s.handle(InputEvent::Char(ch));
        }
        s.frame();
    }

    #[test]
    fn formulaire_en_c() {
        let mut f = Formulaire {
            nom: std::ptr::null_mut(),
            email: std::ptr::null_mut(),
            mdp: std::ptr::null_mut(),
            message: std::ptr::null_mut(),
            focus: std::ptr::null_mut(),
            touches: std::ptr::null_mut(),
        };
        let user = &mut f as *mut Formulaire as *mut c_void;
        let mut s = Surface::new(component(app::window_view(Some(setup), Some(body), user)));
        s.resize(Size::new(420.0, 400.0), 1.0);
        s.frame();
        let has = |s: &Surface, t: &str| s.texts().iter().any(|x| x == t);
        assert!(has(&s, "Focus : 0 · F2 : 0"), "{:?}", s.texts());

        touche(&mut s, KeyEquivalent::Tab);
        assert!(has(&s, "Focus : 1 · F2 : 0"), "{:?}", s.texts());
        taper(&mut s, "Ana");
        touche(&mut s, KeyEquivalent::Tab);
        taper(&mut s, "ana@exemple.fr");
        touche(&mut s, KeyEquivalent::Tab);
        taper(&mut s, "secret");
        assert!(has(&s, "Focus : 3 · F2 : 0"), "{:?}", s.texts());
        touche(&mut s, KeyEquivalent::F(2));
        touche(&mut s, KeyEquivalent::Enter);
        assert!(has(&s, "Bienvenue, Ana (ana@exemple.fr) !"), "{:?}", s.texts());
        assert!(has(&s, "Focus : 3 · F2 : 1"), "{:?}", s.texts());

        // The focus given by the code: the integer state.
        veka_state_set_int(context(), f.focus, 1);
        s.frame();
        taper(&mut s, " M.");
        touche(&mut s, KeyEquivalent::Enter);
        assert!(has(&s, "Bienvenue, Ana M. (ana@exemple.fr) !"), "{:?}", s.texts());

        touche(&mut s, KeyEquivalent::Escape);
        assert!(has(&s, "Formulaire effacé."), "{:?}", s.texts());
        assert_eq!(texte(context(), f.nom), "");

        // An unknown key is an error, without a panic.
        let e = unsafe {
            veka_on_key_press(
                veka_text(c"x".as_ptr()),
                c"pas une touche".as_ptr(),
                Some(compter),
                user,
            )
        };
        assert!(e.is_null());
        assert!(
            unsafe { CStr::from_ptr(veka_last_error()) }
                .to_str()
                .unwrap()
                .contains("unknown key")
        );
    }
}

/// Scrolling in C: the wheel, then `veka_scroll_to`.
mod liste {
    use super::*;
    use veka_ui::prelude::{ScrollPhase, Vector};

    unsafe extern "C" fn milieu(_cx: *mut VekaContext, _user: *mut c_void) {
        veka_scroll_to(50, veka_unit_point(0.5, 0.5));
    }

    unsafe extern "C" fn body(_cx: *mut VekaContext, user: *mut c_void) -> *mut VekaElement {
        unsafe {
            let mut lignes: Vec<*mut VekaElement> = (0..100)
                .map(|i| {
                    let t = std::ffi::CString::new(format!("Ligne {i}")).unwrap();
                    veka_id(veka_frame(veka_text(t.as_ptr()), 200.0, 40.0), i)
                })
                .collect();
            let contenu = veka_vstack(0.0, lignes.as_mut_ptr(), lignes.len());
            let items = [
                veka_button(c"Ligne 50".as_ptr(), Some(milieu), user),
                veka_frame(
                    veka_scroll_bounce(
                        veka_scroll_indicators(
                            veka_scroll_view(VEKA_SCROLL_VERTICAL, contenu),
                            VekaScrollIndicators::Visible,
                        ),
                        VekaScrollBounce::Never,
                    ),
                    300.0,
                    200.0,
                ),
            ];
            veka_vstack(0.0, items.as_ptr(), items.len())
        }
    }

    #[test]
    fn liste_en_c() {
        let mut s = Surface::new(component(app::window_view(
            None,
            Some(body),
            std::ptr::null_mut(),
        )));
        s.resize(Size::new(300.0, 300.0), 1.0);
        let at = |t: f64| veka_foundation::Instant::from_nanos((t * 1e9) as u64);
        s.frame_at(at(1.0));
        let sv = s.rects_of("ScrollView")[0];
        let premiere = |s: &Surface| {
            s.rects_of("frame")
                .into_iter()
                .find(|r| r.width() == 200.0)
                .unwrap()
        };
        let avant = premiere(&s).y();
        s.set_now(at(1.0));
        s.handle(InputEvent::Scroll {
            position: sv.center(),
            delta: Vector::new(0.0, 80.0),
            phase: ScrollPhase::Wheel,
        });
        let mut t = 1.0;
        for _ in 0..30 {
            t += 1.0 / 60.0;
            s.frame_at(at(t));
        }
        assert!((avant - premiere(&s).y() - 80.0).abs() < 0.5);
        // Without the elastic: going up, it stops dead at 0.
        s.handle(InputEvent::Scroll {
            position: sv.center(),
            delta: Vector::new(0.0, -500.0),
            phase: ScrollPhase::Wheel,
        });
        for _ in 0..60 {
            t += 1.0 / 60.0;
            s.frame_at(at(t));
        }
        assert_eq!(premiere(&s).y(), avant);
        // The button: line 50 in the middle.
        let b = s.rects_of("Button")[0].center();
        for e in [
            InputEvent::PointerDown {
                position: b,
                button: PointerButton::Primary,
            },
            InputEvent::PointerUp {
                position: b,
                button: PointerButton::Primary,
            },
        ] {
            s.handle(e);
        }
        s.frame_at(at(t));
        let l50 = s
            .rects_of("frame")
            .into_iter()
            .filter(|r| r.width() == 200.0)
            .nth(50)
            .unwrap();
        assert!((l50.center().y - sv.center().y).abs() < 1.0, "{l50:?} {sv:?}");
    }
}

mod editeur {
    use super::*;

    struct Notes {
        notes: *mut VekaState,
    }

    unsafe extern "C" fn setup(cx: *mut VekaContext, user: *mut c_void) {
        let n = unsafe { &mut *(user as *mut Notes) };
        n.notes = unsafe { veka_state_new_string(cx, c"".as_ptr()) };
    }

    unsafe extern "C" fn body(cx: *mut VekaContext, user: *mut c_void) -> *mut VekaElement {
        let n = unsafe { &*(user as *const Notes) };
        unsafe {
            let items = [
                veka_frame(veka_text_editor(n.notes), 200.0, 80.0),
                veka_text(veka_state_get_string(cx, n.notes)),
            ];
            veka_vstack(0.0, items.as_ptr(), items.len())
        }
    }

    #[test]
    fn text_editor_en_c() {
        let mut n = Notes {
            notes: std::ptr::null_mut(),
        };
        let mut s = Surface::new(component(app::window_view(
            Some(setup),
            Some(body),
            &mut n as *mut Notes as *mut c_void,
        )));
        s.resize(Size::new(300.0, 300.0), 1.0);
        s.frame();
        let e = s.rects_of("TextEditorFrame")[0];
        assert_eq!((e.width(), e.height()), (200.0, 80.0));
        for ev in [
            InputEvent::PointerDown {
                position: e.center(),
                button: PointerButton::Primary,
            },
            InputEvent::PointerUp {
                position: e.center(),
                button: PointerButton::Primary,
            },
            InputEvent::Char('a'),
            InputEvent::Key {
                key: veka_foundation::Key::Enter,
                modifiers: veka_foundation::Modifiers::NONE,
                pressed: true,
                repeat: false,
            },
            InputEvent::Char('b'),
        ] {
            s.handle(ev);
        }
        s.frame();
        assert!(s.texts().contains(&"a\nb".to_string()), "{:?}", s.texts());
    }

    unsafe extern "C" fn rich_body(cx: *mut VekaContext, user: *mut c_void) -> *mut VekaElement {
        let n = unsafe { &*(user as *const Notes) };
        unsafe {
            let items = [
                veka_frame(crate::keyboard::veka_rich_text_editor(n.notes), 200.0, 80.0),
                veka_text(veka_state_get_string(cx, n.notes)),
            ];
            veka_vstack(0.0, items.as_ptr(), items.len())
        }
    }

    #[test]
    fn rich_text_editor_in_c_writes_markdown() {
        let mut n = Notes {
            notes: std::ptr::null_mut(),
        };
        let mut s = Surface::new(component(app::window_view(
            Some(setup),
            Some(rich_body),
            &mut n as *mut Notes as *mut c_void,
        )));
        s.resize(Size::new(300.0, 300.0), 1.0);
        s.frame();
        let position = s.rects_of("TextEditorFrame")[0].center();
        let button = PointerButton::Primary;
        s.handle(InputEvent::PointerDown { position, button });
        s.handle(InputEvent::PointerUp { position, button });
        s.frame();
        s.handle(InputEvent::Char('a'));
        s.frame();
        assert!(s.texts().contains(&"a".to_string()), "{:?}", s.texts());
    }
}

mod paresseux {
    use super::*;

    unsafe extern "C" fn ligne(_cx: *mut VekaContext, i: usize, _user: *mut c_void) -> *mut VekaElement {
        let t = std::ffi::CString::new(format!("Ligne {i}")).unwrap();
        unsafe { veka_frame(veka_text(t.as_ptr()), 200.0, 40.0) }
    }

    unsafe extern "C" fn body(_cx: *mut VekaContext, _user: *mut c_void) -> *mut VekaElement {
        unsafe {
            let items = [veka_for_each(100_000, Some(ligne), std::ptr::null_mut())];
            veka_scroll_view(
                VEKA_SCROLL_VERTICAL,
                veka_lazy_vstack(0.0, items.as_ptr(), items.len()),
            )
        }
    }

    #[test]
    fn lazy_vstack_en_c() {
        let mut s = Surface::new(component(app::window_view(
            None,
            Some(body),
            std::ptr::null_mut(),
        )));
        s.resize(Size::new(300.0, 200.0), 1.0);
        s.frame();
        let n = s.texts().iter().filter(|t| t.starts_with("Ligne")).count();
        assert!(n > 0 && n <= 20, "{n} lignes construites");
        s.handle(InputEvent::Key {
            key: veka_foundation::Key::End,
            modifiers: veka_foundation::Modifiers::NONE,
            pressed: true,
            repeat: false,
        });
        let mut t = 1.0;
        for _ in 0..90 {
            t += 1.0 / 60.0;
            s.frame_at(veka_foundation::Instant::from_nanos((t * 1e9) as u64));
        }
        assert!(s.texts().contains(&"Ligne 99999".to_string()), "{:?}", s.texts());
    }

    thread_local! {
        static CHOIX: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
        static EFFACES: std::cell::RefCell<Vec<i64>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    unsafe extern "C" fn fruit(_cx: *mut VekaContext, i: usize, _user: *mut c_void) -> *mut VekaElement {
        let t = std::ffi::CString::new(["Pomme", "Poire", "Kiwi"][i]).unwrap();
        unsafe { veka_id(veka_text(t.as_ptr()), 10 + i as i64) }
    }

    unsafe extern "C" fn efface(_cx: *mut VekaContext, ids: *const i64, n: usize, _u: *mut c_void) {
        let ids = unsafe { std::slice::from_raw_parts(ids, n) };
        EFFACES.with(|e| e.borrow_mut().extend_from_slice(ids));
    }

    unsafe extern "C" fn liste(cx: *mut VekaContext, _user: *mut c_void) -> *mut VekaElement {
        unsafe {
            let choix = veka_state_new_int(cx, -1);
            CHOIX.with(|c| c.set(choix as usize));
            let rows = [veka_for_each(3, Some(fruit), std::ptr::null_mut())];
            let sections = [veka_section(
                c"Fruits".as_ptr(),
                c"3 fruits".as_ptr(),
                rows.as_ptr(),
                1,
            )];
            let l = veka_list(choix, sections.as_ptr(), 1);
            veka_on_delete(
                veka_list_style(l, VekaListStyle::Inset),
                Some(efface),
                std::ptr::null_mut(),
            )
        }
    }

    #[test]
    fn list_en_c() {
        let mut s = Surface::new(component(app::window_view(
            None,
            Some(liste),
            std::ptr::null_mut(),
        )));
        s.resize(Size::new(300.0, 300.0), 1.0);
        s.frame();
        let t = s.texts();
        assert!(
            t.contains(&"Fruits".to_string()) && t.contains(&"3 fruits".to_string()),
            "{t:?}"
        );
        let p = s.rects_of("ListRow")[1].center();
        s.handle(InputEvent::PointerDown {
            position: p,
            button: PointerButton::Primary,
        });
        s.handle(InputEvent::PointerUp {
            position: p,
            button: PointerButton::Primary,
        });
        s.frame();
        let choix = CHOIX.with(|c| c.get()) as *mut VekaState;
        assert_eq!(veka_state_get_int(std::ptr::null_mut(), choix), 11);
        s.handle(InputEvent::Key {
            key: veka_foundation::Key::Delete,
            modifiers: veka_foundation::Modifiers::NONE,
            pressed: true,
            repeat: false,
        });
        assert_eq!(EFFACES.with(|e| e.borrow().clone()), vec![11]);
        s.frame();
        assert_eq!(veka_state_get_int(std::ptr::null_mut(), choix), -1);
    }
}

mod controles {
    use super::*;

    thread_local! {
        static ETATS: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new((0, 0)) };
    }

    unsafe extern "C" fn body(cx: *mut VekaContext, _user: *mut c_void) -> *mut VekaElement {
        unsafe {
            let on = veka_state_new_bool(cx, false);
            let choix = veka_state_new_int(cx, 0);
            ETATS.with(|e| e.set((on as usize, choix as usize)));
            let labels = [c"A".as_ptr(), c"B".as_ptr(), c"C".as_ptr()];
            let items = [
                veka_toggle(c"Wi-Fi".as_ptr(), on),
                veka_divider(),
                veka_picker(
                    c"Lettre".as_ptr(),
                    choix,
                    labels.as_ptr(),
                    3,
                    VekaPickerStyle::Segmented,
                ),
            ];
            veka_vstack(8.0, items.as_ptr(), items.len())
        }
    }

    fn clic(s: &mut Surface, p: veka_ui::Point) {
        s.handle(InputEvent::PointerDown {
            position: p,
            button: PointerButton::Primary,
        });
        s.handle(InputEvent::PointerUp {
            position: p,
            button: PointerButton::Primary,
        });
        s.frame();
    }

    #[test]
    fn controles_en_c() {
        let mut s = Surface::new(component(app::window_view(
            None,
            Some(body),
            std::ptr::null_mut(),
        )));
        s.resize(Size::new(300.0, 200.0), 1.0);
        s.frame();
        let (on, choix) = ETATS.with(|e| e.get());
        let (on, choix) = (on as *mut VekaState, choix as *mut VekaState);
        assert_eq!(s.rects_of("Divider").len(), 1);
        let t = s.rects_of("Toggle")[0];
        clic(&mut s, t.center());
        assert!(veka_state_get_bool(std::ptr::null_mut(), on));
        let p = s.rects_of("Picker")[0];
        clic(&mut s, veka_ui::Point::new(p.max_x() - 5.0, p.center().y));
        assert_eq!(veka_state_get_int(std::ptr::null_mut(), choix), 2);
    }
}

mod interrupteur_mixte_en_c {
    use super::*;

    thread_local! {
        static ETAT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }

    unsafe extern "C" fn body(cx: *mut VekaContext, _user: *mut c_void) -> *mut VekaElement {
        unsafe {
            let on = veka_state_new_bool(cx, false);
            ETAT.with(|e| e.set(on as usize));
            veka_toggle_mixed(veka_toggle(c"Sélection".as_ptr(), on), true)
        }
    }

    #[test]
    fn mixte_dessine_un_tiret_et_bascule() {
        let mut s = Surface::new(component(app::window_view(
            None,
            Some(body),
            std::ptr::null_mut(),
        )));
        s.resize(Size::new(300.0, 200.0), 1.0);
        s.frame();
        let tirets = s
            .draw_list()
            .commands
            .iter()
            .filter(|c| {
                matches!(c, veka_graphics::DrawCommand::FillShape { rect, .. }
                    if (rect.width() - 10.0).abs() < 0.01 && (rect.height() - 2.0).abs() < 0.01)
            })
            .count();
        assert_eq!(tirets, 1);
        let on = ETAT.with(|e| e.get()) as *mut VekaState;
        let t = s.rects_of("Toggle")[0];
        let p = t.center();
        s.handle(InputEvent::PointerDown {
            position: p,
            button: PointerButton::Primary,
        });
        s.handle(InputEvent::PointerUp {
            position: p,
            button: PointerButton::Primary,
        });
        s.frame();
        assert!(veka_state_get_bool(std::ptr::null_mut(), on));
    }
}

mod panneaux {
    use super::*;

    thread_local! {
        static OUVERT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }

    /// The names of the tree's nodes: 0 `src`, 1 `main.vk` (in `src`), 2 `LISEZMOI`.
    unsafe extern "C" fn ligne(_cx: *mut VekaContext, i: usize, _user: *mut c_void) -> *mut VekaElement {
        let noms = [c"src", c"main.vk", c"LISEZMOI"];
        unsafe { veka_text(noms[i].as_ptr()) }
    }

    unsafe extern "C" fn body(cx: *mut VekaContext, _user: *mut c_void) -> *mut VekaElement {
        unsafe {
            let ouvert = veka_state_new_bool(cx, false);
            OUVERT.with(|o| o.set(ouvert as usize));
            let parents = [-1i32, 0, -1];
            let gauche = [veka_text(c"Gauche".as_ptr())];
            let droite = [veka_disclosure_group(
                c"Dossier".as_ptr(),
                ouvert,
                veka_text(c"dedans".as_ptr()),
            )];
            let panneaux = [
                veka_modifier_flex(veka_vstack(0.0, gauche.as_ptr(), 1)),
                veka_vstack(0.0, droite.as_ptr(), 1),
                veka_outline_group(parents.as_ptr(), parents.len(), Some(ligne), std::ptr::null_mut()),
            ];
            veka_hsplit_view(panneaux.as_ptr(), panneaux.len())
        }
    }

    /// `.frame(minWidth: 80)` through the schema.
    unsafe fn veka_modifier_flex(e: *mut VekaElement) -> *mut VekaElement {
        let params = [VekaParam {
            name: c"minWidth".as_ptr(),
            value: veka_number(80.0),
        }];
        unsafe { veka_modifier(e, c"frame".as_ptr(), params.as_ptr(), params.len()) }
    }

    fn clic(s: &mut Surface, p: veka_ui::Point) {
        s.handle(InputEvent::PointerDown {
            position: p,
            button: PointerButton::Primary,
        });
        s.handle(InputEvent::PointerUp {
            position: p,
            button: PointerButton::Primary,
        });
        s.frame();
    }

    #[test]
    fn panneaux_en_c() {
        let mut s = Surface::new(component(app::window_view(
            None,
            Some(body),
            std::ptr::null_mut(),
        )));
        s.resize(Size::new(600.0, 300.0), 1.0);
        s.frame();
        assert_eq!(s.rects_of("HSplitView").len(), 1);
        assert_eq!(
            s.texts(),
            vec!["Gauche", "Dossier", "src", "LISEZMOI"],
            "le groupe est replié et l'arbre n'a que ses racines"
        );
        let ouvert = OUVERT.with(|o| o.get()) as *mut VekaState;
        // A click on the header of the group changes the bound state.
        let titre = s.rects_of("Text")[1].center();
        clic(&mut s, titre);
        assert!(veka_state_get_bool(std::ptr::null_mut(), ouvert));
        assert!(s.texts().contains(&"dedans".to_string()));
        // The chevron of `src` unfolds `main.vk`.
        let chevron = s.rects_of("SystemImage")[1].center();
        clic(&mut s, chevron);
        assert!(s.texts().contains(&"main.vk".to_string()), "{:?}", s.texts());
    }
}

mod menus {
    use super::*;

    thread_local! {
        static DERNIER: std::cell::Cell<i64> = const { std::cell::Cell::new(0) };
        static ONGLET: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }

    unsafe extern "C" fn ouvrir(_cx: *mut VekaContext, _user: *mut c_void) {
        DERNIER.with(|d| d.set(1));
    }

    unsafe extern "C" fn quitter(_cx: *mut VekaContext, _user: *mut c_void) {
        DERNIER.with(|d| d.set(2));
    }

    unsafe extern "C" fn body(cx: *mut VekaContext, _user: *mut c_void) -> *mut VekaElement {
        unsafe {
            let onglet = veka_state_new_int(cx, 0);
            ONGLET.with(|o| o.set(onglet as usize));
            let lignes = [
                veka_button(c"Ouvrir".as_ptr(), Some(ouvrir), std::ptr::null_mut()),
                veka_divider(),
                veka_button(c"Quitter".as_ptr(), Some(quitter), std::ptr::null_mut()),
            ];
            let menu = veka_menu(c"Fichier".as_ptr(), lignes.as_ptr(), lignes.len());
            let outils = [menu, veka_spacer()];
            let titres = [c"Un".as_ptr(), c"Deux".as_ptr()];
            let contenus = [veka_text(c"premier".as_ptr()), veka_text(c"second".as_ptr())];
            let onglets = veka_tab_view(onglet, titres.as_ptr(), contenus.as_ptr(), contenus.len());
            let droit = [veka_button(
                c"Renommer".as_ptr(),
                Some(ouvrir),
                std::ptr::null_mut(),
            )];
            veka_toolbar(
                veka_context_menu(onglets, droit.as_ptr(), droit.len()),
                outils.as_ptr(),
                outils.len(),
            )
        }
    }

    fn clic(s: &mut Surface, p: veka_ui::Point, button: PointerButton) {
        s.handle(InputEvent::PointerMoved { position: p });
        s.handle(InputEvent::PointerDown { position: p, button });
        s.handle(InputEvent::PointerUp { position: p, button });
        s.frame();
    }

    #[test]
    fn menus_et_onglets_en_c() {
        let mut s = Surface::new(component(app::window_view(
            None,
            Some(body),
            std::ptr::null_mut(),
        )));
        s.resize(Size::new(500.0, 300.0), 1.0);
        s.frame();
        assert!(s.texts().contains(&"premier".to_string()), "{:?}", s.texts());
        // The menu of the toolbar runs the action of its row.
        let bouton = s.rects_of("Picker")[0].center();
        clic(&mut s, bouton, PointerButton::Primary);
        let lignes: Vec<_> = s
            .rects_of("MenuItem")
            .into_iter()
            .filter(|r| r.width() > 0.0)
            .collect();
        assert_eq!(lignes.len(), 2);
        clic(&mut s, lignes[1].center(), PointerButton::Primary);
        assert_eq!(DERNIER.with(|d| d.get()), 2);
        // A click on the title of the second tab changes the state.
        let i = s.texts().iter().position(|t| t == "Deux").unwrap();
        let titre = s.rects_of("Text")[i].center();
        clic(&mut s, titre, PointerButton::Primary);
        let onglet = ONGLET.with(|o| o.get()) as *mut VekaState;
        assert_eq!(veka_state_get_int(std::ptr::null_mut(), onglet), 1);
        assert!(s.texts().contains(&"second".to_string()));
        // A right click on the view opens its menu.
        clic(
            &mut s,
            veka_ui::Point::new(250.0, 200.0),
            PointerButton::Secondary,
        );
        let lignes: Vec<_> = s
            .rects_of("MenuItem")
            .into_iter()
            .filter(|r| r.width() > 0.0)
            .collect();
        assert_eq!(lignes.len(), 1);
        clic(&mut s, lignes[0].center(), PointerButton::Primary);
        assert_eq!(DERNIER.with(|d| d.get()), 1);
    }
}

mod presentations {
    use super::*;

    thread_local! {
        static VU: std::cell::Cell<(i64, i64)> = const { std::cell::Cell::new((0, 0)) };
        static OUVERT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }

    unsafe extern "C" fn curseur(
        _cx: *mut VekaContext,
        line: i64,
        column: i64,
        _offset: i64,
        _x: f32,
        _y: f32,
        _w: f32,
        _h: f32,
        _user: *mut c_void,
    ) {
        VU.with(|v| v.set((line, column)));
    }

    unsafe extern "C" fn body(cx: *mut VekaContext, _user: *mut c_void) -> *mut VekaElement {
        unsafe {
            let ouvert = veka_state_new_bool(cx, true);
            OUVERT.with(|o| o.set(ouvert as usize));
            let texte = veka_state_new_string(cx, c"".as_ptr());
            let editeur = veka_on_cursor_change(veka_text_editor(texte), Some(curseur), std::ptr::null_mut());
            let feuille = veka_text(c"Dans la feuille".as_ptr());
            veka_sheet(editeur, ouvert, feuille)
        }
    }

    #[test]
    fn feuille_et_curseur_en_c() {
        let mut s = Surface::new(component(app::window_view(
            None,
            Some(body),
            std::ptr::null_mut(),
        )));
        s.resize(Size::new(400.0, 300.0), 1.0);
        s.frame();
        assert!(s.rects_of("Sheet")[0].width() > 0.0, "ouverte au départ");
        let ouvert = OUVERT.with(|o| o.get()) as *mut VekaState;
        s.handle(InputEvent::Key {
            key: veka_ui::prelude::KeyEquivalent::Escape,
            modifiers: veka_ui::prelude::Modifiers::NONE,
            pressed: true,
            repeat: false,
        });
        s.frame();
        assert!(!veka_state_get_bool(std::ptr::null_mut(), ouvert));
        // The cursor of the TextEditor is reported.
        let zone = s.rects_of("TextEditor")[0];
        let p = veka_ui::Point::new(zone.x() + 5.0, zone.y() + 5.0);
        s.handle(InputEvent::PointerDown {
            position: p,
            button: PointerButton::Primary,
        });
        s.handle(InputEvent::PointerUp {
            position: p,
            button: PointerButton::Primary,
        });
        s.handle(InputEvent::Char('x'));
        s.frame();
        assert_eq!(VU.with(|v| v.get()), (1, 2));
    }
}

mod couleur {
    use super::*;

    thread_local! {
        static COULEUR: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }

    unsafe extern "C" fn body(cx: *mut VekaContext, _user: *mut c_void) -> *mut VekaElement {
        unsafe {
            let c = veka_state_new_color(cx, veka_rgb(0.0, 0.0, 1.0));
            COULEUR.with(|o| o.set(c as usize));
            veka_color_picker(c"Fond".as_ptr(), c, true)
        }
    }

    #[test]
    fn selecteur_de_couleur_en_c() {
        let mut s = Surface::new(component(app::window_view(
            None,
            Some(body),
            std::ptr::null_mut(),
        )));
        s.resize(Size::new(400.0, 500.0), 1.0);
        s.frame();
        let pastille = s.rects_of("frame")[0].center();
        s.handle(InputEvent::PointerDown {
            position: pastille,
            button: PointerButton::Primary,
        });
        s.handle(InputEvent::PointerUp {
            position: pastille,
            button: PointerButton::Primary,
        });
        s.frame();
        let cases: Vec<_> = s
            .rects_of("RoundedRectangle")
            .into_iter()
            .filter(|r| (r.width() - 24.0).abs() < 0.5)
            .collect();
        assert_eq!(cases.len(), 12);
        let p = cases[0].center();
        s.handle(InputEvent::PointerDown {
            position: p,
            button: PointerButton::Primary,
        });
        s.handle(InputEvent::PointerUp {
            position: p,
            button: PointerButton::Primary,
        });
        s.frame();
        let c = COULEUR.with(|o| o.get()) as *mut VekaState;
        let couleur = veka_state_get_color(std::ptr::null_mut(), c);
        assert!(couleur.r > 0.9 && couleur.b < 0.3, "{couleur:?}");
    }
}

mod images {
    use super::*;

    unsafe extern "C" fn body(_cx: *mut VekaContext, _user: *mut c_void) -> *mut VekaElement {
        unsafe {
            let pixels = [255u8; 8 * 4 * 4];
            let image = veka_image_rgba(8, 4, pixels.as_ptr());
            let image = crate::host::veka_image_texture_filter(image, crate::host::VekaFilter::Nearest);
            veka_modifier(image, c"scaledToFit".as_ptr(), std::ptr::null(), 0)
        }
    }

    #[test]
    fn image_en_c() {
        let mut s = Surface::new(component(app::window_view(
            None,
            Some(body),
            std::ptr::null_mut(),
        )));
        s.resize(Size::new(200.0, 100.0), 1.0);
        let n = s
            .frame()
            .commands
            .iter()
            .filter(|c| {
                matches!(
                    c,
                    veka_graphics::DrawCommand::Image {
                        filter: veka_graphics::ImageFilter::Nearest,
                        ..
                    }
                )
            })
            .count();
        assert_eq!(n, 1);
        // Too many or too few pixels are refused; an unknown format too.
        unsafe {
            assert!(veka_image_decode(b"GIF89a".as_ptr(), 6).is_null());
            assert!(veka_image_rgba(1, 1, std::ptr::null()).is_null());
        }
    }
}

mod behind_the_window {
    use super::*;

    #[test]
    fn a_picture_behind_the_window_in_c() {
        unsafe {
            let pixels = [255u8; 4];
            let frame = crate::grid::VekaRect {
                x: 10.0,
                y: 20.0,
                width: 400.0,
                height: 300.0,
            };
            let picture = veka_image_rgba(1, 1, pixels.as_ptr());
            let e = crate::live::veka_behind_window(veka_rectangle(), picture, frame);
            let mut s = Surface::new(take(e).unwrap());
            s.resize(Size::new(200.0, 100.0), 1.0);
            let rect = s.frame().behind.as_ref().map(|b| b.rect);
            assert_eq!(rect, Some(veka_ui::Rect::new(10.0, 20.0, 400.0, 300.0)));
            // Not an image.
            let e = crate::live::veka_behind_window(veka_rectangle(), veka_rectangle(), frame);
            assert!(e.is_null());
        }
    }
}

mod host_mode {
    use super::*;

    thread_local! {
        static CLICS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
        static ZONE: std::cell::Cell<[f32; 4]> = const { std::cell::Cell::new([0.0; 4]) };
    }

    unsafe extern "C" fn clic(_cx: *mut VekaContext, _user: *mut c_void) {
        CLICS.with(|c| c.set(c.get() + 1));
    }

    unsafe extern "C" fn zone(x: f32, y: f32, w: f32, h: f32, _user: *mut c_void) {
        ZONE.with(|z| z.set([x, y, w, h]));
    }

    unsafe extern "C" fn body(_cx: *mut VekaContext, _user: *mut c_void) -> *mut VekaElement {
        unsafe {
            let jeu = veka_host_passthrough(
                veka_frame(veka_fill(veka_rectangle(), veka_rgb(0.0, 0.0, 0.0)), 200.0, 200.0),
                Some(zone),
                std::ptr::null_mut(),
            );
            let bouton = veka_frame(
                veka_button(c"Clic".as_ptr(), Some(clic), std::ptr::null_mut()),
                100.0,
                40.0,
            );
            let enfants = [bouton, jeu];
            veka_hstack(0.0, enfants.as_ptr(), enfants.len())
        }
    }

    fn event(kind: VekaHostEventKind, x: f32, y: f32) -> VekaHostEvent {
        VekaHostEvent {
            kind,
            x,
            y,
            button: 0,
            dx: 0.0,
            dy: 0.0,
            phase: 0,
            key: 0,
            modifiers: 0,
            repeat: false,
            character: 0,
        }
    }

    #[test]
    fn a_host_from_c() {
        // `setup` is optional: a body alone is enough.
        unsafe {
            let host = veka_host_new(std::ptr::null_mut(), None, Some(body), std::ptr::null_mut());
            if host.is_null() {
                // No GPU on this machine.
                return;
            }
            assert_eq!(veka_host_resize(host, 400.0, 300.0, 1.0), 0);
            let (mut w, mut h) = (0u32, 0u32);
            assert_eq!(veka_host_pixel_size(host, &mut w, &mut h), 0);
            assert_eq!((w, h), (400, 300));
            let mut pixels = vec![0u8; (w * h * 4) as usize];
            // The buffer must be big enough.
            assert_eq!(
                veka_host_render_rgba(
                    host,
                    0.0,
                    pixels.as_mut_ptr(),
                    16,
                    std::ptr::null_mut(),
                    std::ptr::null_mut()
                ),
                -1
            );
            assert_eq!(
                veka_host_render_rgba(host, 0.0, pixels.as_mut_ptr(), pixels.len(), &mut w, &mut h),
                1
            );
            // At rest: nothing to draw.
            assert_eq!(veka_host_needs_frame(host), 0);
            assert_eq!(
                veka_host_render_rgba(host, 1.0, pixels.as_mut_ptr(), pixels.len(), &mut w, &mut h),
                0
            );
            // The zone knows where it is: to the right of the 100-point button.
            let z = ZONE.with(|z| z.get());
            assert_eq!(z[2], 200.0);
            let (bx, by) = (z[0] - 50.0, z[1] + 100.0);
            let mut e = event(VekaHostEventKind::PointerMoved, bx, by);
            assert_eq!(veka_host_event(host, &e), VEKA_TAKEN_POINTER);
            e = event(VekaHostEventKind::PointerMoved, z[0] + 100.0, z[1] + 100.0);
            assert_eq!(veka_host_event(host, &e), 0);
            e = event(VekaHostEventKind::PointerDown, bx, by);
            assert_eq!(veka_host_event(host, &e), VEKA_TAKEN_POINTER);
            e = event(VekaHostEventKind::PointerUp, bx, by);
            assert_eq!(veka_host_event(host, &e), VEKA_TAKEN_POINTER);
            assert_eq!(CLICS.with(|c| c.get()), 1);
            assert_eq!(veka_host_wants(host) & VEKA_TAKEN_KEYBOARD, 0);
            assert_eq!(veka_host_cursor(host), VekaCursor::Arrow);
            veka_host_free(host);
        }
    }

    #[test]
    fn opengl_needs_a_loader() {
        unsafe {
            assert!(veka_gpu_from_opengl(None, std::ptr::null_mut()).is_null());
            assert!(!veka_last_error().is_null());
        }
    }
}

mod commandes_de_fenetre_hote {
    use super::*;

    thread_local! {
        static COMMANDES: std::cell::RefCell<Vec<VekaWindowCommand>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    unsafe extern "C" fn commande(c: VekaWindowCommand, _user: *mut c_void) {
        COMMANDES.with(|v| v.borrow_mut().push(c));
    }

    unsafe extern "C" fn body(_cx: *mut VekaContext, _user: *mut c_void) -> *mut VekaElement {
        unsafe {
            let enfants = [veka_title_bar(c"Éditeur".as_ptr()), veka_spacer()];
            veka_vstack(0.0, enfants.as_ptr(), enfants.len())
        }
    }

    fn event(kind: VekaHostEventKind, x: f32, y: f32) -> VekaHostEvent {
        VekaHostEvent {
            kind,
            x,
            y,
            button: 0,
            dx: 0.0,
            dy: 0.0,
            phase: 0,
            key: 0,
            modifiers: 0,
            repeat: false,
            character: 0,
        }
    }

    #[test]
    fn la_barre_de_titre_pilote_la_fenetre_de_l_hote() {
        unsafe {
            let host = veka_host_new(std::ptr::null_mut(), None, Some(body), std::ptr::null_mut());
            if host.is_null() {
                // No GPU on this machine.
                return;
            }
            assert_eq!(veka_host_resize(host, 600.0, 300.0, 1.0), 0);
            assert_eq!(
                veka_host_set_window_command_callback(host, Some(commande), std::ptr::null_mut()),
                0
            );
            assert_eq!(veka_host_set_window_maximized(host, false), 0);
            let (mut w, mut h) = (0u32, 0u32);
            veka_host_pixel_size(host, &mut w, &mut h);
            let mut pixels = vec![0u8; (w * h * 4) as usize];
            let mut t = 0.0;
            let mut draw = |t: &mut f64| {
                *t += 1.0;
                veka_host_render_rgba(host, *t, pixels.as_mut_ptr(), pixels.len(), &mut w, &mut h);
            };
            draw(&mut t);
            // Below the bar: nothing for the window.
            assert_eq!(
                veka_host_window_region_at(host, 300.0, 200.0),
                VekaWindowRegion::None
            );
            // The bar moves the window; its buttons are window buttons.
            let mut drag = false;
            let mut controles: Vec<f32> = Vec::new();
            let mut x = 0.5;
            while x < 600.0 {
                match veka_host_window_region_at(host, x, 12.0) {
                    VekaWindowRegion::Drag => drag = true,
                    VekaWindowRegion::Control => controles.push(x),
                    _ => {}
                }
                x += 1.0;
            }
            assert!(drag);
            // The three buttons (side by side or apart): the first, middle and last third of their span,
            // each a button.
            let (debut, fin) = (controles[0], *controles.last().unwrap());
            let pas = (fin - debut) / 3.0;
            for i in 0..3 {
                let cx = debut + pas * (i as f32 + 0.5);
                assert_eq!(
                    veka_host_window_region_at(host, cx, 12.0),
                    VekaWindowRegion::Control
                );
                veka_host_event(host, &event(VekaHostEventKind::PointerMoved, cx, 12.0));
                veka_host_event(host, &event(VekaHostEventKind::PointerDown, cx, 12.0));
                veka_host_event(host, &event(VekaHostEventKind::PointerUp, cx, 12.0));
                draw(&mut t);
            }
            let mut recues = COMMANDES.with(|v| v.borrow().clone());
            recues.sort_by_key(|c| *c as u32);
            // The green button of macOS goes full screen; elsewhere the middle button maximizes.
            let zoom = if cfg!(target_os = "macos") {
                VekaWindowCommand::ToggleFullscreen
            } else {
                VekaWindowCommand::ToggleMaximize
            };
            let mut attendues = vec![VekaWindowCommand::Minimize, zoom, VekaWindowCommand::Close];
            attendues.sort_by_key(|c| *c as u32);
            assert_eq!(recues, attendues);
            // The host's state reaches the views.
            assert_eq!(veka_host_set_window_maximized(host, true), 0);
            draw(&mut t);
            veka_host_free(host);
        }
    }
}

mod modifiers_de_layout_en_c {
    use super::*;

    unsafe extern "C" fn body(_cx: *mut VekaContext, _user: *mut c_void) -> *mut VekaElement {
        unsafe {
            let carte = veka_overlay(
                veka_frame(veka_rectangle(), 100.0, 50.0),
                veka_frame(veka_circle(), 10.0, 10.0),
                VekaAlignment2d::TopTrailing,
            );
            let fond = veka_background_view(
                veka_frame(veka_rectangle(), 40.0, 40.0),
                veka_capsule(),
                VekaAlignment2d::Center,
            );
            let masque = veka_mask(
                veka_frame(veka_rectangle(), 40.0, 40.0),
                veka_ellipse(),
                VekaAlignment2d::Center,
            );
            let coin = veka_frame_alignment(
                veka_frame(veka_frame(veka_rounded_rect(2.0), 10.0, 10.0), 100.0, 100.0),
                VekaAlignment2d::BottomTrailing,
            );
            let place = veka_z_index(
                veka_layout_priority(
                    veka_fixed_size(veka_position(veka_rectangle(), 5.0, 5.0), false, true),
                    1.0,
                ),
                2.0,
            );
            let enfants = [carte, fond, masque, coin, place];
            veka_vstack(0.0, enfants.as_ptr(), enfants.len())
        }
    }

    #[test]
    fn les_modifiers_de_layout_en_c() {
        let mut s = Surface::new(component(app::window_view(
            None,
            Some(body),
            std::ptr::null_mut(),
        )));
        s.resize(Size::new(300.0, 600.0), 1.0);
        s.frame();
        let o = s.rects_of("overlay")[0];
        let c = s.rects_of("Circle")[0];
        assert!(
            (c.max_x() - o.max_x()).abs() < 0.5 && (c.y() - o.y()).abs() < 0.5,
            "{c:?} / {o:?}"
        );
        assert_eq!(s.rects_of("background").len(), 1);
        assert_eq!(s.rects_of("mask").len(), 1);
        let r = s.rects_of("RoundedRectangle")[0];
        let f = s.rects_of("frame");
        let outer = f
            .iter()
            .find(|f| (f.width() - 100.0).abs() < 0.5 && (f.height() - 100.0).abs() < 0.5)
            .unwrap();
        assert!((r.max_x() - outer.max_x()).abs() < 0.5 && (r.max_y() - outer.max_y()).abs() < 0.5);
        for name in ["zIndex", "layoutPriority", "fixedSize", "position"] {
            assert_eq!(s.rects_of(name).len(), 1, "{name}");
        }
        // A NULL view: an error, no element.
        assert!(
            unsafe { veka_overlay(veka_rectangle(), std::ptr::null_mut(), VekaAlignment2d::Center) }
                .is_null()
        );
    }
}

mod curseur_par_zone_en_c {
    use super::*;

    /// Left half: four arrows; right half: the default cursor.
    unsafe extern "C" fn pick(x: f32, _y: f32, _user: *mut c_void) -> u32 {
        if x < 50.0 {
            VekaCursor::ResizeAll as u32
        } else {
            VEKA_CURSOR_DEFAULT
        }
    }

    unsafe extern "C" fn body(_cx: *mut VekaContext, _user: *mut c_void) -> *mut VekaElement {
        unsafe {
            veka_cursor_at(
                veka_frame(veka_rectangle(), 100.0, 100.0),
                Some(pick),
                std::ptr::null_mut(),
            )
        }
    }

    #[test]
    fn le_rappel_choisit_le_curseur() {
        let mut s = Surface::new(component(app::window_view(
            None,
            Some(body),
            std::ptr::null_mut(),
        )));
        s.resize(Size::new(300.0, 200.0), 1.0);
        s.frame();
        let r = s.rects_of("cursorAt")[0];
        let mut at = |x: f32| {
            s.handle(InputEvent::PointerMoved {
                position: veka_ui::Point::new(r.x() + x, r.center().y),
            });
            s.frame();
            cursor_of(s.cursor())
        };
        assert_eq!(at(10.0), VekaCursor::ResizeAll);
        assert_eq!(at(90.0), VekaCursor::Arrow);
        // NULL function: an error, no element.
        assert!(unsafe { veka_cursor_at(veka_rectangle(), None, std::ptr::null_mut()) }.is_null());
    }

    #[test]
    fn chaque_forme_fait_l_aller_retour() {
        for c in 0..12u32 {
            let cursor = host::cursor_from(c).unwrap();
            assert_eq!(cursor_of(cursor) as u32, c);
        }
        assert!(host::cursor_from(VEKA_CURSOR_DEFAULT).is_none());
        assert!(host::cursor_from(12).is_none());
    }
}

mod canvas_en_c {
    use std::ffi::c_void;

    use veka_graphics::DrawCommand;
    use veka_ui::{Size, Surface};

    use super::super::*;

    struct Dessin {
        courbe: *mut VekaPath,
    }

    unsafe extern "C" fn dessine(ctx: *mut VekaCanvasCtx, width: f32, height: f32, user: *mut c_void) {
        let d = unsafe { &*(user as *const Dessin) };
        unsafe {
            let fond = veka_path_rect(0.0, 0.0, width, height);
            veka_canvas_fill(ctx, fond, veka_rgb(0.1, 0.1, 0.1), VekaFillRule::NonZero);
            veka_path_free(fond);
            let dash = [6.0f32, 3.0];
            let mut style = veka_stroke_style(2.0);
            style.cap = VekaLineCap::Round;
            style.dash = dash.as_ptr();
            style.dash_count = dash.len();
            veka_canvas_begin_layer(ctx, 0.5);
            veka_canvas_translate(ctx, 10.0, 0.0);
            veka_canvas_stroke(ctx, d.courbe, veka_rgb(1.0, 0.5, 0.0), &style);
            veka_canvas_end_layer(ctx);
            veka_canvas_text(ctx, c"0.5".as_ptr(), 4.0, 4.0);
            // Left open: the canvas closes it.
            veka_canvas_begin_layer(ctx, 1.0);
            veka_canvas_rotate(ctx, 45.0);
        }
    }

    #[test]
    fn un_canvas_en_c() {
        unsafe {
            let courbe = veka_path_new();
            veka_path_move_to(courbe, 0.0, 50.0);
            veka_path_cubic_to(courbe, 30.0, 0.0, 60.0, 100.0, 100.0, 50.0);
            let d = Dessin { courbe };
            let e = veka_canvas(Some(dessine), &d as *const Dessin as *mut c_void);
            let mut s = Surface::new(take(e).unwrap());
            s.resize(Size::new(200.0, 100.0), 1.0);
            let c = s.frame().commands.clone();
            assert_eq!(
                c.iter()
                    .filter(|c| matches!(c, DrawCommand::FillPath { .. }))
                    .count(),
                1
            );
            let stroke = c.iter().find_map(|c| match c {
                DrawCommand::StrokePath { style, .. } => Some(style.clone()),
                _ => None,
            });
            assert_eq!(stroke.map(|s| s.dash), Some(vec![6.0, 3.0]));
            assert!(c.iter().any(|c| matches!(c, DrawCommand::PushGroup { .. })));
            assert!(c.iter().any(|c| matches!(c, DrawCommand::Glyphs(_))));
            let count = |f: fn(&DrawCommand) -> bool| c.iter().filter(|c| f(c)).count();
            assert_eq!(
                count(|c| matches!(c, DrawCommand::PushTransform(_))),
                count(|c| matches!(c, DrawCommand::PopTransform))
            );
            assert_eq!(
                count(|c| matches!(c, DrawCommand::PushGroup { .. })),
                count(|c| matches!(c, DrawCommand::PopGroup))
            );
            assert!(veka_canvas(None, std::ptr::null_mut()).is_null());
            veka_path_free(courbe);
        }
    }
}

mod gestes_en_c {
    use std::cell::RefCell;
    use std::ffi::c_void;

    use veka_ui::{InputEvent, Point, PointerButton, Size, Surface};

    use super::super::*;

    thread_local! {
        static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    fn log(s: String) {
        LOG.with(|l| l.borrow_mut().push(s));
    }

    unsafe extern "C" fn glisse(_cx: *mut VekaContext, v: *const VekaDragValue, _u: *mut c_void) {
        let v = unsafe { &*v };
        log(format!("drag {} {}", v.translation_x, v.translation_y));
    }

    unsafe extern "C" fn fini(_cx: *mut VekaContext, v: *const VekaDragValue, _u: *mut c_void) {
        let v = unsafe { &*v };
        log(format!("end {}", v.x));
    }

    unsafe extern "C" fn survol(_cx: *mut VekaContext, inside: bool, _u: *mut c_void) {
        log(format!("hover {inside}"));
    }

    unsafe extern "C" fn double(_cx: *mut VekaContext, x: f32, _y: f32, n: u32, _u: *mut c_void) {
        log(format!("tap {n} at {x}"));
    }

    unsafe extern "C" fn geometrie(_cx: *mut VekaContext, _x: f32, _y: f32, w: f32, h: f32, _u: *mut c_void) {
        log(format!("rect {w} {h}"));
    }

    #[test]
    fn des_gestes_en_c() {
        unsafe {
            let e = veka_frame(veka_rectangle(), 100.0, 100.0);
            let e = veka_drag_gesture(
                e,
                0.0,
                Some(glisse),
                Some(fini),
                VekaGesturePriority::Normal,
                std::ptr::null_mut(),
            );
            let e = veka_spatial_tap_gesture(
                e,
                2,
                Some(double),
                VekaGesturePriority::Simultaneous,
                std::ptr::null_mut(),
            );
            let e = veka_on_hover(e, Some(survol), std::ptr::null_mut());
            let e = veka_on_geometry_change(e, Some(geometrie), std::ptr::null_mut());
            let e = veka_allows_hit_testing(veka_content_shape(e, VekaHitShape::Rectangle), true);
            let mut s = Surface::new(take(e).unwrap());
            s.resize(Size::new(100.0, 100.0), 1.0);
            s.frame();
            let ev = |s: &mut Surface, kind: u8, x: f32| {
                let position = Point::new(x, 50.0);
                let button = PointerButton::Primary;
                s.handle(match kind {
                    0 => InputEvent::PointerMoved { position },
                    1 => InputEvent::PointerDown { position, button },
                    _ => InputEvent::PointerUp { position, button },
                });
            };
            ev(&mut s, 0, 10.0);
            ev(&mut s, 1, 10.0);
            ev(&mut s, 0, 30.0);
            ev(&mut s, 2, 30.0);
            ev(&mut s, 1, 40.0);
            ev(&mut s, 2, 40.0);
            ev(&mut s, 1, 40.0);
            ev(&mut s, 2, 40.0);
            let l = LOG.with(|l| l.borrow().clone());
            assert_eq!(l[0], "rect 100 100");
            assert_eq!(l[1], "hover true");
            assert!(l.contains(&"drag 20 0".to_string()), "{l:?}");
            assert!(l.contains(&"end 30".to_string()), "{l:?}");
            assert_eq!(l.last().map(String::as_str), Some("tap 2 at 40"), "{l:?}");
        }
    }
}

mod glisser_deposer_en_c {
    use std::cell::RefCell;
    use std::ffi::{CStr, c_void};

    use veka_ui::{ExternalDrag, InputEvent, Point, PointerButton, Size, Surface};

    use super::super::*;

    thread_local! {
        static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    fn log(s: String) {
        LOG.with(|l| l.borrow_mut().push(s));
    }

    unsafe extern "C" fn depose(
        _cx: *mut VekaContext,
        items: *const VekaDragItem,
        count: usize,
        x: f32,
        y: f32,
        _u: *mut c_void,
    ) {
        let items = unsafe { std::slice::from_raw_parts(items, count) };
        for i in items {
            let kind = unsafe { CStr::from_ptr(i.kind) }.to_str().unwrap();
            let data = unsafe { std::slice::from_raw_parts(i.data, i.len) };
            log(format!(
                "drop {kind} {} at {x} {y}",
                String::from_utf8_lossy(data)
            ));
        }
    }

    unsafe extern "C" fn vise(_cx: *mut VekaContext, on: bool, _u: *mut c_void) {
        log(format!("targeted {on}"));
    }

    #[test]
    fn glisser_deposer_en_c() {
        unsafe {
            let data = b"p1";
            let source = veka_draggable(
                veka_frame(veka_rectangle(), 60.0, 60.0),
                c"point".as_ptr(),
                data.as_ptr(),
                data.len(),
            );
            let kinds = [c"point".as_ptr(), c"file".as_ptr()];
            let dest = veka_drop_destination(
                veka_frame(veka_rectangle(), 60.0, 60.0),
                kinds.as_ptr(),
                kinds.len(),
                Some(depose),
                Some(vise),
                std::ptr::null_mut(),
            );
            let dest = veka_help(dest, c"Depose ici".as_ptr());
            let row = [source, dest];
            let e = veka_hstack(40.0, row.as_ptr(), row.len());
            let mut s = Surface::new(take(e).unwrap());
            s.resize(Size::new(300.0, 100.0), 1.0);
            s.frame();
            let src = s.rects_of("draggable")[0].center();
            let dst = s.rects_of("dropDestination")[0];
            let ev = |s: &mut Surface, kind: u8, x: f32, y: f32| {
                let position = Point::new(x, y);
                let button = PointerButton::Primary;
                s.handle(match kind {
                    0 => InputEvent::PointerMoved { position },
                    1 => InputEvent::PointerDown { position, button },
                    _ => InputEvent::PointerUp { position, button },
                });
                s.frame();
            };
            ev(&mut s, 1, src.x, src.y);
            ev(&mut s, 0, src.x + 10.0, src.y);
            ev(&mut s, 0, dst.x() + 3.0, dst.y() + 4.0);
            ev(&mut s, 2, dst.x() + 3.0, dst.y() + 4.0);
            assert!(s.external_drag(ExternalDrag::Dropped {
                position: Point::new(dst.x() + 1.0, dst.y() + 2.0),
                payload: veka_ui::views::Payload::files(["/tmp/a.png"]),
            }));
            let l = LOG.with(|l| l.borrow().clone());
            assert_eq!(
                l,
                [
                    "targeted true",
                    "targeted false",
                    "drop point p1 at 3 4",
                    "drop file /tmp/a.png at 1 2"
                ]
            );
        }
    }

    unsafe extern "C" fn choose(
        items: *const VekaDragItem,
        count: usize,
        _x: f32,
        _y: f32,
        requested: VekaDropOperation,
        allowed: u32,
        _u: *mut c_void,
    ) -> VekaDropOperation {
        let items = unsafe { std::slice::from_raw_parts(items, count) };
        assert_eq!(items[0].len, 2);
        assert_eq!(requested, VekaDropOperation::None);
        assert_eq!(allowed, 6);
        VekaDropOperation::Link
    }

    unsafe extern "C" fn dropped(
        _cx: *mut VekaContext,
        _items: *const VekaDragItem,
        _count: usize,
        _x: f32,
        _y: f32,
        _u: *mut c_void,
    ) {
        log(format!("drop {:?}", veka_drop_operation()));
    }

    unsafe extern "C" fn ended(_cx: *mut VekaContext, operation: VekaDropOperation, _u: *mut c_void) {
        log(format!("ended {operation:?}"));
    }

    #[test]
    fn moving_and_linking_in_c() {
        LOG.with(|l| l.borrow_mut().clear());
        unsafe {
            let null = std::ptr::null_mut();
            let square = || veka_frame(veka_rectangle(), 60.0, 60.0);
            let source = veka_draggable(square(), std::ptr::null(), c"hi".as_ptr().cast(), 2);
            let source = veka_drag_operations(
                source,
                VekaDropOperation::Move as u32 | VekaDropOperation::Link as u32,
            );
            let destination =
                || veka_drop_destination(square(), std::ptr::null(), 0, Some(dropped), None, null);
            let ops = [VekaDropOperation::Copy, VekaDropOperation::Move];
            let row = [
                veka_on_drag_ended(source, Some(ended), null),
                veka_drop_operations(destination(), ops.as_ptr(), ops.len()),
                veka_drop_operation_with(destination(), Some(choose), null),
            ];
            let mut s = Surface::new(take(veka_hstack(40.0, row.as_ptr(), row.len())).unwrap());
            s.resize(Size::new(300.0, 100.0), 1.0);
            s.frame();
            let from = s.rects_of("draggable")[0].center();
            for to in s.rects_of("dropDestination") {
                let button = PointerButton::Primary;
                s.handle(InputEvent::PointerDown {
                    position: from,
                    button,
                });
                let near = Point::new(from.x + 10.0, from.y);
                s.handle(InputEvent::PointerMoved { position: near });
                let position = to.center();
                s.handle(InputEvent::PointerMoved { position });
                s.handle(InputEvent::PointerUp { position, button });
                s.frame();
            }
        }
        assert_eq!(LOG.take(), ["drop Move", "ended Move", "drop Link", "ended Link"]);
    }
}

mod ecarts_etape13_en_c {
    use std::cell::RefCell;
    use std::ffi::c_void;

    use veka_graphics::DrawCommand;
    use veka_ui::{InputEvent, Point, PointerButton, Size, Surface};

    use super::super::*;

    thread_local! {
        static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    fn log(s: String) {
        LOG.with(|l| l.borrow_mut().push(s));
    }

    unsafe extern "C" fn clic(
        _cx: *mut VekaContext,
        x: f32,
        _y: f32,
        count: u32,
        button: u32,
        _u: *mut c_void,
    ) {
        log(format!("tap {count} button {button} at {x}"));
    }

    unsafe extern "C" fn depose(
        _cx: *mut VekaContext,
        _i: *const VekaDragItem,
        _n: usize,
        _x: f32,
        _y: f32,
        _u: *mut c_void,
    ) {
        log("drop".into());
    }

    unsafe extern "C" fn refuse(_i: *const VekaDragItem, n: usize, x: f32, _y: f32, _u: *mut c_void) -> bool {
        log(format!("accepts? {n} at {x}"));
        false
    }

    #[test]
    fn clic_droit_depot_refuse_infobulle_et_graphique_en_c() {
        unsafe {
            let tap = veka_spatial_tap_gesture_buttons(
                veka_frame(veka_rectangle(), 60.0, 60.0),
                1,
                VEKA_BUTTON_SECONDARY,
                Some(clic),
                VekaGesturePriority::Normal,
                std::ptr::null_mut(),
            );
            let tap = veka_help_view(tap, veka_text(c"Astuce".as_ptr()));
            let data = b"p1";
            let source = veka_draggable(
                veka_frame(veka_rectangle(), 60.0, 60.0),
                c"point".as_ptr(),
                data.as_ptr(),
                data.len(),
            );
            let kinds = [c"point".as_ptr()];
            let dest = veka_drop_destination(
                veka_frame(veka_rectangle(), 60.0, 60.0),
                kinds.as_ptr(),
                kinds.len(),
                Some(depose),
                None,
                std::ptr::null_mut(),
            );
            let dest = veka_drop_accepts(dest, Some(refuse), std::ptr::null_mut());
            let values = [1.0f32, 3.0, f32::NAN, 2.0];
            let series = [VekaChartSeries {
                values: values.as_ptr(),
                count: values.len(),
                color: veka_rgb(0.0, 0.5, 1.0),
            }];
            let mut style = veka_chart_style();
            style.has_rule = true;
            style.rule = 2.5;
            let chart = veka_frame(veka_chart(series.as_ptr(), series.len(), &style), 120.0, 60.0);
            assert!(veka_chart(std::ptr::null(), 0, std::ptr::null()).is_null());
            let row = [tap, source, dest, chart];
            let e = veka_hstack(20.0, row.as_ptr(), row.len());
            let mut s = Surface::new(take(e).unwrap());
            s.resize(Size::new(400.0, 100.0), 1.0);
            s.frame();
            let ev = |s: &mut Surface, kind: u8, x: f32, y: f32, button: PointerButton| {
                let position = Point::new(x, y);
                s.handle(match kind {
                    0 => InputEvent::PointerMoved { position },
                    1 => InputEvent::PointerDown { position, button },
                    _ => InputEvent::PointerUp { position, button },
                });
                s.frame();
            };
            let t = s.rects_of("gesture")[0].center();
            ev(&mut s, 1, t.x, t.y, PointerButton::Primary);
            ev(&mut s, 2, t.x, t.y, PointerButton::Primary);
            ev(&mut s, 1, t.x, t.y, PointerButton::Secondary);
            ev(&mut s, 2, t.x, t.y, PointerButton::Secondary);
            let src = s.rects_of("draggable")[0].center();
            let dst = s.rects_of("dropDestination")[0];
            ev(&mut s, 1, src.x, src.y, PointerButton::Primary);
            ev(&mut s, 0, src.x + 10.0, src.y, PointerButton::Primary);
            ev(&mut s, 0, dst.x() + 3.0, dst.y() + 4.0, PointerButton::Primary);
            ev(&mut s, 2, dst.x() + 3.0, dst.y() + 4.0, PointerButton::Primary);
            let l = LOG.with(|l| l.borrow().clone());
            assert_eq!(
                l[0],
                format!("tap 1 button 2 at {}", t.x - s.rects_of("gesture")[0].x())
            );
            assert!(l[1..].iter().all(|m| m.starts_with("accepts? 1 at 3")), "{l:?}");
            assert!(!l.contains(&"drop".to_string()), "{l:?}");
            assert_eq!(s.rects_of("help").len(), 1);
            let green = veka_foundation::Color::from(veka_chart_style().rule_color);
            let rules = s
                .draw_list()
                .commands
                .iter()
                .filter(
                    |c| matches!(c, DrawCommand::StrokePath { paint, .. } if *paint == veka_ui::Paint::Solid(green)),
                )
                .count();
            assert_eq!(rules, 1, "the rule");
        }
    }

    unsafe extern "C" fn etiquette(
        _i: *const VekaDragItem,
        _n: usize,
        x: f32,
        _y: f32,
        refused: *mut bool,
        _u: *mut c_void,
    ) -> *const std::ffi::c_char {
        if x < 30.0 {
            c"Attacher".as_ptr()
        } else {
            unsafe { *refused = true };
            c"Pas ici".as_ptr()
        }
    }

    #[test]
    fn etiquette_de_depot_en_c() {
        use veka_ui::views::DropHint;
        unsafe {
            let data = b"p1";
            let source = veka_draggable(
                veka_frame(veka_rectangle(), 60.0, 60.0),
                c"point".as_ptr(),
                data.as_ptr(),
                data.len(),
            );
            let kinds = [c"point".as_ptr()];
            let dest = veka_drop_destination(
                veka_frame(veka_rectangle(), 60.0, 60.0),
                kinds.as_ptr(),
                kinds.len(),
                Some(depose),
                None,
                std::ptr::null_mut(),
            );
            let dest = veka_drop_hint(dest, Some(etiquette), std::ptr::null_mut());
            assert!(veka_drop_hint(std::ptr::null_mut(), None, std::ptr::null_mut()).is_null());
            let row = [source, dest];
            let mut s = Surface::new(take(veka_hstack(20.0, row.as_ptr(), row.len())).unwrap());
            s.resize(Size::new(400.0, 100.0), 1.0);
            s.frame();
            let ev = |s: &mut Surface, e: InputEvent| {
                s.handle(e);
                s.frame();
            };
            let src = s.rects_of("draggable")[0].center();
            let dst = s.rects_of("dropDestination")[0];
            let b = PointerButton::Primary;
            ev(
                &mut s,
                InputEvent::PointerDown {
                    position: src,
                    button: b,
                },
            );
            ev(
                &mut s,
                InputEvent::PointerMoved {
                    position: Point::new(src.x + 10.0, src.y),
                },
            );
            ev(
                &mut s,
                InputEvent::PointerMoved {
                    position: Point::new(dst.x() + 10.0, dst.y() + 5.0),
                },
            );
            assert_eq!(s.drop_hint_shown(), Some(DropHint::Label("Attacher".into())));
            ev(
                &mut s,
                InputEvent::PointerMoved {
                    position: Point::new(dst.x() + 50.0, dst.y() + 5.0),
                },
            );
            assert_eq!(s.drop_hint_shown(), Some(DropHint::Refused("Pas ici".into())));
        }
    }
}

mod edition_en_c {
    use super::*;

    thread_local! {
        static ETATS: std::cell::Cell<[usize; 4]> = const { std::cell::Cell::new([0; 4]) };
        static EDITING: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
    }

    unsafe extern "C" fn rien(_cx: *mut VekaContext, _u: *mut c_void) {}

    unsafe extern "C" fn editing(_cx: *mut VekaContext, on: bool, _u: *mut c_void) {
        EDITING.with(|e| e.borrow_mut().push(if on { '+' } else { '-' }));
    }

    unsafe extern "C" fn body(cx: *mut VekaContext, _user: *mut c_void) -> *mut VekaElement {
        unsafe {
            let x = veka_state_new_number(cx, 1.5);
            let n = veka_state_new_int(cx, 3);
            let (a, b) = (veka_state_new_int(cx, -1), veka_state_new_int(cx, -1));
            ETATS.with(|e| e.set([x as usize, n as usize, a as usize, b as usize]));
            let mut f = veka_number_format();
            f.has_range = true;
            f.min = 0.0;
            f.max = 10.0;
            let texte = veka_state_new_string(cx, c"abc".as_ptr());
            let items = [
                veka_on_editing_changed(
                    veka_number_field(c"X".as_ptr(), x, &f),
                    Some(editing),
                    std::ptr::null_mut(),
                ),
                veka_int_field(std::ptr::null(), n, std::ptr::null()),
                veka_text_selection(veka_text_field(c"T".as_ptr(), texte), a, b),
                veka_disabled(
                    veka_button(c"Non".as_ptr(), Some(rien), std::ptr::null_mut()),
                    true,
                ),
                veka_color_picker_range(
                    c"C".as_ptr(),
                    veka_state_new_color(cx, veka_rgb(1.0, 0.0, 0.0)),
                    true,
                    VekaChannelRange::Unit,
                ),
                veka_interactive_dismiss_disabled(veka_text(c"t".as_ptr()), true),
                veka_color_picker_inline(
                    c"I".as_ptr(),
                    veka_state_new_color(cx, veka_rgb(0.0, 1.0, 0.0)),
                    true,
                    VekaChannelRange::Unit,
                ),
            ];
            veka_vstack(8.0, items.as_ptr(), items.len())
        }
    }

    fn clic(s: &mut Surface, p: veka_ui::Point) {
        s.handle(InputEvent::PointerDown {
            position: p,
            button: PointerButton::Primary,
        });
        s.handle(InputEvent::PointerUp {
            position: p,
            button: PointerButton::Primary,
        });
        s.frame();
    }

    fn touche(s: &mut Surface, key: veka_ui::prelude::KeyEquivalent, modifiers: veka_ui::prelude::Modifiers) {
        s.handle(InputEvent::Key {
            key,
            modifiers,
            pressed: true,
            repeat: false,
        });
        s.frame();
    }

    #[test]
    fn edition_en_c() {
        use veka_ui::prelude::{KeyEquivalent as K, Modifiers as M};
        let mut s = Surface::new(component(app::window_view(
            None,
            Some(body),
            std::ptr::null_mut(),
        )));
        s.resize(Size::new(300.0, 400.0), 1.0);
        s.frame();
        let [x, n, a, b] = ETATS.with(|e| e.get()).map(|p| p as *mut VekaState);
        let champs = s.rects_of("TextField");
        assert!(!champs.is_empty(), "{:?}", unsafe {
            std::ffi::CStr::from_ptr(veka_last_error())
        });
        clic(&mut s, champs[0].center());
        touche(&mut s, K::Character('a'), M::COMMAND);
        for c in "42".chars() {
            s.handle(InputEvent::Char(c));
        }
        touche(&mut s, K::Enter, M::NONE);
        assert_eq!(veka_state_get_number(std::ptr::null_mut(), x), 10.0, "clamped");
        clic(&mut s, champs[1].center());
        touche(&mut s, K::Character('a'), M::COMMAND);
        for c in "7.6".chars() {
            s.handle(InputEvent::Char(c));
        }
        clic(&mut s, champs[2].center());
        assert_eq!(veka_state_get_int(std::ptr::null_mut(), n), 8);
        touche(&mut s, K::End, M::NONE);
        assert_eq!(
            (
                veka_state_get_int(std::ptr::null_mut(), a),
                veka_state_get_int(std::ptr::null_mut(), b)
            ),
            (3, 3)
        );
        assert_eq!(EDITING.with(|e| e.borrow().clone()), "+-");
        assert_eq!(s.rects_of("disabled").len(), 1);
        assert_eq!(s.rects_of("interactiveDismissDisabled").len(), 1);
        // The inline picker: R, G, B, A beside its swatch.
        let inline = s
            .rects_of("TextField")
            .into_iter()
            .filter(|r| (r.width() - 48.0).abs() < 0.5)
            .count();
        assert_eq!(inline, 4);
    }
}

#[test]
fn abstract_waves_in_c() {
    use veka_graphics::{BackdropEffect, DrawCommand, MaterialKind};
    use veka_ui::prelude::*;
    use veka_ui::views::{AbstractWaves, Chroma, Material, WavesPalette};
    let draw = |e: Element| {
        let mut s = Surface::new(e);
        s.resize(Size::new(300.0, 100.0), 1.0);
        s.frame().clone()
    };
    let waves = |l: &veka_graphics::DrawList| -> Vec<(u8, veka_graphics::AbstractWavesMaterial)> {
        l.commands
            .iter()
            .filter_map(|c| match c {
                DrawCommand::Backdrop {
                    effect: BackdropEffect::Material(m),
                    ..
                } => match &m.kind {
                    MaterialKind::AbstractWaves(w) => Some((m.count, *w)),
                    _ => None,
                },
                _ => None,
            })
            .collect()
    };
    unsafe {
        // The defaults are those of Rust.
        let c = veka_abstract_waves(veka_text(c"A".as_ptr()), std::ptr::null(), std::ptr::null_mut());
        let rust = Text("A").material(
            Material::abstract_waves().shape(Shape::RoundedRectangle(veka_ui::CornerRadii::all(16.0))),
        );
        assert_eq!(draw(Box::from_raw(c).element).to_string(), draw(rust).to_string());

        // Every setting reaches the renderer.
        let mut w = veka_abstract_waves_default();
        w.amplitude = 0.3;
        w.magnification = 1.0;
        w.palette = VekaWavesPalette::Ocean;
        w.chroma = VekaWavesChroma::Focus;
        w.interactive = 0;
        w.shape = VekaBackdropShape::Capsule;
        assert_eq!(
            veka_ui::WavesTuning::from(w.tuning),
            veka_ui::WavesTuning::default()
        );
        w.tuning.bezel_height = 8.9;
        let c = veka_abstract_waves(veka_text(c"B".as_ptr()), &w, std::ptr::null_mut());
        let rust = Text("B").material(
            AbstractWaves::default()
                .amplitude(0.3)
                .magnification(1.0)
                .palette(WavesPalette::Ocean)
                .chroma(Chroma::Focus)
                .interactive(false)
                .shape(Shape::Capsule)
                .tuning(veka_ui::WavesTuning {
                    bezel_height: 8.9,
                    ..Default::default()
                }),
        );
        let (a, b) = (draw(Box::from_raw(c).element), draw(rust));
        assert_eq!(a.to_string(), b.to_string());
        let got = waves(&a)[0].1;
        assert_eq!(got.amplitude, 0.3);
        assert_eq!(got.spectrum, WavesPalette::Ocean.colors());
        assert!(!got.interactive);
        assert!(got.focus.is_some());
        assert_eq!(got.tuning.bezel_height, 8.9);

        // A spectrum paint wins over the palette.
        let red = veka_solid(VekaColor {
            r: 1.0,
            g: 0.0,
            b: 0.0,
            a: 1.0,
        });
        let c = veka_abstract_waves(veka_text(c"C".as_ptr()), &w, red);
        let got = waves(&draw(Box::from_raw(c).element))[0].1;
        assert_eq!(got.spectrum[1], veka_foundation::Color::rgb(1.0, 0.0, 0.0));

        // A group: one surface for two members.
        let a = veka_abstract_waves(veka_text(c"A".as_ptr()), std::ptr::null(), std::ptr::null_mut());
        let b = veka_abstract_waves(veka_text(c"B".as_ptr()), std::ptr::null(), std::ptr::null_mut());
        let row = veka_hstack(4.0, [a, b].as_ptr(), 2);
        let grp = veka_abstract_waves_group(row, 18.0, std::ptr::null(), std::ptr::null_mut());
        assert!(!grp.is_null());
        let l = draw(Box::from_raw(grp).element);
        assert_eq!(waves(&l).iter().map(|w| w.0).collect::<Vec<_>>(), [2]);

        assert!(veka_abstract_waves(std::ptr::null_mut(), std::ptr::null(), std::ptr::null_mut()).is_null());
    }
}

/// What `e` draws, without a window.
fn drawn(e: veka_ui::Element) -> String {
    let mut s = Surface::new(e);
    s.resize(Size::new(300.0, 100.0), 1.0);
    s.frame().to_string()
}

#[test]
fn every_material_style_in_c() {
    use veka_ui::prelude::*;
    use veka_ui::views::Material;
    let styles = [
        (VekaMaterialStyle::AbstractWaves, Material::abstract_waves()),
        (VekaMaterialStyle::Panel, Material::panel()),
        (VekaMaterialStyle::UltraThin, Material::ultra_thin()),
        (VekaMaterialStyle::Thin, Material::thin()),
        (VekaMaterialStyle::Regular, Material::regular()),
        (VekaMaterialStyle::Thick, Material::thick()),
        (VekaMaterialStyle::UltraThick, Material::ultra_thick()),
    ];
    let mut seen = std::collections::HashSet::new();
    for (style, rust) in styles {
        // SAFETY: each handle is consumed once.
        let c = unsafe { take(veka_material(veka_text(c"A".as_ptr()), veka_material_new(style))) }.unwrap();
        let c = drawn(c);
        assert_eq!(c, drawn(Text("A").material(rust)), "{style:?}");
        assert!(seen.insert(c), "{style:?} draws as another style");
    }
}

#[test]
fn every_material_setting_in_c() {
    use VekaMaterialSetting as S;
    use veka_ui::views::{AbstractWaves, Material};
    type Field = fn(&mut AbstractWaves) -> &mut f32;
    let settings: [(S, Field); 36] = [
        (S::Amplitude, |w| &mut w.amplitude),
        (S::WaveSize, |w| &mut w.wave_size),
        (S::Speed, |w| &mut w.speed),
        (S::Intensity, |w| &mut w.intensity),
        (S::Refraction, |w| &mut w.refraction),
        (S::Dispersion, |w| &mut w.dispersion),
        (S::Highlight, |w| &mut w.highlight),
        (S::Magnification, |w| &mut w.magnification),
        (S::Blur, |w| &mut w.blur),
        (S::Opacity, |w| &mut w.opacity),
        (S::Frequency, |w| &mut w.tuning.frequency),
        (S::Bend, |w| &mut w.tuning.bend),
        (S::FoldHeight, |w| &mut w.tuning.fold_height),
        (S::FiberHeight, |w| &mut w.tuning.fiber_height),
        (S::FiberFrequency, |w| &mut w.tuning.fiber_frequency),
        (S::BezelHeight, |w| &mut w.tuning.bezel_height),
        (S::BezelWidth, |w| &mut w.tuning.bezel_width),
        (S::Pressure, |w| &mut w.tuning.pressure),
        (S::Pulse, |w| &mut w.tuning.pulse),
        (S::PulseSpeed, |w| &mut w.tuning.pulse_speed),
        (S::PulseWidth, |w| &mut w.tuning.pulse_width),
        (S::PulseDecay, |w| &mut w.tuning.pulse_decay),
        (S::Reflection, |w| &mut w.tuning.reflection),
        (S::ReflectionOffset, |w| &mut w.tuning.reflection_offset),
        (S::Shininess, |w| &mut w.tuning.shininess),
        (S::Specular, |w| &mut w.tuning.specular),
        (S::Rim, |w| &mut w.tuning.rim),
        (S::Shadow, |w| &mut w.tuning.shadow),
        (S::Tint, |w| &mut w.tuning.tint),
        (S::Veil, |w| &mut w.tuning.veil),
        (S::Clarity, |w| &mut w.tuning.clarity),
        (S::Lens, |w| &mut w.tuning.lens),
        (S::EdgeRefraction, |w| &mut w.tuning.edge_refraction),
        (S::EdgeWidth, |w| &mut w.tuning.edge_width),
        (S::FoldLight, |w| &mut w.tuning.fold_light),
        (S::EdgeLight, |w| &mut w.tuning.edge_light),
    ];
    for (setting, field) in settings {
        let mut rust = Material::regular();
        *field(&mut rust) = 0.625;
        // SAFETY: the material is freed once.
        unsafe {
            let c = veka_material_new(VekaMaterialStyle::Regular);
            veka_material_set(c, setting, 0.625);
            assert_eq!((*c).waves, rust, "{setting:?}");
            veka_material_free(c);
        }
    }
}

#[test]
fn material_choices_in_c() {
    use veka_ui::views::{Chroma, Material, WavesPalette};
    use veka_ui::{CornerRadii, Shape};
    let red = VekaColor {
        r: 1.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    };
    // SAFETY: each handle is consumed or freed once.
    unsafe {
        let c = veka_material_new(VekaMaterialStyle::Panel);
        veka_material_set_shape(c, VekaBackdropShape::RoundedRectangle, 24.0);
        veka_material_set_palette(c, VekaWavesPalette::Ocean);
        veka_material_set_chroma(c, VekaWavesChroma::Focus);
        veka_material_set_interactive(c, false);
        veka_material_set_elastic(c, true);
        let rust = Material::panel()
            .shape(Shape::RoundedRectangle(CornerRadii::all(24.0)))
            .palette(WavesPalette::Ocean)
            .chroma(Chroma::Focus)
            .interactive(false)
            .elastic(true);
        assert_eq!((*c).waves, rust);

        // A copy is its own material.
        let copy = veka_material_copy(c);
        veka_material_set_spectrum(copy, veka_solid(red));
        assert_eq!((*c).waves, rust);
        assert_eq!(
            (*copy).waves,
            rust.spectrum(veka_foundation::Color::rgb(1.0, 0.0, 0.0))
        );
        veka_material_free(copy);
        veka_material_free(c);

        // NULL: an error, and what was given is still consumed.
        veka_clear_error();
        veka_material_set_spectrum(std::ptr::null_mut(), veka_solid(red));
        assert!(!veka_last_error().is_null());
        assert!(veka_material(veka_text(c"A".as_ptr()), std::ptr::null_mut()).is_null());
        assert!(
            veka_material(
                std::ptr::null_mut(),
                veka_material_new(VekaMaterialStyle::Regular)
            )
            .is_null()
        );
    }
}

#[test]
fn material_groups_in_c() {
    use veka_ui::prelude::*;
    use veka_ui::views::{Material, MaterialTransition};
    let circle = || Material::regular().shape(Shape::Circle);
    // Two apart, one shape: without the union the group draws two.
    let rust = |union: bool| {
        let member = |t: &str| {
            let m = Text(t).material(circle());
            let m = if union { m.material_union("pair") } else { m };
            m.material_id(t)
                .material_transition(MaterialTransition::Materialize)
        };
        drawn(HStack![spacing: 40.0; member("A"), member("B")].material_group(6.0, Material::thin()))
    };
    // SAFETY: each handle is consumed once.
    let c = unsafe {
        let member = |t: &std::ffi::CStr| {
            let m = veka_material_new(VekaMaterialStyle::Regular);
            veka_material_set_shape(m, VekaBackdropShape::Circle, 0.0);
            let e = veka_material_union(veka_material(veka_text(t.as_ptr()), m), c"pair".as_ptr());
            veka_material_transition(
                veka_material_id(e, t.as_ptr()),
                VekaMaterialTransition::Materialize,
            )
        };
        let row = veka_hstack(40.0, [member(c"A"), member(c"B")].as_ptr(), 2);
        take(veka_material_group(
            row,
            6.0,
            veka_material_new(VekaMaterialStyle::Thin),
        ))
        .unwrap()
    };
    let c = drawn(c);
    assert_eq!(c, rust(true));
    assert_ne!(c, rust(false));
}

mod structure_en_c {
    use super::*;
    use crate::structure::{VekaTableColumn, veka_alternating_row_backgrounds, veka_table};

    thread_local! {
        static CHOIX: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }

    const NOMS: [&std::ffi::CStr; 3] = [c"b.png", c"a.png", c"c.png"];
    const TAILLES: [&std::ffi::CStr; 3] = [c"30", c"12", c"7"];

    unsafe extern "C" fn cellule(
        _cx: *mut VekaContext,
        row: usize,
        column: usize,
        _u: *mut c_void,
    ) -> *mut VekaElement {
        let t = if column == 0 { NOMS[row] } else { TAILLES[row] };
        unsafe { veka_text(t.as_ptr()) }
    }

    unsafe extern "C" fn compare(a: usize, b: usize, column: usize, _u: *mut c_void) -> i32 {
        let o = if column == 0 {
            NOMS[a].cmp(NOMS[b])
        } else {
            [30, 12, 7][a].cmp(&[30, 12, 7][b])
        };
        o as i32
    }

    unsafe extern "C" fn body(cx: *mut VekaContext, _user: *mut c_void) -> *mut VekaElement {
        unsafe {
            let choix = veka_state_new_int(cx, -1);
            CHOIX.with(|c| c.set(choix as usize));
            let cols = [
                VekaTableColumn {
                    title: c"Nom".as_ptr(),
                    min_width: 0.0,
                    width: 0.0,
                    max_width: 0.0,
                    sortable: true,
                    weight: 0.0,
                },
                VekaTableColumn {
                    title: c"Taille".as_ptr(),
                    min_width: 60.0,
                    width: 60.0,
                    max_width: 60.0,
                    sortable: true,
                    weight: 0.0,
                },
            ];
            let t = veka_table(
                3,
                cols.as_ptr(),
                cols.len(),
                Some(cellule),
                Some(compare),
                std::ptr::null_mut(),
                choix,
            );
            veka_alternating_row_backgrounds(t, false)
        }
    }

    fn clic(s: &mut Surface, p: veka_ui::Point) {
        s.handle(InputEvent::PointerDown {
            position: p,
            button: PointerButton::Primary,
        });
        s.handle(InputEvent::PointerUp {
            position: p,
            button: PointerButton::Primary,
        });
        s.frame();
    }

    fn rect(s: &Surface, t: &str) -> veka_ui::Rect {
        let i = s.texts().iter().position(|x| x.starts_with(t)).expect(t);
        s.rects_of("Text")[i]
    }

    fn noms(s: &Surface) -> Vec<String> {
        s.texts().into_iter().filter(|t| t.ends_with(".png")).collect()
    }

    #[test]
    fn table_en_c() {
        let mut s = Surface::new(component(app::window_view(
            None,
            Some(body),
            std::ptr::null_mut(),
        )));
        s.resize(Size::new(400.0, 300.0), 1.0);
        s.frame();
        assert_eq!(noms(&s), ["b.png", "a.png", "c.png"]);
        let p = rect(&s, "Taille").center();
        clic(&mut s, p);
        assert_eq!(noms(&s), ["c.png", "a.png", "b.png"]);
        let p = rect(&s, "Nom").center();
        clic(&mut s, p);
        assert_eq!(noms(&s), ["a.png", "b.png", "c.png"]);
        let p = rect(&s, "c.png").center();
        clic(&mut s, p);
        let choix = CHOIX.with(|c| c.get()) as *mut VekaState;
        assert_eq!(
            veka_state_get_int(std::ptr::null_mut(), choix),
            2,
            "a row is known by its number"
        );

        let none = unsafe {
            veka_table(
                1,
                std::ptr::null(),
                0,
                Some(cellule),
                None,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        assert!(none.is_null());
    }

    thread_local! {
        static ARBRE: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new((0, 0)) };
        static OUVERTS: std::cell::RefCell<[bool; 4]> = const { std::cell::RefCell::new([false; 4]) };
    }

    /// 0 `src` holds 1 `main.vk`; 2 `doc` holds 3 `guide.md`.
    unsafe extern "C" fn noeud(_cx: *mut VekaContext, i: usize, _u: *mut c_void) -> *mut VekaElement {
        let noms = [c"src", c"main.vk", c"doc", c"guide.md"];
        unsafe { veka_text(noms[i].as_ptr()) }
    }

    unsafe extern "C" fn arbre(cx: *mut VekaContext, _user: *mut c_void) -> *mut VekaElement {
        unsafe {
            let choix = veka_state_new_int(cx, -1);
            let cible = veka_state_new_int(cx, -1);
            ARBRE.with(|a| a.set((choix as usize, cible as usize)));
            let parents = [-1i32, 0, -1, 2];
            let ouverts = OUVERTS.with(|o| o.as_ptr() as *mut bool);
            crate::panneaux::veka_outline_group_ex(
                parents.as_ptr(),
                parents.len(),
                Some(noeud),
                std::ptr::null_mut(),
                choix,
                ouverts,
                cible,
            )
        }
    }

    #[test]
    fn arbre_en_c() {
        OUVERTS.with(|o| *o.borrow_mut() = [true, false, false, false]);
        let mut s = Surface::new(component(app::window_view(
            None,
            Some(arbre),
            std::ptr::null_mut(),
        )));
        s.resize(Size::new(400.0, 300.0), 1.0);
        s.frame();
        assert!(s.texts().contains(&"main.vk".to_string()), "{:?}", s.texts());
        let (choix, cible) = ARBRE.with(|a| a.get());
        let (choix, cible) = (choix as *mut VekaState, cible as *mut VekaState);
        let p = rect(&s, "main.vk").center();
        clic(&mut s, p);
        assert_eq!(veka_state_get_int(std::ptr::null_mut(), choix), 1);

        veka_state_set_int(std::ptr::null_mut(), cible, 3);
        for _ in 0..3 {
            s.frame();
        }
        assert!(s.texts().contains(&"guide.md".to_string()), "{:?}", s.texts());
        assert_eq!(OUVERTS.with(|o| *o.borrow()), [true, false, true, false]);
        assert_eq!(veka_state_get_int(std::ptr::null_mut(), cible), -1);

        // A click on the chevron of `src` closes it, in the C array.
        let p = s.rects_of("SystemImage")[0].center();
        clic(&mut s, p);
        assert_eq!(OUVERTS.with(|o| *o.borrow()), [false, false, true, false]);
        assert!(!s.texts().contains(&"main.vk".to_string()));
    }

    thread_local! {
        static GEO: std::cell::Cell<(f32, bool)> = const { std::cell::Cell::new((0.0, false)) };
    }

    unsafe extern "C" fn ligne(_cx: *mut VekaContext, i: usize, _u: *mut c_void) -> *mut VekaElement {
        let t = std::ffi::CString::new(format!("Ligne {i}")).unwrap();
        unsafe { veka_text(t.as_ptr()) }
    }

    unsafe extern "C" fn geo(
        _cx: *mut VekaContext,
        g: *const crate::structure::VekaScrollGeometry,
        _u: *mut c_void,
    ) {
        let g = unsafe { *g };
        GEO.with(|c| c.set((g.content_height, g.at_bottom)));
    }

    unsafe extern "C" fn console(_cx: *mut VekaContext, _user: *mut c_void) -> *mut VekaElement {
        unsafe {
            let rows = [crate::lazy::veka_for_each(30, Some(ligne), std::ptr::null_mut())];
            let l = crate::lazy::veka_list(std::ptr::null_mut(), rows.as_ptr(), 1);
            let l = crate::structure::veka_on_scroll_geometry(l, Some(geo), std::ptr::null_mut());
            crate::structure::veka_default_scroll_anchor(l, 0.5, 1.0)
        }
    }

    #[test]
    fn defilement_en_c() {
        let mut s = Surface::new(component(app::window_view(
            None,
            Some(console),
            std::ptr::null_mut(),
        )));
        s.resize(Size::new(300.0, 200.0), 1.0);
        for _ in 0..4 {
            s.frame();
        }
        assert!(!s.texts().contains(&"Ligne 0".to_string()), "{:?}", s.texts());
        let (h, bas) = GEO.with(|c| c.get());
        assert!(h > 200.0 && bas, "{h} {bas}");
    }
}

mod menus_clavier_en_c {
    use super::*;
    use crate::menus::{
        VekaContextTarget, veka_context_menu_on, veka_key_label, veka_menu, veka_on_any_key,
        veka_shortcut_recorder,
    };

    thread_local! {
        static TOUCHE: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
        static ETATS: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new((0, 0)) };
    }

    unsafe extern "C" fn touche(
        _cx: *mut VekaContext,
        key: *const c_char,
        mods: u32,
        _u: *mut c_void,
    ) -> bool {
        let k = unsafe { std::ffi::CStr::from_ptr(key) }
            .to_str()
            .unwrap()
            .to_owned();
        TOUCHE.with(|t| *t.borrow_mut() = format!("{mods}+{k}"));
        true
    }

    unsafe extern "C" fn rien(_cx: *mut VekaContext, _u: *mut c_void) {}

    unsafe extern "C" fn body(cx: *mut VekaContext, _user: *mut c_void) -> *mut VekaElement {
        unsafe {
            let grille = veka_state_new_bool(cx, false);
            let raccourci = crate::keyboard::veka_state_new_string(cx, c"".as_ptr());
            ETATS.with(|e| e.set((grille as usize, raccourci as usize)));
            let sous = [veka_button(c"PNG".as_ptr(), Some(rien), std::ptr::null_mut())];
            let items = [
                veka_toggle(c"Grille".as_ptr(), grille),
                veka_menu(c"Exporter".as_ptr(), sous.as_ptr(), 1),
            ];
            let fond = [veka_button(c"Nouveau".as_ptr(), Some(rien), std::ptr::null_mut())];
            let zone = veka_on_any_key(veka_text(c"zone".as_ptr()), Some(touche), std::ptr::null_mut());
            let enfants = [
                veka_menu(c"Affichage".as_ptr(), items.as_ptr(), items.len()),
                veka_shortcut_recorder(raccourci),
                veka_context_menu_on(zone, VekaContextTarget::Background, fond.as_ptr(), 1),
            ];
            veka_vstack(0.0, enfants.as_ptr(), enfants.len())
        }
    }

    fn shown(s: &Surface, t: &str) -> veka_ui::Rect {
        s.texts()
            .iter()
            .zip(s.rects_of("Text"))
            .find(|(x, r)| *x == t && r.width() > 0.0)
            .map(|(_, r)| r)
            .unwrap_or_else(|| panic!("{t} in {:?}", s.texts()))
    }

    fn clic(s: &mut Surface, p: veka_ui::Point) {
        s.handle(InputEvent::PointerMoved { position: p });
        s.handle(InputEvent::PointerDown {
            position: p,
            button: PointerButton::Primary,
        });
        s.handle(InputEvent::PointerUp {
            position: p,
            button: PointerButton::Primary,
        });
        s.frame();
    }

    fn touche_pressee(s: &mut Surface, k: veka_ui::prelude::KeyEquivalent, m: veka_ui::prelude::Modifiers) {
        s.handle(InputEvent::Key {
            key: k,
            modifiers: m,
            pressed: true,
            repeat: false,
        });
        s.frame();
    }

    #[test]
    fn menus_et_touches_en_c() {
        use veka_ui::prelude::{KeyEquivalent as K, Modifiers as M};
        let mut s = Surface::new(component(app::window_view(
            None,
            Some(body),
            std::ptr::null_mut(),
        )));
        s.resize(Size::new(500.0, 400.0), 1.0);
        s.frame();
        let (grille, raccourci) = ETATS.with(|e| e.get());
        let (grille, raccourci) = (grille as *mut VekaState, raccourci as *mut VekaState);

        let p = s.rects_of("Picker")[0].center();
        clic(&mut s, p);
        let p = shown(&s, "Grille").center();
        clic(&mut s, p);
        assert!(veka_state_get_bool(std::ptr::null_mut(), grille));
        assert_eq!(s.rects_of("Submenu").len(), 1);

        touche_pressee(&mut s, K::F(3), M::SHIFT);
        assert_eq!(TOUCHE.with(|t| t.borrow().clone()), "1+f3");

        let p = shown(&s, "No shortcut").center();
        clic(&mut s, p);
        touche_pressee(&mut s, K::Character('p'), M::CONTROL);
        let r = crate::keyboard::veka_state_get_string(std::ptr::null_mut(), raccourci);
        assert_eq!(unsafe { std::ffi::CStr::from_ptr(r) }.to_str().unwrap(), "ctrl+p");

        let l = unsafe { veka_key_label(c"s".as_ptr(), 1 | 8, true) };
        assert_eq!(unsafe { std::ffi::CStr::from_ptr(l) }.to_str().unwrap(), "⇧⌘S");
        let l = unsafe { veka_key_label(c"return".as_ptr(), 2, false) };
        assert_eq!(
            unsafe { std::ffi::CStr::from_ptr(l) }.to_str().unwrap(),
            "Ctrl+Enter"
        );
        assert!(unsafe { veka_key_label(c"nope".as_ptr(), 0, false) }.is_null());
    }
}

#[test]
fn presse_papiers_en_c() {
    use crate::clipboard::*;
    unsafe {
        veka_clipboard_set(
            c"Lampe".as_ptr(),
            c"krampus/actor".as_ptr(),
            [1u8, 2, 3].as_ptr(),
            3,
        );
        assert_eq!(
            std::ffi::CStr::from_ptr(veka_clipboard_text()).to_str().unwrap(),
            "Lampe"
        );
        let mut len = 0usize;
        let d = veka_clipboard_data(c"krampus/actor".as_ptr(), &mut len);
        assert_eq!(std::slice::from_raw_parts(d, len), [1, 2, 3]);
        assert!(veka_clipboard_data(c"image/png".as_ptr(), &mut len).is_null());
        veka_clipboard_set_text(c"autre".as_ptr());
        assert!(veka_clipboard_data(c"krampus/actor".as_ptr(), &mut len).is_null());
    }
}

#[test]
fn polices_en_c() {
    use crate::fonts::*;
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fonts/LTFlodeNeue/LTFlodeNeue-Bold.otf\0"
    );
    unsafe {
        let fam = CStr::from_ptr(veka_font_register_file(path.as_ptr().cast()))
            .to_str()
            .unwrap()
            .to_owned();
        assert!(!fam.is_empty());
        assert_eq!(
            CStr::from_ptr(veka_font_register_file(c"/nulle/part.ttf".as_ptr())).to_bytes(),
            b""
        );
        assert_eq!(
            CStr::from_ptr(veka_font_register(b"rien".as_ptr(), 4)).to_bytes(),
            b""
        );
        let bytes = std::fs::read(&path[..path.len() - 1]).unwrap();
        assert_eq!(
            CStr::from_ptr(veka_font_register(bytes.as_ptr(), bytes.len()))
                .to_str()
                .unwrap(),
            fam
        );
        let fam_c = std::ffi::CString::new(fam).unwrap();
        veka_font_merge(fam_c.as_ptr());
        let lignes = [
            veka_text(c"Normal".as_ptr()),
            veka_font_custom(veka_text(c"Grand".as_ptr()), fam_c.as_ptr(), 30.0),
            veka_dynamic_type_size(
                veka_font(veka_text(c"Corps".as_ptr()), VekaFont::Body),
                VekaDynamicTypeSize::Accessibility3,
            ),
        ];
        let el = take(veka_vstack(0.0, lignes.as_ptr(), lignes.len())).unwrap();
        let mut s = Surface::new(el);
        s.resize(Size::new(600.0, 400.0), 1.0);
        s.frame();
        let h: Vec<f32> = s.rects_of("Text").iter().map(|r| r.height()).collect();
        assert!(h[1] > h[0] * 1.4, "{h:?}");
        assert!(h[2] > h[0] * 1.8, "{h:?}");
    }
}

mod graphique_survol_en_c {
    use super::*;

    thread_local! {
        static SURVOL: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }

    unsafe extern "C" fn setup(cx: *mut VekaContext, _u: *mut c_void) {
        SURVOL.with(|s| s.set(veka_state_new_int(cx, -1) as usize));
    }

    unsafe extern "C" fn body(cx: *mut VekaContext, _u: *mut c_void) -> *mut VekaElement {
        let st = SURVOL.with(|s| s.get()) as *mut VekaState;
        let label = std::ffi::CString::new(format!("survol {}", veka_state_get_int(cx, st))).unwrap();
        let values = [1.0f32, 2.0, 3.0, 4.0, 5.0];
        let series = [VekaChartSeries {
            values: values.as_ptr(),
            count: values.len(),
            color: veka_rgb(0.0, 0.5, 1.0),
        }];
        let mut style = veka_chart_style();
        style.labels = false;
        style.grid = 0;
        unsafe {
            let chart = veka_frame(veka_chart_ex(series.as_ptr(), 1, &style, st, true), 400.0, 80.0);
            let rows = [veka_text(label.as_ptr()), chart];
            veka_vstack(0.0, rows.as_ptr(), rows.len())
        }
    }

    #[test]
    fn le_point_survole_en_c() {
        let mut s = Surface::new(component(app::window_view(
            Some(setup),
            Some(body),
            std::ptr::null_mut(),
        )));
        s.resize(Size::new(400.0, 200.0), 1.0);
        s.frame();
        let r = s.rects_of("Chart")[0];
        s.handle(InputEvent::PointerMoved {
            position: veka_ui::Point::new(r.x() + 100.0, r.center().y),
        });
        s.frame();
        assert!(s.texts().contains(&"survol 1".to_string()), "{:?}", s.texts());
    }
}

mod grille_en_c {
    use super::*;

    unsafe extern "C" fn case(_cx: *mut VekaContext, i: usize, _u: *mut c_void) -> *mut VekaElement {
        let t = std::ffi::CString::new(format!("c{i}")).unwrap();
        unsafe { veka_frame(veka_text(t.as_ptr()), 40.0, 40.0) }
    }

    #[test]
    fn une_grille_en_c() {
        unsafe {
            let cols = [VekaGridItem {
                kind: VekaGridItemKind::Adaptive,
                min: 80.0,
                max: 0.0,
            }];
            let cells = [veka_for_each(1000, Some(case), std::ptr::null_mut())];
            let grid = veka_lazy_vgrid(cols.as_ptr(), 1, 0.0, 0.0, cells.as_ptr(), 1);
            assert!(veka_lazy_vgrid(std::ptr::null(), 0, 0.0, 0.0, std::ptr::null(), 0).is_null());
            let scroll = veka_scroll_view(0, grid);
            let mut s = Surface::new(take(scroll).unwrap());
            s.resize(Size::new(400.0, 300.0), 1.0);
            s.frame();
            let t = s.texts();
            let y0 = s.rects_of("Text")[0].y();
            let row = s
                .rects_of("Text")
                .iter()
                .filter(|r| (r.y() - y0).abs() < 0.5)
                .count();
            assert_eq!(row, 5, "{t:?}");
            assert!(t.len() < 100);
        }
    }
}

mod champ_glissable_en_c {
    use super::*;

    thread_local! {
        static X: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }

    unsafe extern "C" fn setup(cx: *mut VekaContext, _u: *mut c_void) {
        X.with(|s| s.set(veka_state_new_number(cx, 1.0) as usize));
    }

    unsafe extern "C" fn body(_cx: *mut VekaContext, _u: *mut c_void) -> *mut VekaElement {
        let st = X.with(|s| s.get()) as *mut VekaState;
        let mut f = veka_number_format();
        f.drag_step = 0.1;
        f.precision = 1;
        unsafe { veka_frame(veka_number_field(c"X".as_ptr(), st, &f), 80.0, -1.0) }
    }

    #[test]
    fn un_champ_glissable_en_c() {
        let mut s = Surface::new(component(app::window_view(
            Some(setup),
            Some(body),
            std::ptr::null_mut(),
        )));
        s.resize(Size::new(300.0, 100.0), 1.0);
        s.frame();
        let f = s.rects_of("TextField")[0].center();
        let b = PointerButton::Primary;
        s.handle(InputEvent::PointerDown {
            position: f,
            button: b,
        });
        s.handle(InputEvent::PointerMoved {
            position: veka_ui::Point::new(f.x + 20.0, f.y),
        });
        s.handle(InputEvent::PointerUp {
            position: veka_ui::Point::new(f.x + 20.0, f.y),
            button: b,
        });
        s.frame();
        let st = X.with(|s| s.get()) as *mut VekaState;
        assert!((veka_state_get_number(std::ptr::null_mut(), st) - 3.0).abs() < 1e-9);
    }
}

/// The 8th KrampusEngine audit in C: column weights (#2), a drag cancelled by Escape or by the app (#19),
/// the dragged items read at each move (#8), a right click that selects before the menu (#16).
mod audit8_en_c {
    use super::*;
    use crate::structure::{VekaTableColumn, veka_table};
    use veka_ui::Point;

    thread_local! {
        static LOG: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    fn log(s: String) {
        LOG.with(|l| l.borrow_mut().push(s));
    }

    fn logged() -> Vec<String> {
        LOG.with(|l| l.borrow().clone())
    }

    unsafe extern "C" fn depose(
        _cx: *mut VekaContext,
        _i: *const VekaDragItem,
        _n: usize,
        x: f32,
        _y: f32,
        _u: *mut c_void,
    ) {
        log(format!("drop {x}"));
    }

    unsafe extern "C" fn cible(_cx: *mut VekaContext, on: bool, _u: *mut c_void) {
        log(format!("targeted {on}"));
    }

    unsafe extern "C" fn bouge(
        _cx: *mut VekaContext,
        items: *const VekaDragItem,
        n: usize,
        x: f32,
        _y: f32,
        _u: *mut c_void,
    ) {
        let items = unsafe { std::slice::from_raw_parts(items, n) };
        let data = unsafe { std::slice::from_raw_parts(items[0].data, items[0].len) };
        log(format!("move {} {x}", String::from_utf8_lossy(data)));
        if x > 40.0 {
            veka_drag_cancel();
        }
    }

    unsafe extern "C" fn clic_droit(_cx: *mut VekaContext, x: f32, _y: f32, _u: *mut c_void) {
        log(format!("right {x}"));
    }

    unsafe extern "C" fn rien(_cx: *mut VekaContext, _u: *mut c_void) {}

    fn ev(s: &mut Surface, e: InputEvent) {
        s.handle(e);
        s.frame();
    }

    fn moved(s: &mut Surface, x: f32, y: f32) {
        ev(
            s,
            InputEvent::PointerMoved {
                position: Point::new(x, y),
            },
        );
    }

    fn button(s: &mut Surface, down: bool, button: PointerButton, x: f32, y: f32) {
        let position = Point::new(x, y);
        ev(
            s,
            if down {
                InputEvent::PointerDown { position, button }
            } else {
                InputEvent::PointerUp { position, button }
            },
        );
    }

    #[test]
    fn glisser_annule_apercu_et_clic_droit_en_c() {
        LOG.with(|l| l.borrow_mut().clear());
        unsafe {
            let data = b"Lampe";
            let source = veka_draggable(
                veka_frame(veka_rectangle(), 60.0, 60.0),
                c"asset".as_ptr(),
                data.as_ptr(),
                data.len(),
            );
            let kinds = [c"asset".as_ptr()];
            let dest = veka_drop_destination(
                veka_frame(veka_rectangle(), 100.0, 60.0),
                kinds.as_ptr(),
                kinds.len(),
                Some(depose),
                Some(cible),
                std::ptr::null_mut(),
            );
            let dest = veka_on_drop_move(dest, Some(bouge), std::ptr::null_mut());
            assert!(veka_on_drop_move(std::ptr::null_mut(), None, std::ptr::null_mut()).is_null());
            let dest = veka_on_right_click(dest, Some(clic_droit), std::ptr::null_mut());
            let items = [veka_button(
                c"Supprimer".as_ptr(),
                Some(rien),
                std::ptr::null_mut(),
            )];
            let dest = veka_context_menu(dest, items.as_ptr(), items.len());
            let row = [source, dest];
            let mut s = Surface::new(take(veka_hstack(20.0, row.as_ptr(), row.len())).unwrap());
            s.resize(Size::new(400.0, 100.0), 1.0);
            s.frame();
            let src = s.rects_of("draggable")[0].center();
            let dst = s.rects_of("dropDestination")[0];
            let b = PointerButton::Primary;

            // Escape cancels.
            button(&mut s, true, b, src.x, src.y);
            moved(&mut s, src.x + 10.0, src.y);
            moved(&mut s, dst.x() + 10.0, dst.y() + 5.0);
            ev(
                &mut s,
                InputEvent::Key {
                    key: veka_foundation::Key::Escape,
                    modifiers: veka_foundation::Modifiers::NONE,
                    pressed: true,
                    repeat: false,
                },
            );
            button(&mut s, false, b, dst.x() + 10.0, dst.y() + 5.0);
            // `veka_drag_cancel` from the move callback.
            button(&mut s, true, b, src.x, src.y);
            moved(&mut s, src.x + 10.0, src.y);
            moved(&mut s, dst.x() + 50.0, dst.y() + 5.0);
            assert!(!s.is_dragging());
            button(&mut s, false, b, dst.x() + 50.0, dst.y() + 5.0);
            // A right click.
            button(
                &mut s,
                true,
                PointerButton::Secondary,
                dst.x() + 30.0,
                dst.y() + 5.0,
            );
            button(
                &mut s,
                false,
                PointerButton::Secondary,
                dst.x() + 30.0,
                dst.y() + 5.0,
            );
            assert_eq!(
                logged(),
                [
                    "targeted true",
                    "move Lampe 10",
                    "targeted false",
                    "targeted true",
                    "move Lampe 50",
                    "targeted false",
                    "right 30"
                ]
            );
            let shown = s
                .rects_of("Text")
                .into_iter()
                .zip(s.texts())
                .find(|(_, t)| t == "Supprimer");
            assert!(shown.is_some_and(|(r, _)| r.width() > 0.0), "the menu opened");
        }
    }

    unsafe extern "C" fn cellule(
        _cx: *mut VekaContext,
        _r: usize,
        column: usize,
        _u: *mut c_void,
    ) -> *mut VekaElement {
        unsafe { veka_text([c"a", c"b", c"c"][column].as_ptr()) }
    }

    #[test]
    fn colonnes_par_poids_en_c() {
        unsafe {
            let col = |title: &'static std::ffi::CStr, width: f32, weight: f32| VekaTableColumn {
                title: title.as_ptr(),
                min_width: width,
                width,
                max_width: width,
                sortable: false,
                weight,
            };
            let cols = [
                col(c"Nom", 0.0, 2.0),
                col(c"Taille", 0.0, 1.0),
                col(c"Sorte", 50.0, 0.0),
            ];
            let t = veka_table(
                1,
                cols.as_ptr(),
                cols.len(),
                Some(cellule),
                None,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            );
            let mut s = Surface::new(take(t).unwrap());
            s.resize(Size::new(400.0, 300.0), 1.0);
            s.frame();
            let x = |t: &str| {
                let i = s.texts().iter().position(|x| x == t).expect(t);
                s.rects_of("Text")[i].x()
            };
            let (a, b) = (x("Taille") - x("Nom") - 16.0, x("Sorte") - x("Taille") - 16.0);
            assert!((a / b - 2.0).abs() < 0.05, "{a} {b}");
        }
    }
}

/// The 9th KrampusEngine audit in C: a slider whose value can be typed, table grid lines, a context menu on
/// release that a callback can refuse, opened by the app too.
mod audit9_en_c {
    use super::*;
    use crate::structure::{VekaTableColumn, veka_table, veka_table_grid_lines};
    use veka_ui::Point;

    thread_local! {
        static V: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }

    unsafe extern "C" fn rien(_cx: *mut VekaContext, _u: *mut c_void) {}

    unsafe extern "C" fn accepte(x: f32, _y: f32, _u: *mut c_void) -> bool {
        x < 150.0
    }

    unsafe extern "C" fn cellule(
        _cx: *mut VekaContext,
        _r: usize,
        _c: usize,
        _u: *mut c_void,
    ) -> *mut VekaElement {
        unsafe { veka_text(c"a".as_ptr()) }
    }

    unsafe extern "C" fn body(cx: *mut VekaContext, _u: *mut c_void) -> *mut VekaElement {
        unsafe {
            let v = veka_state_new_number(cx, 5.0);
            V.with(|c| c.set(v as usize));
            let slider = veka_frame(
                veka_slider_exact_entry(veka_slider(v, 0.0, 10.0, 0.0), true),
                200.0,
                -1.0,
            );
            let items = [veka_button(
                c"Supprimer".as_ptr(),
                Some(rien),
                std::ptr::null_mut(),
            )];
            let zone = veka_context_menu_accepts(
                veka_frame(veka_rectangle(), 200.0, 80.0),
                Some(accepte),
                std::ptr::null_mut(),
            );
            let zone =
                veka_context_menu_on_release(veka_context_menu(zone, items.as_ptr(), items.len()), true);
            let col = |t: &'static std::ffi::CStr| VekaTableColumn {
                title: t.as_ptr(),
                min_width: 0.0,
                width: 0.0,
                max_width: 0.0,
                sortable: false,
                weight: 0.0,
            };
            let cols = [col(c"A"), col(c"B")];
            let table = veka_table(
                2,
                cols.as_ptr(),
                cols.len(),
                Some(cellule),
                None,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            );
            let table = veka_frame(veka_table_grid_lines(table, true, true), -1.0, 100.0);
            let all = [slider, zone, table];
            veka_vstack(8.0, all.as_ptr(), all.len())
        }
    }

    fn ev(s: &mut Surface, e: InputEvent) {
        s.handle(e);
        s.frame();
    }

    fn press(s: &mut Surface, button: PointerButton, p: Point) {
        ev(s, InputEvent::PointerDown { position: p, button });
        ev(s, InputEvent::PointerUp { position: p, button });
    }

    fn ouvert(s: &Surface) -> bool {
        s.rects_of("Text")
            .into_iter()
            .zip(s.texts())
            .any(|(r, t)| t == "Supprimer" && r.width() > 0.0)
    }

    #[test]
    fn audit9_en_c() {
        let mut s = Surface::new(component(app::window_view(
            None,
            Some(body),
            std::ptr::null_mut(),
        )));
        s.resize(Size::new(400.0, 300.0), 1.0);
        s.frame();
        let v = V.with(|c| c.get()) as *mut VekaState;
        assert_eq!(s.rects_of("tableGridLines").len(), 1);
        // The slider: a click without moving opens the field.
        let r = s.rects_of("Slider")[0];
        press(
            &mut s,
            PointerButton::Primary,
            Point::new(r.x() + 10.0, r.center().y),
        );
        assert!(s.rects_of("Slider").is_empty());
        assert!((veka_state_get_number(std::ptr::null_mut(), v) - 5.0).abs() < 1e-9);
        ev(
            &mut s,
            InputEvent::Key {
                key: veka_foundation::Key::Escape,
                modifiers: veka_foundation::Modifiers::NONE,
                pressed: true,
                repeat: false,
            },
        );
        assert_eq!(s.rects_of("Slider").len(), 1);
        // The context menu: on release, refused on the right, opened by the app.
        let z = s.rects_of("contextMenuAccepts")[0];
        let p = Point::new(z.x() + 50.0, z.center().y);
        ev(
            &mut s,
            InputEvent::PointerDown {
                position: p,
                button: PointerButton::Secondary,
            },
        );
        assert!(!ouvert(&s));
        ev(
            &mut s,
            InputEvent::PointerUp {
                position: p,
                button: PointerButton::Secondary,
            },
        );
        assert!(ouvert(&s));
        press(&mut s, PointerButton::Primary, Point::new(390.0, 290.0));
        assert!(!ouvert(&s));
        press(
            &mut s,
            PointerButton::Secondary,
            Point::new(z.x() + 180.0, z.center().y),
        );
        assert!(!ouvert(&s));
        veka_context_menu_open(p.x, p.y);
        ev(&mut s, InputEvent::PointerMoved { position: p });
        assert!(ouvert(&s));
    }
}

mod fenetres_flottantes_en_c {
    use std::cell::{Cell, RefCell};
    use std::ffi::{CStr, c_void};

    use super::super::*;

    /// A change received: kind, id, x, y, title.
    type Change = (VekaWindowChangeKind, String, f32, f32, String);

    thread_local! {
        /// The states of the body: open, x.
        static STATES: Cell<(usize, usize)> = const { Cell::new((0, 0)) };
        static CHANGES: RefCell<Vec<Change>> =
            const { RefCell::new(Vec::new()) };
    }

    unsafe extern "C" fn open_it(cx: *mut VekaContext, _: *mut c_void) {
        let open = STATES.with(|s| s.get().0) as *mut VekaState;
        veka_state_set_bool(cx, open, true);
    }

    unsafe extern "C" fn close_it(cx: *mut VekaContext, _: *mut c_void) {
        let open = STATES.with(|s| s.get().0) as *mut VekaState;
        veka_state_set_bool(cx, open, false);
    }

    unsafe extern "C" fn moved(x: f32, _y: f32, _w: f32, _h: f32, _: *mut c_void) {
        let s = STATES.with(|s| s.get().1) as *mut VekaState;
        veka_state_set_number(std::ptr::null_mut(), s, x as f64);
    }

    unsafe extern "C" fn body(cx: *mut VekaContext, _: *mut c_void) -> *mut VekaElement {
        unsafe {
            let open = veka_state_new_bool(cx, false);
            let x = veka_state_new_number(cx, 100.0);
            STATES.with(|s| s.set((open as usize, x as usize)));
            let float = veka_button(c"Float".as_ptr(), Some(open_it), std::ptr::null_mut());
            let main = veka_vstack(0.0, [float].as_ptr(), 1);
            if !veka_state_get_bool(cx, open) {
                return main;
            }
            veka_floating_window(
                main,
                c"panel".as_ptr(),
                c"Panel".as_ptr(),
                veka_state_get_number(cx, x) as f32,
                20.0,
                200.0,
                100.0,
                veka_text(c"inside".as_ptr()),
                Some(moved),
                Some(close_it),
                std::ptr::null_mut(),
            )
        }
    }

    #[test]
    fn the_screens_from_c() {
        let rect = veka_ui::Rect::new(0.0, 0.0, 1920.0, 1080.0);
        veka_ui::window::set_screens(vec![veka_ui::Screen {
            id: r"\\.\DISPLAY1".into(),
            name: "é".repeat(100),
            frame: rect,
            work_area: veka_ui::Rect::new(0.0, 0.0, 1920.0, 1032.0),
            scale: 1.5,
            primary: true,
        }]);
        let _ = veka_ui::window::take_window_requests();
        unsafe {
            assert_eq!(crate::app::veka_screens(std::ptr::null_mut(), 0), 1);
            let mut out: [crate::app::VekaScreen; 2] = std::mem::zeroed();
            assert_eq!(crate::app::veka_screens(out.as_mut_ptr(), 2), 1);
            let s = out[0];
            assert_eq!(
                std::ffi::CStr::from_ptr(s.id.as_ptr()).to_str(),
                Ok(r"\\.\DISPLAY1")
            );
            // Cut between two characters, and ended.
            let name = std::ffi::CStr::from_ptr(s.name.as_ptr()).to_str().unwrap();
            assert_eq!(name, "é".repeat(63));
            assert_eq!(
                (s.width, s.work_height, s.scale, s.primary),
                (1920.0, 1032.0, 1.5, true)
            );
            let on = crate::app::veka_set_window_frame_on;
            assert_eq!(on(c"dock".as_ptr(), s.id.as_ptr(), 0.0, 1020.0, 1920.0, 60.0), 0);
            assert_eq!(on(c"dock".as_ptr(), c"gone".as_ptr(), 0.0, 0.0, 1.0, 1.0), -1);
            assert!(crate::app::veka_window_native_handle(c"dock".as_ptr()).is_null());
        }
        assert_eq!(veka_ui::window::take_window_requests().len(), 1);
    }

    unsafe extern "C" fn on_window(change: *const VekaWindowChange, _: *mut c_void) {
        let c = unsafe { &*change };
        let text = |p: *const std::ffi::c_char| {
            if p.is_null() {
                String::new()
            } else {
                unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
            }
        };
        CHANGES.with(|v| {
            v.borrow_mut()
                .push((c.kind, text(c.id), c.x, c.width, text(c.title)))
        });
    }

    fn changes() -> Vec<(VekaWindowChangeKind, String, f32, f32, String)> {
        CHANGES.with(|v| std::mem::take(&mut *v.borrow_mut()))
    }

    fn render(host: *mut VekaHost, now: f64) {
        let (mut w, mut h) = (0u32, 0u32);
        unsafe { veka_host_pixel_size(host, &mut w, &mut h) };
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        unsafe {
            veka_host_render_rgba(host, now, pixels.as_mut_ptr(), pixels.len(), &mut w, &mut h);
        }
    }

    fn event(kind: VekaHostEventKind, x: f32, y: f32) -> VekaHostEvent {
        VekaHostEvent {
            kind,
            x,
            y,
            button: 0,
            dx: 0.0,
            dy: 0.0,
            phase: 0,
            key: 0,
            modifiers: 0,
            repeat: false,
            character: 0,
        }
    }

    #[test]
    fn a_floating_window_from_c() {
        unsafe {
            let host = veka_host_new(std::ptr::null_mut(), None, Some(body), std::ptr::null_mut());
            if host.is_null() {
                // No GPU on this machine.
                return;
            }
            assert_eq!(
                veka_host_set_window_callback(host, Some(on_window), std::ptr::null_mut()),
                0
            );
            veka_host_resize(host, 400.0, 300.0, 1.0);
            render(host, 0.0);
            assert!(changes().is_empty());

            // A click on the button: the view declares the window, the host is asked to open it.
            let p = host_ref(host).unwrap().surface().rects_of("Button")[0].center();
            for k in [VekaHostEventKind::PointerDown, VekaHostEventKind::PointerUp] {
                veka_host_event(host, &event(k, p.x, p.y));
            }
            render(host, 0.1);
            assert_eq!(
                changes(),
                [(
                    VekaWindowChangeKind::Open,
                    "panel".into(),
                    100.0,
                    200.0,
                    "Panel".into()
                )]
            );

            // The host draws it.
            let (mut w, mut h) = (0u32, 0u32);
            assert_eq!(
                veka_host_window_pixel_size(host, c"panel".as_ptr(), &mut w, &mut h),
                0
            );
            assert_eq!((w, h), (200, 100));
            assert_eq!(veka_host_window_needs_frame(host, c"panel".as_ptr()), 1);
            let mut pixels = vec![0u8; (w * h * 4) as usize];
            assert_eq!(
                veka_host_window_render_rgba(
                    host,
                    c"panel".as_ptr(),
                    0.1,
                    pixels.as_mut_ptr(),
                    pixels.len(),
                    &mut w,
                    &mut h
                ),
                1
            );
            assert_eq!(veka_host_window_needs_frame(host, c"panel".as_ptr()), 0);
            let e = event(VekaHostEventKind::PointerMoved, 10.0, 10.0);
            assert_eq!(
                veka_host_window_event(host, c"panel".as_ptr(), &e),
                VEKA_TAKEN_POINTER
            );

            // The person moves it: the view keeps the new place, nothing comes back.
            assert_eq!(
                veka_host_window_moved(host, c"panel".as_ptr(), 150.0, 20.0, 200.0, 100.0),
                0
            );
            render(host, 0.2);
            assert!(changes().is_empty());

            // The person closes it: the view removes it.
            assert_eq!(veka_host_window_close(host, c"panel".as_ptr()), 0);
            render(host, 0.3);
            assert_eq!(
                changes(),
                [(
                    VekaWindowChangeKind::Close,
                    "panel".into(),
                    0.0,
                    0.0,
                    String::new()
                )]
            );
            assert_eq!(
                veka_host_window_pixel_size(host, c"panel".as_ptr(), &mut w, &mut h),
                -1
            );
            veka_host_free(host);
        }
    }
}

/// The audit of 0.17.0 in C: the sizes of a table's columns after a resize, given back to restore it.
mod tailles_de_colonnes_en_c {
    use super::*;
    use crate::structure::{VekaTableColumn, VekaTableColumnSize, veka_table, veka_table_on_column_resize};
    use veka_ui::Point;

    thread_local! {
        static VUES: std::cell::RefCell<Vec<VekaTableColumnSize>> = const { std::cell::RefCell::new(Vec::new()) };
        static DONNEES: std::cell::RefCell<Option<Vec<VekaTableColumnSize>>> = const { std::cell::RefCell::new(None) };
    }

    unsafe extern "C" fn cellule(
        _cx: *mut VekaContext,
        _r: usize,
        _c: usize,
        _u: *mut c_void,
    ) -> *mut VekaElement {
        unsafe { veka_text(c"a".as_ptr()) }
    }

    unsafe extern "C" fn tailles(
        _cx: *mut VekaContext,
        sizes: *const VekaTableColumnSize,
        count: usize,
        _u: *mut c_void,
    ) {
        let s = unsafe { std::slice::from_raw_parts(sizes, count) }.to_vec();
        VUES.with(|v| *v.borrow_mut() = s);
    }

    unsafe extern "C" fn body(_cx: *mut VekaContext, _u: *mut c_void) -> *mut VekaElement {
        // The declared sizes, or the ones kept.
        let kept = DONNEES.with(|d| d.borrow().clone());
        let (w0, w1) = match kept.as_deref() {
            Some([a, b, ..]) => (a.weight, b.width),
            _ => (1.0, 100.0),
        };
        let cols = [
            VekaTableColumn {
                title: c"Nom".as_ptr(),
                min_width: 0.0,
                width: 0.0,
                max_width: 0.0,
                sortable: false,
                weight: w0,
            },
            VekaTableColumn {
                title: c"Taille".as_ptr(),
                min_width: 40.0,
                width: w1,
                max_width: 300.0,
                sortable: false,
                weight: 0.0,
            },
            VekaTableColumn {
                title: c"Type".as_ptr(),
                min_width: 0.0,
                width: 0.0,
                max_width: 0.0,
                sortable: false,
                weight: 1.0,
            },
        ];
        unsafe {
            let table = veka_table(
                2,
                cols.as_ptr(),
                cols.len(),
                Some(cellule),
                None,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            );
            veka_table_on_column_resize(table, Some(tailles), std::ptr::null_mut())
        }
    }

    fn surface() -> Surface {
        let mut s = Surface::new(component(app::window_view(
            None,
            Some(body),
            std::ptr::null_mut(),
        )));
        s.resize(Size::new(400.0, 300.0), 1.0);
        s.frame();
        s
    }

    fn ev(s: &mut Surface, e: InputEvent) {
        s.handle(e);
        s.frame();
    }

    fn drag(s: &mut Surface, from: Point, to: Point) {
        ev(s, InputEvent::PointerMoved { position: from });
        ev(
            s,
            InputEvent::PointerDown {
                position: from,
                button: PointerButton::Primary,
            },
        );
        ev(
            s,
            InputEvent::PointerMoved {
                position: Point::new((from.x + to.x) / 2.0, from.y),
            },
        );
        ev(s, InputEvent::PointerMoved { position: to });
        ev(
            s,
            InputEvent::PointerUp {
                position: to,
                button: PointerButton::Primary,
            },
        );
    }

    fn titres(s: &Surface) -> Vec<f32> {
        s.rects_of("Text")
            .into_iter()
            .zip(s.texts())
            .filter(|(_, t)| t == "Taille" || t == "Type")
            .map(|(r, _)| r.x())
            .collect()
    }

    #[test]
    fn tailles_de_colonnes_en_c() {
        let mut s = surface();
        assert!(VUES.with(|v| v.borrow().is_empty()));
        // The fixed column, then the stretched one.
        let edge = s.rects_of("TableColumnHandle")[1].center();
        drag(&mut s, edge, Point::new(edge.x + 30.0, edge.y));
        let edge = s.rects_of("TableColumnHandle")[0].center();
        drag(&mut s, edge, Point::new(edge.x - 20.0, edge.y));
        let sizes = VUES.with(|v| v.borrow().clone());
        assert_eq!(sizes.len(), 3, "{sizes:?}");
        assert!(sizes[1].width > 120.0 && sizes[1].weight == 0.0, "{sizes:?}");
        assert!(sizes[0].weight < 1.0 && sizes[0].width > 0.0, "{sizes:?}");
        assert!(sizes[2].weight == 1.0, "{sizes:?}");
        let before = titres(&s);

        // A new start with the sizes kept: the same table.
        DONNEES.with(|d| *d.borrow_mut() = Some(sizes));
        let after = titres(&surface());
        for (a, b) in before.iter().zip(&after) {
            assert!((a - b).abs() < 0.5, "{before:?} -> {after:?}");
        }
    }
}

/// A drag with the right or the middle button in C (a camera panned in a viewport), and the context menu of
/// a right click that does not move.
mod glisser_boutons_en_c {
    use super::*;
    use crate::gestures::{
        VEKA_BUTTON_MIDDLE, VEKA_BUTTON_SECONDARY, VekaDragValue, VekaGesturePriority,
        veka_drag_gesture_buttons,
    };
    use std::cell::RefCell;
    use veka_ui::Point;

    thread_local! {
        static LOG: RefCell<Vec<(bool, VekaDragValue)>> = const { RefCell::new(Vec::new()) };
    }

    unsafe extern "C" fn bouge(_cx: *mut VekaContext, v: *const VekaDragValue, _u: *mut c_void) {
        LOG.with(|l| l.borrow_mut().push((false, unsafe { *v })));
    }

    unsafe extern "C" fn lache(_cx: *mut VekaContext, v: *const VekaDragValue, _u: *mut c_void) {
        LOG.with(|l| l.borrow_mut().push((true, unsafe { *v })));
    }

    #[test]
    fn glisser_boutons_en_c() {
        unsafe {
            let e = veka_drag_gesture_buttons(
                veka_frame(veka_rectangle(), 200.0, 100.0),
                0.0,
                VEKA_BUTTON_SECONDARY | VEKA_BUTTON_MIDDLE,
                Some(bouge),
                Some(lache),
                VekaGesturePriority::Normal,
                std::ptr::null_mut(),
            );
            let mut s = Surface::new(take(e).unwrap());
            s.resize(Size::new(300.0, 200.0), 1.0);
            s.frame();
            let ev = |s: &mut Surface, e: InputEvent| {
                s.handle(e);
                s.frame();
            };
            let p = s.rects_of("gesture")[0].center();
            for b in [
                PointerButton::Primary,
                PointerButton::Secondary,
                PointerButton::Middle,
            ] {
                ev(&mut s, InputEvent::PointerMoved { position: p });
                ev(
                    &mut s,
                    InputEvent::PointerDown {
                        position: p,
                        button: b,
                    },
                );
                for k in 1..=3 {
                    let q = Point::new(p.x + 10.0 * k as f32, p.y);
                    ev(&mut s, InputEvent::PointerMoved { position: q });
                }
                let q = Point::new(p.x + 30.0, p.y);
                ev(
                    &mut s,
                    InputEvent::PointerUp {
                        position: q,
                        button: b,
                    },
                );
            }
            let log = LOG.with(|l| l.borrow().clone());
            // The left button: nothing; the right and the middle ones: moves, then a release.
            let ends: Vec<&VekaDragValue> = log.iter().filter(|(end, _)| *end).map(|(_, v)| v).collect();
            assert_eq!(ends.len(), 2, "{log:?}");
            assert_eq!(ends[0].button, VEKA_BUTTON_SECONDARY);
            assert_eq!(ends[1].button, VEKA_BUTTON_MIDDLE);
            assert!(
                ends.iter().all(|v| (v.translation_x - 30.0).abs() < 0.5),
                "{ends:?}"
            );
            assert!(log.iter().filter(|(end, _)| !*end).count() >= 6, "{log:?}");
        }
    }
}

mod overflow_en_c {
    use super::*;
    use crate::menus::{
        VEKA_OVERFLOW_NEVER, veka_overflow_priority, veka_overflow_stack, veka_view_that_fits,
    };
    use crate::scroll::VEKA_SCROLL_HORIZONTAL;

    unsafe extern "C" fn rien(_cx: *mut VekaContext, _user: *mut c_void) {}

    unsafe extern "C" fn body(_cx: *mut VekaContext, _user: *mut c_void) -> *mut VekaElement {
        unsafe {
            let names = [c"Cut", c"Copy", c"Paste", c"Delete", c"Rename"];
            let mut items: Vec<*mut VekaElement> = names
                .iter()
                .map(|n| veka_button(n.as_ptr(), Some(rien), std::ptr::null_mut()))
                .collect();
            items[0] = veka_overflow_priority(items[0], VEKA_OVERFLOW_NEVER);
            let row = veka_overflow_stack(6.0, items.as_ptr(), items.len());
            let variants = [
                veka_text(c"A long label for the wide variant".as_ptr()),
                veka_text(c"Short".as_ptr()),
            ];
            let fits = veka_view_that_fits(VEKA_SCROLL_HORIZONTAL, variants.as_ptr(), variants.len());
            let all = [row, fits];
            veka_vstack(8.0, all.as_ptr(), all.len())
        }
    }

    #[test]
    fn overflow_en_c() {
        let mut s = Surface::new(component(app::window_view(
            None,
            Some(body),
            std::ptr::null_mut(),
        )));
        s.resize(Size::new(150.0, 200.0), 1.0);
        s.frame();
        let b = s.rects_of("Button");
        assert!(b[0].width() > 0.0, "Cut never folds: {b:?}");
        assert_eq!(b[4].width(), 0.0, "Rename folds: {b:?}");
        assert!(s.rects_of("Picker").iter().any(|r| r.width() > 0.0), "« … »");
        let texts = s.texts();
        let i = texts.iter().position(|t| t == "Short").unwrap();
        assert!(s.rects_of("Text")[i].width() > 0.0, "the short variant");
    }
}

unsafe extern "C" fn lien_ouvert(_cx: *mut VekaContext, url: *const std::ffi::c_char, user: *mut c_void) {
    let out = unsafe { &mut *(user as *mut String) };
    *out = unsafe { CStr::from_ptr(url) }.to_string_lossy().into_owned();
}

#[test]
fn texte_riche_en_c() {
    let mut ouvert = String::new();
    let user = &mut ouvert as *mut String as *mut c_void;
    let e = unsafe {
        let gras = veka_bold(veka_text(c"Veka".as_ptr()));
        let symbole = veka_text_view(veka_frame(veka_circle(), 10.0, 10.0));
        let joint = veka_text_concat(veka_text_concat(veka_text(c"Bonjour ".as_ptr()), gras), symbole);
        let rouge = veka_rgb(1.0, 0.0, 0.0);
        let lien = veka_on_open_url(
            veka_text_markdown(c"Voir [le site](https://veka.dev)".as_ptr()),
            Some(lien_ouvert),
            user,
        );
        let long =
            veka_text(c"Un texte bien trop long pour tenir sur une seule ligne de cette largeur".as_ptr());
        let long = veka_minimum_scale_factor(
            veka_line_spacing(
                veka_multiline_text_alignment(
                    veka_truncation_mode(veka_line_limit(long, 2, 0), VekaTruncation::Middle),
                    VekaTextAlignment::Center,
                ),
                2.0,
            ),
            1.0,
        );
        let deco = veka_baseline_offset(
            veka_tracking(
                veka_strikethrough(
                    veka_underline(
                        veka_monospaced(veka_italic(veka_text(c"2 * 3".as_ptr()))),
                        VekaLinePattern::Dash,
                        &rouge,
                    ),
                    VekaLinePattern::Solid,
                    std::ptr::null(),
                ),
                1.0,
            ),
            2.0,
        );
        let lignes = [joint, lien, long, deco];
        take(veka_vstack(8.0, lignes.as_ptr(), lignes.len())).unwrap()
    };
    let mut s = Surface::new(e);
    s.resize(Size::new(200.0, 400.0), 1.0);
    s.frame();
    assert_eq!(
        s.texts()[..2],
        ["Bonjour Veka\u{FFFC}".to_string(), "Voir le site".to_string()]
    );
    assert_eq!(s.texts()[3], "2 * 3", "veka_text stays as it is");
    let r = s.rects_of("Text")[1];
    let p = veka_ui::Point::new(r.max_x() - 5.0, r.center().y);
    s.handle(InputEvent::PointerDown {
        position: p,
        button: PointerButton::Primary,
    });
    s.handle(InputEvent::PointerUp {
        position: p,
        button: PointerButton::Primary,
    });
    s.frame();
    assert_eq!(ouvert, "https://veka.dev");
    let lines = s.rects_of("Text")[2].height() / s.rects_of("Text")[3].height();
    assert!(lines < 2.5, "two lines at most: {lines}");
}

unsafe extern "C" fn guide_moitie(d: VekaViewDimensions, _user: *mut c_void) -> f32 {
    -d.width
}

unsafe extern "C" fn lire_geometrie(proxy: *const VekaGeometryProxy, _user: *mut c_void) -> *mut VekaElement {
    let size = unsafe { veka_geometry_size(proxy) };
    let zone = unsafe { veka_geometry_frame(proxy, c"zone".as_ptr()) };
    let local = unsafe { veka_geometry_frame(proxy, c"".as_ptr()) };
    let texte = std::ffi::CString::new(format!("{} {} {}", size.width, zone.y, local.x)).unwrap();
    unsafe { veka_text(texte.as_ptr()) }
}

/// Puts the subviews one after the other on a diagonal, each `step` (the layout value "step") lower.
unsafe extern "C" fn diagonale_taille(
    _proposal: VekaProposal,
    subviews: *mut VekaSubviews,
    _user: *mut c_void,
) -> VekaSize {
    let mut size = VekaSize::default();
    for i in 0..unsafe { veka_subviews_count(subviews) } {
        let s = unsafe {
            veka_subview_size_that_fits(
                subviews,
                i,
                VekaProposal {
                    width: -1.0,
                    height: -1.0,
                },
            )
        };
        size.width += s.width;
        size.height += s.height + unsafe { veka_subview_value(subviews, i, c"step".as_ptr(), 0.0) };
    }
    size
}

unsafe extern "C" fn diagonale_place(
    bounds: VekaRect,
    _proposal: VekaProposal,
    subviews: *mut VekaSubviews,
    _user: *mut c_void,
) {
    let (mut x, mut y) = (bounds.x, bounds.y);
    for i in 0..unsafe { veka_subviews_count(subviews) } {
        let p = VekaProposal {
            width: -1.0,
            height: -1.0,
        };
        let d = unsafe { veka_subview_dimensions(subviews, i, p) };
        y += unsafe { veka_subview_value(subviews, i, c"step".as_ptr(), 0.0) };
        unsafe { veka_subview_place(subviews, i, x, y, VekaAlignment2d::TopLeading, p) };
        x += d.width;
        y += d.height;
    }
}

#[test]
fn grille_et_geometrie_en_c() {
    let e = unsafe {
        let carre = |w: f32, h: f32| veka_frame(veka_rectangle(), w, h);
        let l1 = [carre(50.0, 10.0), carre(20.0, 10.0)];
        let l2 = [
            veka_grid_column_alignment(carre(30.0, 10.0), VekaAlignment::Trailing),
            carre(20.0, 30.0),
        ];
        let l3 = [veka_grid_cell_unsized_axes(
            veka_grid_cell_anchor(
                veka_grid_cell_columns(carre(10.0, 10.0), 2),
                VekaAlignment2d::Center,
            ),
            true,
            false,
        )];
        let lignes = [
            veka_grid_row(l1.as_ptr(), l1.len()),
            veka_grid_row_aligned(VekaVerticalAlignment::Bottom, l2.as_ptr(), l2.len()),
            veka_grid_row(l3.as_ptr(), l3.len()),
        ];
        let grille = veka_grid(VekaAlignment2d::Leading, 10.0, 4.0, lignes.as_ptr(), lignes.len());

        let textes = [
            veka_font(veka_text(c"Petit".as_ptr()), VekaFont::Caption),
            veka_font(veka_text(c"Grand".as_ptr()), VekaFont::LargeTitle),
        ];
        let base = veka_hstack_vertical(
            -1.0,
            VekaVerticalAlignment::FirstTextBaseline,
            textes.as_ptr(),
            textes.len(),
        );
        let guide = veka_horizontal_alignment_guide(
            carre(20.0, 10.0),
            VekaAlignment::Leading,
            Some(guide_moitie),
            std::ptr::null_mut(),
        );
        let lecteur = veka_frame(
            veka_geometry_reader(Some(lire_geometrie), std::ptr::null_mut()),
            -1.0,
            40.0,
        );
        let diag = [
            carre(10.0, 10.0),
            veka_layout_value(carre(10.0, 10.0), c"step".as_ptr(), 5.0),
        ];
        let diagonale = veka_custom_layout(
            Some(diagonale_taille),
            Some(diagonale_place),
            std::ptr::null_mut(),
            diag.as_ptr(),
            diag.len(),
        );
        let pile = [veka_rectangle(), veka_rectangle()];
        let any = veka_frame(
            veka_any_layout(
                VekaLayoutKind::HStack,
                VekaAlignment::Center,
                0.0,
                pile.as_ptr(),
                pile.len(),
            ),
            100.0,
            10.0,
        );
        let tout = [grille, base, guide, lecteur, diagonale, any];
        let v = veka_vstack_aligned(0.0, VekaAlignment::Leading, tout.as_ptr(), tout.len());
        take(veka_coordinate_space(veka_padding(v, 20.0), c"zone".as_ptr())).unwrap()
    };
    let mut s = Surface::new(e);
    s.resize(Size::new(400.0, 600.0), 1.0);
    s.frame();
    let r = s.rects_of("Rectangle");
    // The grid.
    assert_eq!(r[0].max_x(), r[2].max_x());
    assert_eq!(r[1].x() - r[0].x(), 60.0);
    assert_eq!(r[2].max_y(), r[3].max_y());
    assert_eq!(r[4].center().x, (r[0].x() + r[1].max_x()) / 2.0);
    // The guide: the leading line of the stack falls 20 points before the rectangle.
    assert_eq!(r[5].x(), r[0].x() + 20.0);
    // The geometry reader.
    let t = s.texts();
    let lu = t
        .iter()
        .find(|t| t.contains(' ') && !t.contains("Petit"))
        .unwrap();
    let parts: Vec<f32> = lu.split(' ').map(|p| p.parse().unwrap()).collect();
    assert!(parts[0] > 300.0, "{lu}");
    assert!(parts[1] > 20.0, "{lu}");
    assert_eq!(parts[2], 0.0);
    // The custom layout: the second square starts 5 lower than the end of the first.
    assert_eq!(r[7].x(), r[6].max_x());
    assert_eq!(r[7].y(), r[6].max_y() + 5.0);
    // AnyLayout: side by side.
    assert_eq!(r[8].y(), r[9].y());
    assert_eq!(r[9].x(), r[8].max_x());
}

struct Jeu {
    model: *mut VekaShared,
    score: i32,
    vies: i32,
    lectures_score: i32,
    total: f64,
}

unsafe extern "C" fn vue_score(_cx: *mut VekaContext, user: *mut c_void) -> *mut VekaElement {
    let j = unsafe { &mut *(user as *mut Jeu) };
    j.lectures_score += 1;
    unsafe { veka_shared_read_key(j.model, 0) };
    let t = std::ffi::CString::new(format!("score {}", j.score)).unwrap();
    unsafe { veka_text(t.as_ptr()) }
}

unsafe extern "C" fn vue_vies(_cx: *mut VekaContext, user: *mut c_void) -> *mut VekaElement {
    let j = unsafe { &mut *(user as *mut Jeu) };
    unsafe { veka_shared_read_key(j.model, 1) };
    let echelle = unsafe { veka_environment_get_number(c"echelle".as_ptr(), 1.0) };
    let ptr = unsafe { veka_environment_get_pointer(c"jeu".as_ptr()) };
    assert_eq!(ptr, user);
    let t = std::ffi::CString::new(format!("vies {} x{echelle}", j.vies)).unwrap();
    unsafe { veka_text(t.as_ptr()) }
}

unsafe extern "C" fn total_vu(_cx: *mut VekaContext, value: f64, user: *mut c_void) {
    let j = unsafe { &mut *(user as *mut Jeu) };
    j.total = value;
}

#[test]
fn donnees_partagees_en_c() {
    let mut jeu = Box::new(Jeu {
        model: veka_shared_new(),
        score: 0,
        vies: 3,
        lectures_score: 0,
        total: 0.0,
    });
    let user = &mut *jeu as *mut Jeu as *mut c_void;
    let e = unsafe {
        let vues = [
            veka_preference(veka_view(None, Some(vue_score), user), c"poids".as_ptr(), 2.0),
            veka_preference(veka_view(None, Some(vue_vies), user), c"poids".as_ptr(), 5.0),
        ];
        let pile = veka_vstack(0.0, vues.as_ptr(), vues.len());
        let pile = veka_environment_number(pile, c"echelle".as_ptr(), 2.0);
        let pile = veka_environment_pointer(pile, c"jeu".as_ptr(), user);
        take(veka_on_preference_change(
            pile,
            c"poids".as_ptr(),
            VekaPreferenceReduce::Sum,
            0.0,
            Some(total_vu),
            user,
        ))
        .unwrap()
    };
    let mut s = Surface::new(e);
    s.resize(Size::new(200.0, 200.0), 1.0);
    s.frame();
    assert_eq!(s.texts(), vec!["score 0", "vies 3 x2"]);
    assert_eq!(jeu.total, 7.0);
    assert_eq!(jeu.lectures_score, 1);
    // Only the lives change: the score view is not evaluated again.
    jeu.vies = 2;
    unsafe { veka_shared_changed_key(jeu.model, 1) };
    s.frame();
    assert_eq!(s.texts(), vec!["score 0", "vies 2 x2"]);
    assert_eq!(jeu.lectures_score, 1);
    jeu.score = 10;
    unsafe { veka_shared_changed(jeu.model) };
    s.frame();
    assert_eq!(s.texts(), vec!["score 10", "vies 2 x2"]);
    assert_eq!(jeu.lectures_score, 2);
    drop(s);
    unsafe { veka_shared_free(jeu.model) };
}

struct Reglages {
    jour: *mut VekaState,
    ouvertes: Vec<String>,
}

unsafe extern "C" fn reglages_setup(cx: *mut VekaContext, user: *mut c_void) {
    let r = unsafe { &mut *(user as *mut Reglages) };
    let debut = VekaDateTime {
        year: 2026,
        month: 1,
        day: 31,
        hour: 9,
        minute: 0,
        second: 0,
    };
    r.jour = veka_state_new_date_time(cx, debut);
}

unsafe extern "C" fn reglages_body(_cx: *mut VekaContext, user: *mut c_void) -> *mut VekaElement {
    let r = unsafe { &mut *(user as *mut Reglages) };
    unsafe {
        let section = [
            veka_date_picker(
                c"Day".as_ptr(),
                r.jour,
                VekaDatePickerComponents::Date,
                std::ptr::null(),
                std::ptr::null(),
            ),
            veka_labeled_content(c"Version".as_ptr(), veka_text(c"0.40".as_ptr())),
        ];
        let rows = [
            veka_progress_view(c"Copying".as_ptr(), 3.0, 10.0),
            veka_gauge(
                0.4,
                0.0,
                1.0,
                c"CPU".as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
            ),
            veka_link(c"Veka".as_ptr(), c"https://veka.dev".as_ptr()),
            veka_control_size(
                veka_label_style(
                    veka_label(c"Wi-Fi".as_ptr(), c"wifi".as_ptr()),
                    VekaLabelStyle::IconOnly,
                ),
                VekaControlSize::Small,
            ),
            veka_form_section(c"General".as_ptr(), section.as_ptr(), section.len()),
        ];
        veka_form_style(veka_form(rows.as_ptr(), rows.len()), VekaFormStyle::Grouped)
    }
}

unsafe extern "C" fn ouvrir_adresse(url: *const std::ffi::c_char, user: *mut c_void) -> bool {
    let r = unsafe { &mut *(user as *mut Reglages) };
    r.ouvertes
        .push(unsafe { CStr::from_ptr(url) }.to_string_lossy().into_owned());
    true
}

unsafe extern "C" fn jour_fixe(_user: *mut c_void) -> VekaDateTime {
    VekaDateTime {
        year: 2030,
        month: 5,
        day: 1,
        hour: 8,
        minute: 0,
        second: 0,
    }
}

#[test]
fn controles_du_lot_5_en_c() {
    let mut r = Box::new(Reglages {
        jour: std::ptr::null_mut(),
        ouvertes: Vec::new(),
    });
    let user = &mut *r as *mut Reglages as *mut c_void;
    unsafe { veka_set_open_url(Some(ouvrir_adresse), user) };
    let e = unsafe { take(veka_view(Some(reglages_setup), Some(reglages_body), user)).unwrap() };
    let mut s = Surface::new(e);
    s.resize(Size::new(400.0, 500.0), 1.0);
    s.frame();
    let texts = s.texts();
    for t in [
        "Copying", "CPU", "Veka", "General", "Day", "Version", "0.40", "2026", "31",
    ] {
        assert!(texts.contains(&t.to_owned()), "{t} in {texts:?}");
    }
    assert_eq!(s.rects_of("Form").len(), 1);
    // The link opens its address with the host's function.
    let l = s.rects_of("Link")[0];
    let at = veka_ui::Point::new(l.x() + 4.0, l.y() + l.height() * 0.5);
    for ev in [
        InputEvent::PointerDown {
            position: at,
            button: PointerButton::Primary,
        },
        InputEvent::PointerUp {
            position: at,
            button: PointerButton::Primary,
        },
    ] {
        s.handle(ev);
    }
    s.frame();
    assert_eq!(r.ouvertes, vec!["https://veka.dev".to_owned()]);
    // The date state from C, changed from C.
    let mut d = veka_state_get_date_time(std::ptr::null_mut(), r.jour);
    assert_eq!((d.year, d.month, d.day), (2026, 1, 31));
    d.month = 2;
    veka_state_set_date_time(std::ptr::null_mut(), r.jour, d);
    s.frame();
    assert!(s.texts().contains(&"28".to_owned()), "{:?}", s.texts());
    // The host's clock.
    unsafe { veka_set_local_now(Some(jour_fixe), std::ptr::null_mut()) };
    assert_eq!(veka_date_time_now().year, 2030);
    unsafe { veka_set_local_now(None, std::ptr::null_mut()) };
    unsafe { veka_set_open_url(None, std::ptr::null_mut()) };
    drop(s);
}

struct Corbeille {
    ouverte: *mut VekaState,
    videe: u32,
}

unsafe extern "C" fn corbeille_setup(cx: *mut VekaContext, user: *mut c_void) {
    let c = unsafe { &mut *(user as *mut Corbeille) };
    c.ouverte = veka_state_new_bool(cx, true);
}

unsafe extern "C" fn vider(_cx: *mut VekaContext, user: *mut c_void) {
    unsafe { &mut *(user as *mut Corbeille) }.videe += 1;
}

unsafe extern "C" fn corbeille_body(_cx: *mut VekaContext, user: *mut c_void) -> *mut VekaElement {
    let c = unsafe { &mut *(user as *mut Corbeille) };
    unsafe {
        let boutons = [
            veka_button_role(
                veka_button(c"Empty".as_ptr(), Some(vider), user),
                VekaButtonRole::Destructive,
            ),
            veka_button_role(
                veka_button(c"Cancel".as_ptr(), None, std::ptr::null_mut()),
                VekaButtonRole::Cancel,
            ),
        ];
        veka_alert(
            veka_text(c"Trash".as_ptr()),
            c"Empty the trash?".as_ptr(),
            c.ouverte,
            boutons.as_ptr(),
            boutons.len(),
            c"You can't undo this.".as_ptr(),
        )
    }
}

#[test]
fn alertes_en_c() {
    let mut c = Box::new(Corbeille {
        ouverte: std::ptr::null_mut(),
        videe: 0,
    });
    let user = &mut *c as *mut Corbeille as *mut c_void;
    let e = unsafe { take(veka_view(Some(corbeille_setup), Some(corbeille_body), user)).unwrap() };
    let mut s = Surface::new(e);
    s.resize(Size::new(500.0, 400.0), 1.0);
    s.frame();
    let texts = s.texts();
    for t in ["Empty the trash?", "You can't undo this.", "Empty", "Cancel"] {
        assert!(texts.contains(&t.to_owned()), "{t} in {texts:?}");
    }
    // Escape runs Cancel: the alert closes, nothing is emptied.
    s.handle(InputEvent::Key {
        key: veka_foundation::Key::Escape,
        modifiers: veka_foundation::Modifiers::NONE,
        pressed: true,
        repeat: false,
    });
    s.frame();
    assert!(!veka_state_get_bool(std::ptr::null_mut(), c.ouverte));
    assert_eq!(c.videe, 0);
    // Open again; a destructive button is never the default one, so Enter does nothing, and a click
    // on it empties the trash.
    veka_state_set_bool(std::ptr::null_mut(), c.ouverte, true);
    for _ in 0..40 {
        s.frame();
    }
    s.handle(InputEvent::Key {
        key: veka_foundation::Key::Enter,
        modifiers: veka_foundation::Modifiers::NONE,
        pressed: true,
        repeat: false,
    });
    s.frame();
    assert_eq!(c.videe, 0);
    let texts = s.texts();
    let i = texts.iter().position(|t| t == "Empty").unwrap();
    let at = s.rects_of("Text")[i].center();
    for ev in [
        InputEvent::PointerDown {
            position: at,
            button: PointerButton::Primary,
        },
        InputEvent::PointerUp {
            position: at,
            button: PointerButton::Primary,
        },
    ] {
        s.handle(ev);
    }
    s.frame();
    assert_eq!(c.videe, 1);
    assert!(!veka_state_get_bool(std::ptr::null_mut(), c.ouverte));
    // A dialog without a visible title, whose actions are not all buttons: an error, nothing leaks.
    let bad = unsafe { [veka_text(c"no".as_ptr())] };
    let d = unsafe {
        veka_confirmation_dialog(
            veka_text(c"x".as_ptr()),
            c"t".as_ptr(),
            false,
            c.ouverte,
            bad.as_ptr(),
            1,
            std::ptr::null(),
        )
    };
    assert!(d.is_null());
    drop(s);
}

struct Classeur {
    chemin: *mut VekaState,
    recherche: *mut VekaState,
}

unsafe extern "C" fn classeur_setup(cx: *mut VekaContext, user: *mut c_void) {
    let c = unsafe { &mut *(user as *mut Classeur) };
    c.chemin = unsafe { veka_state_new_string(cx, c"".as_ptr()) };
    c.recherche = unsafe { veka_state_new_string(cx, c"".as_ptr()) };
}

unsafe extern "C" fn page_fichier(
    _cx: *mut VekaContext,
    value: *const c_char,
    _user: *mut c_void,
) -> *mut VekaElement {
    let name = unsafe { std::ffi::CStr::from_ptr(value) }
        .to_str()
        .unwrap()
        .to_owned();
    let text = CString::new(format!("The file {name}")).unwrap();
    let title = CString::new(name).unwrap();
    unsafe { veka_navigation_title(veka_text(text.as_ptr()), title.as_ptr()) }
}

unsafe extern "C" fn classeur_body(_cx: *mut VekaContext, user: *mut c_void) -> *mut VekaElement {
    let c = unsafe { &mut *(user as *mut Classeur) };
    unsafe {
        let liens = [
            veka_navigation_link(c"Waves".as_ptr(), c"Waves".as_ptr()),
            veka_navigation_link(c"Notes".as_ptr(), c"Notes".as_ptr()),
        ];
        let racine = veka_navigation_destination(
            veka_navigation_title(veka_vstack(8.0, liens.as_ptr(), 2), c"Files".as_ptr()),
            Some(page_fichier),
            std::ptr::null_mut(),
        );
        let pile = veka_navigation_stack(racine, c.chemin);
        let barre =
            veka_navigation_split_view_column_width(veka_text(c"Inbox".as_ptr()), 120.0, 160.0, 240.0);
        let vue = veka_navigation_split_view(barre, std::ptr::null_mut(), pile, std::ptr::null_mut());
        let items = [veka_toolbar_item(
            veka_button(c"New".as_ptr(), None, std::ptr::null_mut()),
            VekaToolbarItemPlacement::PrimaryAction,
        )];
        let vue = veka_toolbar(vue, items.as_ptr(), 1);
        veka_searchable(
            vue,
            c.recherche,
            VekaSearchFieldPlacement::Toolbar,
            c"Search".as_ptr(),
        )
    }
}

#[test]
fn navigation_en_c() {
    let mut c = Box::new(Classeur {
        chemin: std::ptr::null_mut(),
        recherche: std::ptr::null_mut(),
    });
    let user = &mut *c as *mut Classeur as *mut c_void;
    let e = unsafe { take(veka_view(Some(classeur_setup), Some(classeur_body), user)).unwrap() };
    let mut s = Surface::new(e);
    s.resize(Size::new(700.0, 400.0), 1.0);
    let mut t = 1_000_000_000u64;
    let mut settle = |s: &mut Surface| {
        for _ in 0..60 {
            t += 16_666_667;
            s.frame_at(veka_foundation::Instant::from_nanos(t));
        }
    };
    settle(&mut s);
    let texts = s.texts();
    for w in ["Files", "New", "Inbox", "Waves", "Notes"] {
        assert!(texts.contains(&w.to_owned()), "{w} in {texts:?}");
    }
    // The path from C: one value per line.
    unsafe { veka_state_set_string(std::ptr::null_mut(), c.chemin, c"Notes".as_ptr()) };
    settle(&mut s);
    assert!(
        s.texts().contains(&"The file Notes".to_owned()),
        "{:?}",
        s.texts()
    );
    // A link pushes its value on the path.
    unsafe { veka_state_set_string(std::ptr::null_mut(), c.chemin, c"".as_ptr()) };
    settle(&mut s);
    let texts = s.texts();
    let i = texts.iter().position(|t| t == "Waves").unwrap();
    let at = s.rects_of("Text")[i].center();
    for ev in [
        InputEvent::PointerDown {
            position: at,
            button: PointerButton::Primary,
        },
        InputEvent::PointerUp {
            position: at,
            button: PointerButton::Primary,
        },
    ] {
        s.handle(ev);
    }
    settle(&mut s);
    let path = unsafe { std::ffi::CStr::from_ptr(veka_state_get_string(std::ptr::null_mut(), c.chemin)) };
    assert_eq!(path.to_str().unwrap(), "Waves");
    assert!(s.texts().contains(&"The file Waves".to_owned()));
    drop(s);
}

unsafe extern "C" fn compte(_cx: *mut VekaContext, user: *mut c_void) {
    // SAFETY: a `Cell<u32>` of the test.
    let c = unsafe { &*(user as *const std::cell::Cell<u32>) };
    c.set(c.get() + 1);
}

#[test]
fn menus_d_app_en_c() {
    let count = std::cell::Cell::new(0u32);
    let user = &count as *const _ as *mut c_void;
    let e = unsafe {
        let count_line = veka_keyboard_shortcut(
            veka_button(c"Count words".as_ptr(), Some(compte), user),
            c"k".as_ptr(),
            VEKA_MODIFIER_COMMAND,
        );
        let tools = [count_line];
        let menu = veka_command_menu(c"Tools".as_ptr(), tools.as_ptr(), 1);
        let help = [veka_button(c"Guide".as_ptr(), None, std::ptr::null_mut())];
        let group = veka_command_group(
            VekaCommandGroupPosition::Replacing,
            VekaCommandGroupPlacement::Help,
            help.as_ptr(),
            1,
        );
        let commands = [menu, group];
        let body = [veka_menu_bar(), veka_text(c"Body".as_ptr())];
        let root = veka_vstack(0.0, body.as_ptr(), 2);
        take(veka_commands(root, commands.as_ptr(), 2)).unwrap()
    };
    let mut s = Surface::new(e);
    s.resize(Size::new(700.0, 400.0), 1.0);
    s.frame();
    let bar = s.menu_bar_for(false);
    let names: Vec<&str> = bar.menus.iter().map(|m| m.title.as_str()).collect();
    assert_eq!(names, ["File", "Edit", "Tools", "Help"]);
    let json = bar.to_json();
    assert!(
        json.contains("\"title\":\"Count words\",\"shortcut\":\""),
        "{json}"
    );
    let veka_foundation::menu::MenuItem::Action { id, .. } = &bar.menus[2].items[0] else {
        panic!()
    };
    s.perform_menu_item(*id);
    assert_eq!(count.get(), 1);
    assert!(
        s.texts().contains(&"Tools".to_owned()),
        "the bar drawn: {:?}",
        s.texts()
    );
}

#[test]
fn design_tokens_use_the_schema_abi() {
    // SAFETY: all strings are static and each owned handle is consumed once.
    unsafe {
        let mut item = veka_rectangle();
        for (modifier, param, token) in [
            (c"padding", c"all", c"medium"),
            (c"cornerRadius", c"radius", c"large"),
            (c"material", c"material", c"thin"),
        ] {
            let p = VekaParam {
                name: param.as_ptr(),
                value: veka_enum(token.as_ptr()),
            };
            item = veka_modifier(item, modifier.as_ptr(), &p, 1);
            assert!(!item.is_null());
        }
        veka_element_free(item);
    }
}

#[test]
fn annuler_en_c() {
    use crate::undo::*;
    use std::ffi::{CStr, c_void};
    thread_local! {
        static VALUE: std::cell::Cell<i32> = const { std::cell::Cell::new(0) };
        static FREED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    }
    unsafe extern "C" fn back(_cx: *mut crate::VekaContext, user: *mut c_void) {
        let old = user as usize as i32;
        let now = VALUE.with(|v| v.replace(old));
        // SAFETY: test.
        unsafe {
            veka_undo_register(
                c"Change".as_ptr(),
                Some(back),
                now as usize as *mut c_void,
                Some(freed),
            )
        };
    }
    unsafe extern "C" fn freed(_user: *mut c_void) {
        FREED.with(|f| f.set(f.get() + 1));
    }
    veka_undo_remove_all();
    VALUE.with(|v| v.set(1));
    // SAFETY: test.
    unsafe {
        veka_undo_begin_group(c"Change".as_ptr());
        veka_undo_register(c"".as_ptr(), Some(back), std::ptr::null_mut(), Some(freed));
        veka_undo_end_group();
        assert!(veka_undo_can_undo(false));
        assert_eq!(
            CStr::from_ptr(veka_undo_action_name(false)).to_str(),
            Ok("Change")
        );
    }
    assert!(veka_undo_undo());
    assert_eq!(VALUE.with(|v| v.get()), 0);
    assert!(veka_undo_can_undo(true));
    assert!(veka_undo_redo());
    assert_eq!(VALUE.with(|v| v.get()), 1);
    let before = FREED.with(|f| f.get());
    veka_undo_remove_all();
    assert!(
        FREED.with(|f| f.get()) > before,
        "{before} {}",
        FREED.with(|f| f.get())
    );
    assert!(!veka_undo_undo());
}

#[test]
fn accessibilite_en_c() {
    use crate::access::*;
    use veka_ui::access::accesskit::Role;
    // SAFETY: test.
    let e = unsafe {
        let t = crate::veka_text(c"42".as_ptr());
        let t = veka_accessibility_label(t, c"Unread".as_ptr());
        let t = veka_accessibility_hint(t, c"New mail".as_ptr());
        let t = veka_accessibility_identifier(t, c"unread".as_ptr());
        let t = veka_accessibility_sort_priority(t, 1.0);
        let h = veka_accessibility_heading(crate::veka_text(c"Inbox".as_ptr()), 1);
        let d = veka_accessibility_hidden(crate::veka_text(c"deco".as_ptr()), true);
        let items = [h, t, d];
        crate::take(crate::veka_vstack(0.0, items.as_ptr(), 3)).unwrap()
    };
    let mut s = veka_ui::Surface::new(e);
    s.resize(veka_ui::Size::new(300.0, 200.0), 1.0);
    s.frame();
    let nodes = s.accessibility_update().nodes;
    assert!(
        nodes
            .iter()
            .any(|(_, n)| n.value() == Some("Unread") && n.author_id() == Some("unread"))
    );
    assert!(
        nodes
            .iter()
            .any(|(_, n)| n.role() == Role::Heading && n.level() == Some(1))
    );
    assert!(!nodes.iter().any(|(_, n)| n.value() == Some("deco")));
}

#[test]
fn reglages_en_c() {
    use crate::storage::*;
    use std::ffi::{CStr, c_char, c_void};
    thread_local! {
        static COUNT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
        static SAVED: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
    }
    unsafe extern "C" fn load(_user: *mut c_void) -> *const c_char {
        c"{\"app\": {\"count\": 5}, \"scenes\": {}}".as_ptr()
    }
    unsafe extern "C" fn save(contents: *const c_char, _user: *mut c_void) {
        // SAFETY: test.
        let c = unsafe { CStr::from_ptr(contents) }.to_str().unwrap().to_owned();
        SAVED.with(|s| *s.borrow_mut() = c);
    }
    unsafe extern "C" fn setup(cx: *mut crate::VekaContext, _user: *mut c_void) {
        let s = veka_app_storage_new_int(cx, c"count".as_ptr(), 0);
        COUNT.with(|c| c.set(s as usize));
    }
    unsafe extern "C" fn body(cx: *mut crate::VekaContext, _user: *mut c_void) -> *mut crate::VekaElement {
        let s = COUNT.with(|c| c.get()) as *mut crate::VekaState;
        let n = crate::veka_state_get_int(cx, s);
        let t = std::ffi::CString::new(format!("count {n}")).unwrap();
        // SAFETY: test.
        unsafe { crate::veka_text(t.as_ptr()) }
    }
    assert_eq!(
        veka_app_storage_set_backend(Some(load), Some(save), std::ptr::null_mut()),
        0
    );
    // SAFETY: test.
    let e = unsafe { take(veka_view(Some(setup), Some(body), std::ptr::null_mut())).unwrap() };
    let mut s = veka_ui::Surface::new(e);
    s.resize(veka_ui::Size::new(300.0, 200.0), 1.0);
    s.frame();
    assert!(s.texts().contains(&"count 5".to_owned()), "{:?}", s.texts());
    let state = COUNT.with(|c| c.get()) as *mut crate::VekaState;
    crate::veka_state_set_int(std::ptr::null_mut(), state, 6);
    s.frame();
    assert!(s.texts().contains(&"count 6".to_owned()), "{:?}", s.texts());
    assert!(
        SAVED.with(|c| c.borrow().contains("\"count\": 6")),
        "{}",
        SAVED.with(|c| c.borrow().clone())
    );
    // SAFETY: test.
    assert_eq!(unsafe { veka_app_storage_remove(c"count".as_ptr()) }, 0);
    s.frame();
    assert!(s.texts().contains(&"count 0".to_owned()), "{:?}", s.texts());
    veka_ui::set_standard_defaults(veka_ui::UserDefaults::in_memory());
}

#[test]
fn documents_en_c() {
    use crate::documents::*;
    use std::ffi::{CStr, c_void};
    thread_local! {
        static DOC: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
        static TEXT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }
    let d = veka_app::BytesDocument::new(b"hello".to_vec());
    let raw = d.as_raw() as *mut VekaDocument;
    // SAFETY: test.
    unsafe {
        assert_eq!(CStr::from_ptr(veka_document_text(raw)).to_str(), Ok("hello"));
        assert_eq!(veka_document_set_text(raw, c"bonjour".as_ptr()), 0);
        let mut len = 0;
        let p = veka_document_bytes(raw, &mut len);
        assert_eq!(std::slice::from_raw_parts(p, len), b"bonjour");
    }
    // A text state tied to the document.
    unsafe extern "C" fn setup(cx: *mut crate::VekaContext, _user: *mut c_void) {
        let doc = DOC.with(|d| d.get()) as *mut VekaDocument;
        TEXT.with(|t| t.set(veka_document_text_state(cx, doc) as usize));
    }
    unsafe extern "C" fn body(_cx: *mut crate::VekaContext, _user: *mut c_void) -> *mut crate::VekaElement {
        let doc = DOC.with(|d| d.get()) as *mut VekaDocument;
        // SAFETY: test.
        unsafe { crate::veka_text(veka_document_text(doc)) }
    }
    DOC.with(|c| c.set(raw as usize));
    // SAFETY: test.
    let e = unsafe { take(veka_view(Some(setup), Some(body), std::ptr::null_mut())).unwrap() };
    let mut s = veka_ui::Surface::new(e);
    s.resize(veka_ui::Size::new(300.0, 200.0), 1.0);
    s.frame();
    assert!(s.texts().contains(&"bonjour".to_owned()), "{:?}", s.texts());
    let state = TEXT.with(|t| t.get()) as *mut crate::VekaState;
    // SAFETY: test.
    unsafe { crate::veka_state_set_string(std::ptr::null_mut(), state, c"salut".as_ptr()) };
    s.frame();
    assert_eq!(d.text(), "salut");
    assert!(s.texts().contains(&"salut".to_owned()), "{:?}", s.texts());
}

#[test]
fn traduction_en_c() {
    use crate::localization::*;
    use std::ffi::CStr;
    let json = c"{\"sourceLanguage\":\"en\",\"strings\":{\"Hello\":{\"localizations\":{\"fr\":{\"stringUnit\":{\"state\":\"translated\",\"value\":\"Bonjour\"}}}}}}";
    veka_ui::set_system_locale(veka_ui::Locale::new("fr-FR"));
    // SAFETY: test.
    unsafe {
        assert_eq!(veka_strings_load_source(json.as_ptr()), 0);
        assert_eq!(veka_strings_load_source(c"not json".as_ptr()), -1);
        assert_eq!(
            CStr::from_ptr(veka_localized(c"Hello".as_ptr())).to_str(),
            Ok("Bonjour")
        );
        assert_eq!(
            CStr::from_ptr(veka_localized(c"Other".as_ptr())).to_str(),
            Ok("Other")
        );
        let a = take(crate::veka_text(c"Hello".as_ptr())).unwrap();
        let b = take(veka_text_verbatim(c"Hello".as_ptr())).unwrap();
        let mut s = veka_ui::Surface::new(veka_ui::views::stack(veka_ui::Axis::Vertical, None, vec![a, b]));
        s.resize(veka_ui::Size::new(300.0, 200.0), 1.0);
        s.frame();
        assert_eq!(s.texts(), vec!["Bonjour", "Hello"]);
    }
    veka_strings_clear();
    veka_ui::set_system_locale(veka_ui::Locale::new("en-US"));
}

#[test]
fn pdf_en_c() {
    use crate::print::*;
    // SAFETY: test.
    unsafe {
        let mut len = 0;
        let p = veka_pdf(crate::veka_text(c"Hello".as_ptr()), 0.0, 0.0, &mut len);
        assert!(!p.is_null() && len > 100);
        assert!(std::slice::from_raw_parts(p, len).starts_with(b"%PDF-1.4"));
        let p = veka_pdf_pages(crate::veka_text(c"Hello".as_ptr()), 595.0, 842.0, 36.0, &mut len);
        let pdf = String::from_utf8_lossy(std::slice::from_raw_parts(p, len)).into_owned();
        assert!(pdf.contains("/MediaBox [0 0 595 842]"));
        assert!(veka_pdf_pages(crate::veka_text(c"Hello".as_ptr()), 0.0, 842.0, 0.0, &mut len).is_null());
    }
}

#[test]
fn notifications_en_c() {
    use std::cell::{Cell, RefCell};
    thread_local! {
        static GRANTED: Cell<Option<bool>> = const { Cell::new(None) };
        static CLICKED: RefCell<Vec<(String, Option<String>)>> = const { RefCell::new(Vec::new()) };
    }
    unsafe extern "C" fn granted(ok: bool, _: *mut std::ffi::c_void) {
        GRANTED.with(|g| g.set(Some(ok)));
    }
    unsafe extern "C" fn clicked(n: *const c_char, a: *const c_char, _: *mut std::ffi::c_void) {
        // SAFETY: strings given by Veka during the call.
        let read = |p: *const c_char| {
            unsafe { std::ffi::CStr::from_ptr(p) }
                .to_string_lossy()
                .into_owned()
        };
        CLICKED.with(|c| c.borrow_mut().push((read(n), (!a.is_null()).then(|| read(a)))));
    }
    // SAFETY: test.
    unsafe {
        veka_notifications_request_authorization(Some(granted), std::ptr::null_mut());
        assert_eq!(veka_notification_post(c"Done".as_ptr(), std::ptr::null()), 0);
        let actions = [VekaNotificationAction {
            id: c"show".as_ptr(),
            title: c"Show".as_ptr(),
        }];
        let n = VekaNotification {
            id: c"export".as_ptr(),
            title: c"Export".as_ptr(),
            subtitle: std::ptr::null(),
            body: c"Ready".as_ptr(),
            actions: actions.as_ptr(),
            action_count: 1,
            silent: true,
        };
        assert_eq!(veka_notification_post_ex(&n), 0);
        let requests = veka_ui::take_notification_requests();
        assert_eq!(requests.len(), 3);
        let veka_ui::NotificationRequest::Post(p) = &requests[2] else {
            panic!()
        };
        assert_eq!(
            (p.id.as_str(), p.body.as_str(), p.sound),
            ("export", "Ready", false)
        );
        assert_eq!(p.actions[0].title, "Show");

        veka_ui::deliver_notification_authorization(true);
        assert_eq!(GRANTED.with(|g| g.get()), Some(true));
        veka_notifications_on_response(Some(clicked), std::ptr::null_mut());
        veka_ui::deliver_notification_response(&veka_ui::NotificationResponse {
            notification: "export".into(),
            action: None,
        });
        assert_eq!(
            CLICKED.with(|c| c.borrow().clone()),
            vec![("export".to_owned(), None)]
        );

        // The modifier of spell checking builds.
        let field = veka_spell_checking(crate::veka_text(c"Hello".as_ptr()), true);
        assert!(!field.is_null());
        crate::veka_element_free(field);
    }
}

mod groupes_et_fichiers_en_c {
    use super::*;

    thread_local! {
        static ETAT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
        static CHOISIS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    unsafe extern "C" fn choisis(
        _cx: *mut VekaContext,
        paths: *const *const c_char,
        count: usize,
        _user: *mut c_void,
    ) {
        for i in 0..count {
            // SAFETY: `count` paths given by Veka during the call.
            let p = unsafe { CStr::from_ptr(*paths.add(i)) }
                .to_string_lossy()
                .into_owned();
            CHOISIS.with(|c| c.borrow_mut().push(p));
        }
    }

    unsafe extern "C" fn body(cx: *mut VekaContext, _user: *mut c_void) -> *mut VekaElement {
        unsafe {
            let show = veka_state_new_bool(cx, false);
            ETAT.with(|e| e.set(show as usize));
            let buttons = [veka_text(c"Back".as_ptr()), veka_text(c"Forward".as_ptr())];
            let group =
                veka_control_group(buttons.as_ptr(), buttons.len(), VekaControlGroupStyle::Navigation);
            let exts = [c"png".as_ptr()];
            veka_file_importer(
                group,
                show,
                exts.as_ptr(),
                exts.len(),
                true,
                Some(choisis),
                std::ptr::null_mut(),
            )
        }
    }

    #[test]
    fn groupes_et_fichiers_en_c() {
        let mut s = Surface::new(component(app::window_view(
            None,
            Some(body),
            std::ptr::null_mut(),
        )));
        s.resize(Size::new(300.0, 200.0), 1.0);
        s.frame();
        assert_eq!(s.rects_of("ControlGroup").len(), 1);
        let show = ETAT.with(|e| e.get()) as *mut VekaState;
        veka_state_set_bool(std::ptr::null_mut(), show, true);
        s.frame();
        let mut requests = veka_ui::take_file_dialog_requests();
        assert_eq!(requests.len(), 1);
        let veka_ui::FileDialogRequest::Import(r) = requests.remove(0) else {
            panic!()
        };
        assert_eq!((r.extensions(), r.multiple), (vec!["png".to_owned()], true));
        r.complete(vec!["/tmp/a.png".into()]);
        assert_eq!(
            CHOISIS.with(|c| c.borrow().clone()),
            vec!["/tmp/a.png".to_owned()]
        );
        assert!(!veka_state_get_bool(std::ptr::null_mut(), show));

        // SAFETY: test.
        unsafe {
            let app = veka_app_new();
            assert_eq!(
                veka_app_activation_policy(app, VekaActivationPolicy::Accessory),
                0
            );
            veka_app_free(app);
        }
    }
}

mod defilement_avance_en_c {
    use super::*;

    thread_local! {
        static ETAT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
        static PHASES: std::cell::RefCell<Vec<f32>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    unsafe extern "C" fn fondu(phase: f32, effect: *mut VekaVisualEffect, _user: *mut c_void) {
        PHASES.with(|p| p.borrow_mut().push(phase));
        // SAFETY: given by Veka during the call.
        unsafe { (*effect).opacity = 1.0 - phase.abs() };
    }

    unsafe extern "C" fn body(cx: *mut VekaContext, _user: *mut c_void) -> *mut VekaElement {
        unsafe {
            let id = veka_state_new_int(cx, 0);
            ETAT.with(|e| e.set(id as usize));
            let mut rows = Vec::new();
            for i in 0..20 {
                let r = veka_frame(veka_rectangle(), 280.0, 40.0);
                let r = veka_scroll_transition(r, 0, Some(fondu), std::ptr::null_mut());
                rows.push(veka_id(r, i));
            }
            let stack = veka_scroll_target_layout(veka_vstack(0.0, rows.as_ptr(), rows.len()));
            let sv = veka_scroll_view(crate::scroll::VEKA_SCROLL_VERTICAL, stack);
            let sv = veka_scroll_position(sv, id);
            let sv = veka_scroll_target_behavior(sv, VekaScrollTargetBehavior::ViewAligned);
            veka_content_margins(sv, 0.0, 0.0, 0.0, 0.0)
        }
    }

    #[test]
    fn defilement_avance_en_c() {
        let mut s = Surface::new(component(app::window_view(
            None,
            Some(body),
            std::ptr::null_mut(),
        )));
        s.resize(Size::new(300.0, 200.0), 1.0);
        s.frame();
        let id = ETAT.with(|e| e.get()) as *mut VekaState;
        veka_state_set_int(std::ptr::null_mut(), id, 10);
        for i in 0..60 {
            s.frame_at(veka_foundation::Instant::from_nanos(
                1_000_000_000 + i * 16_666_667,
            ));
        }
        let sv = s.rects_of("ScrollView")[0];
        let vstack = s.rects_of("VStack")[0];
        assert!((sv.y() - vstack.y() - 400.0).abs() < 0.5, "{sv:?} {vstack:?}");
        assert!(PHASES.with(|p| p.borrow().contains(&1.0)));
    }
}

mod images_distantes_en_c {
    use std::ffi::c_char;

    use super::*;

    /// A PNG of one pixel.
    const PIXEL: [u8; 70] = [
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0,
        31, 21, 196, 137, 0, 0, 0, 13, 73, 68, 65, 84, 120, 218, 99, 100, 248, 207, 80, 15, 0, 3, 134, 1,
        128, 90, 52, 125, 107, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
    ];

    thread_local! {
        static DEMANDES: std::cell::RefCell<Vec<(String, usize)>> = const { std::cell::RefCell::new(Vec::new()) };
        static PHASES: std::cell::RefCell<Vec<(VekaAsyncImagePhase, String)>> =
            const { std::cell::RefCell::new(Vec::new()) };
    }

    unsafe extern "C" fn chercher(url: *const c_char, request: *mut VekaImageRequest, _user: *mut c_void) {
        // SAFETY: given by Veka during the call.
        let url = unsafe { CStr::from_ptr(url) }.to_str().unwrap().to_owned();
        DEMANDES.with(|d| d.borrow_mut().push((url, request as usize)));
    }

    unsafe extern "C" fn phase(
        phase: VekaAsyncImagePhase,
        image: *mut VekaElement,
        error: *const c_char,
        _user: *mut c_void,
    ) -> *mut VekaElement {
        let error = if error.is_null() {
            String::new()
        } else {
            // SAFETY: given by Veka during the call.
            unsafe { CStr::from_ptr(error) }.to_string_lossy().into_owned()
        };
        PHASES.with(|p| p.borrow_mut().push((phase, error)));
        if image.is_null() { veka_rectangle() } else { image }
    }

    unsafe extern "C" fn body(_cx: *mut VekaContext, _user: *mut c_void) -> *mut VekaElement {
        unsafe {
            let a = c"https://example.com/a.png";
            let b = c"https://example.com/b.png";
            let items = [
                veka_async_image(a.as_ptr(), 1.0),
                veka_async_image_phases(
                    b.as_ptr(),
                    1.0,
                    false,
                    veka_animation_ease_in_out(0.3),
                    Some(phase),
                    std::ptr::null_mut(),
                ),
            ];
            veka_vstack(0.0, items.as_ptr(), items.len())
        }
    }

    #[test]
    fn images_distantes_en_c() {
        // SAFETY: test.
        unsafe { veka_set_image_fetcher(Some(chercher), std::ptr::null_mut()) };
        let mut s = Surface::new(component(app::window_view(
            None,
            Some(body),
            std::ptr::null_mut(),
        )));
        s.resize(Size::new(300.0, 200.0), 1.0);
        s.frame();
        assert_eq!(s.rects_of("ProgressView").len(), 1);
        let asked = DEMANDES.with(|d| std::mem::take(&mut *d.borrow_mut()));
        assert_eq!(asked.len(), 2);
        assert_eq!(asked[0].0, "https://example.com/a.png");
        let (a, b) = (asked[0].1, asked[1].1);
        // Answered from another thread, as a host's download does.
        std::thread::spawn(move || unsafe {
            veka_image_request_finish(a as *mut VekaImageRequest, PIXEL.as_ptr(), PIXEL.len());
            veka_image_request_fail(b as *mut VekaImageRequest, c"HTTP 404".as_ptr());
        })
        .join()
        .unwrap();
        s.frame();
        assert_eq!(s.rects_of("Image").len(), 1);
        assert_eq!(
            PHASES.with(|p| p.borrow().clone()),
            vec![
                (VekaAsyncImagePhase::Empty, String::new()),
                (VekaAsyncImagePhase::Failure, "HTTP 404".to_owned())
            ]
        );
        // SAFETY: test.
        unsafe {
            veka_image_reload(c"https://example.com/b.png".as_ptr());
            veka_image_cache_limit(0);
        }
        s.frame();
        // `b` is fetched again; `a`, forgotten by the cache, stays on screen until it is evaluated again.
        let again = DEMANDES.with(|d| std::mem::take(&mut *d.borrow_mut()));
        assert_eq!(again.len(), 1);
        assert_eq!(again[0].0, "https://example.com/b.png");
        // SAFETY: test (the request is answered so that it is freed).
        unsafe { veka_image_request_fail(again[0].1 as *mut VekaImageRequest, std::ptr::null()) };
        veka_image_cache_clear();
        veka_image_cache_limit(64 << 20);
        unsafe { veka_set_image_fetcher(None, std::ptr::null_mut()) };
    }
}

mod bulles_d_aide_en_c {
    use std::ffi::c_char;

    use super::*;

    thread_local! {
        static CLICS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    unsafe extern "C" fn clic(id: *const c_char, _user: *mut c_void) {
        // SAFETY: given by Veka during the call.
        CLICS.with(|c| {
            c.borrow_mut()
                .push(unsafe { CStr::from_ptr(id) }.to_string_lossy().into_owned())
        });
    }

    unsafe extern "C" fn body(_cx: *mut VekaContext, _user: *mut c_void) -> *mut VekaElement {
        let tip = VekaTip {
            id: c"fav".as_ptr(),
            title: c"Favorites".as_ptr(),
            message: std::ptr::null(),
            image: c"star".as_ptr(),
            action_title: c"Learn more".as_ptr(),
            action: Some(clic),
            user: std::ptr::null_mut(),
            event: c"opened".as_ptr(),
            event_count: 0,
            hidden: false,
            max_display_count: 0,
            ignores_frequency: false,
        };
        // SAFETY: test.
        unsafe { veka_tip_view(&tip) }
    }

    #[test]
    fn bulles_d_aide_en_c() {
        veka_ui::set_standard_defaults(veka_ui::UserDefaults::in_memory());
        veka_tips_reset();
        let mut s = Surface::new(component(app::window_view(
            None,
            Some(body),
            std::ptr::null_mut(),
        )));
        s.resize(Size::new(400.0, 200.0), 1.0);
        s.frame();
        assert!(s.rects_of("Button").is_empty());
        // SAFETY: test.
        unsafe { veka_tip_donate(c"opened".as_ptr()) };
        s.frame();
        s.frame();
        let button = s.rects_of("Button")[0].center();
        s.handle(InputEvent::PointerDown {
            position: button,
            button: PointerButton::Primary,
        });
        s.handle(InputEvent::PointerUp {
            position: button,
            button: PointerButton::Primary,
        });
        assert_eq!(CLICS.with(|c| c.borrow().clone()), vec!["fav".to_owned()]);
        // SAFETY: test.
        unsafe { veka_tip_invalidate(c"fav".as_ptr(), VekaTipInvalidationReason::ActionPerformed) };
        s.frame();
        assert!(s.rects_of("Button").is_empty());
    }
}

mod video {
    use super::*;

    #[test]
    fn a_video_in_c() {
        // SAFETY: test.
        unsafe {
            let v = veka_video_new(c"dive_360_TB.mp4".as_ptr());
            assert_eq!(veka_video_status(v), VekaVideoStatus::Idle);
            veka_video_set_volume(v, 0.5);
            veka_video_seek(v, 3.0);
            assert_eq!((veka_video_volume(v), veka_video_time(v)), (0.5, 3.0));
            assert_eq!(veka_video_duration(v), 0.0);
            veka_video_set_mode(v, VekaVideoProjection::Fisheye200, VekaVideoStereo::Mono);
            veka_video_look(v, 10.0, 0.0, 1.0);
            veka_video_add_subtitles(
                v,
                c"English".as_ptr(),
                c"00:00:01.000 --> 00:00:09.000\nHello\n".as_ptr(),
            );
            veka_video_show_subtitles(v, 0);
            // No engine in the tests: it says so, and the player shows it.
            veka_video_play(v);
            assert_eq!(veka_video_status(v), VekaVideoStatus::Failed);
            assert!(!veka_video_is_playing(v));
            let e = take(veka_video_player(v)).unwrap();
            veka_video_free(v);
            let mut s = Surface::new(e);
            s.resize(Size::new(600.0, 400.0), 1.0);
            s.frame();
            let texts = s.texts().join("|");
            assert!(texts.contains("This system cannot play videos."), "{texts}");
            assert!(veka_video_view(std::ptr::null()).is_null());
        }
    }
}

/// Web pages: what C asks reaches the page, what the page says reaches C.
mod web {
    use super::*;
    use veka_ui::web::{WebCommand, set_web_engine};

    unsafe extern "C" fn answer(json: *const c_char, error: *const c_char, user: *mut c_void) {
        assert!(error.is_null());
        // SAFETY: test.
        unsafe { *user.cast::<String>() = std::ffi::CStr::from_ptr(json).to_str().unwrap().into() };
    }

    #[test]
    fn a_web_page_from_c() {
        set_web_engine(true);
        // SAFETY: test.
        unsafe {
            let page = veka_web_page_new(c"ffi-web".as_ptr());
            let mut s = Surface::new(Box::from_raw(veka_web_browser(page, std::ptr::null(), false)).element);
            s.resize(Size::new(600.0, 400.0), 1.0);
            s.frame();
            let shown = s.web_pages()[0].page.clone();
            veka_web_page_load(page, c"veka.dev".as_ptr());
            assert!(matches!(&shown.take_commands()[..], [WebCommand::Load(u)] if u == "https://veka.dev"));
            shown.update_info(|i| {
                i.title = "Veka".into();
                i.can_go_back = true;
            });
            let title = std::ffi::CStr::from_ptr(veka_web_page_text(page, VekaWebText::Title));
            assert_eq!(title, c"Veka");
            assert!(veka_web_page_can_go(page, false) && !veka_web_page_can_go(page, true));
            let mut got = String::new();
            veka_web_page_call_javascript(page, c"1+1".as_ptr(), Some(answer), (&raw mut got).cast());
            for c in shown.take_commands() {
                if let WebCommand::Script(_, done) = c {
                    done(Ok("2".into()));
                }
            }
            assert_eq!(got, "2");
            veka_web_page_free(page);
            assert!(veka_web_view(std::ptr::null()).is_null());
        }
    }
}

mod system_services {
    use super::*;
    use veka_ui::{AppIcon, AppProgress, press_global_shortcut};

    unsafe extern "C" fn count(_: *mut VekaContext, user: *mut c_void) {
        // SAFETY: test.
        unsafe { *user.cast::<u32>() += 1 };
    }

    #[test]
    fn the_services_of_the_system_from_c() {
        let (k, m) = (
            veka_foundation::Key::Character('k'),
            veka_foundation::Modifiers::ALT,
        );
        let mut n = 0u32;
        let user = (&raw mut n).cast::<c_void>();
        // SAFETY: test.
        unsafe {
            let id = veka_global_shortcut_register(c"k".as_ptr(), VEKA_MODIFIER_OPTION, Some(count), user);
            assert_ne!(id, 0);
            assert!(press_global_shortcut(k, m));
            veka_global_shortcut_unregister(id);
            veka_global_shortcut_unregister(id);
            veka_global_shortcut_unregister(0);
            assert!(!press_global_shortcut(k, m));
            // A plain letter would be taken away from every app.
            assert_eq!(
                veka_global_shortcut_register(c"k".as_ptr(), 0, Some(count), user),
                0
            );
            let e = veka_on_global_shortcut(
                veka_text(c"a".as_ptr()),
                c"k".as_ptr(),
                VEKA_MODIFIER_OPTION,
                Some(count),
                user,
            );
            let mut s = Surface::new(Box::from_raw(e).element);
            s.resize(Size::new(100.0, 100.0), 1.0);
            s.frame();
            assert!(press_global_shortcut(k, m));
            drop(s);
            assert!(!press_global_shortcut(k, m));
            assert_eq!(n, 2);

            assert_eq!(veka_launch_at_login(), VEKA_LOGIN_DISABLED);
            assert_eq!(veka_set_launch_at_login(true), 0);
            assert_eq!(veka_launch_at_login(), VEKA_LOGIN_ENABLED);

            veka_app_icon_set_badge(c"12".as_ptr());
            veka_app_icon_set_progress(VEKA_APP_PROGRESS_PAUSED, 0.5);
            assert_eq!(AppIcon::badge(), "12");
            assert_eq!(AppIcon::progress(), Some(AppProgress::Paused(0.5)));
            veka_app_icon_set_badge(std::ptr::null());
            veka_app_icon_set_progress(VEKA_APP_PROGRESS_NONE, 0.0);
            assert_eq!((AppIcon::badge().as_str(), AppIcon::progress()), ("", None));

            let mut value = std::ptr::null();
            assert_eq!(veka_secret_get(c"token".as_ptr(), &mut value), 0);
            assert!(value.is_null());
            assert_eq!(veka_secret_set(c"token".as_ptr(), c"abc".as_ptr()), 0);
            assert_eq!(veka_secret_get(c"token".as_ptr(), &mut value), 0);
            assert_eq!(std::ffi::CStr::from_ptr(value), c"abc");
            assert_eq!(veka_secret_set(c"token".as_ptr(), std::ptr::null()), 0);
            assert_eq!(veka_secret_get(c"token".as_ptr(), &mut value), 0);
            assert!(value.is_null());
        }
    }
}
