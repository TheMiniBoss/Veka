//! Colora in C: paints (color, token, gradients), themes, light / dark mode and adjustments.
//!
//! Ownership: a `VekaPaint*` passed to a function is **consumed**, as an element (even on error);
//! `veka_paint_copy` keeps one. A `VekaTheme*` stays with the C side: it creates it once, lends it to
//! `veka_theme` as many times as it wants and frees it with `veka_theme_free`.

use std::ffi::c_char;
use std::rc::Rc;
use std::sync::Arc;

use veka_colora::{
    AngularGradient, ColorSpace, EllipticalGradient, Gradient, Hierarchy, Ink, LinearGradient, MeshGradient,
    MeshPoint, Paint, RadialGradient, Stop, Theme, Token, UnitPoint,
};
use veka_ui::schema::{Params, Value};

use crate::value::VekaColor;
use crate::{VekaElement, build_boxed, guard, string, take};

/// A paint: color, theme token or gradient. Opaque.
pub struct VekaPaint {
    pub(crate) paint: Paint,
}

/// A Colora theme. Opaque.
pub struct VekaTheme {
    pub(crate) theme: Arc<Theme>,
}

/// A point in the rectangle of a shape: (0, 0) at the top left, (1, 1) at the bottom right.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VekaUnitPoint {
    pub x: f32,
    pub y: f32,
}

impl From<VekaUnitPoint> for UnitPoint {
    fn from(p: VekaUnitPoint) -> Self {
        UnitPoint::new(p.x, p.y)
    }
}

pub const VEKA_UNIT_TOP_LEADING: VekaUnitPoint = VekaUnitPoint { x: 0.0, y: 0.0 };
pub const VEKA_UNIT_TOP: VekaUnitPoint = VekaUnitPoint { x: 0.5, y: 0.0 };
pub const VEKA_UNIT_TOP_TRAILING: VekaUnitPoint = VekaUnitPoint { x: 1.0, y: 0.0 };
pub const VEKA_UNIT_LEADING: VekaUnitPoint = VekaUnitPoint { x: 0.0, y: 0.5 };
pub const VEKA_UNIT_CENTER: VekaUnitPoint = VekaUnitPoint { x: 0.5, y: 0.5 };
pub const VEKA_UNIT_TRAILING: VekaUnitPoint = VekaUnitPoint { x: 1.0, y: 0.5 };
pub const VEKA_UNIT_BOTTOM_LEADING: VekaUnitPoint = VekaUnitPoint { x: 0.0, y: 1.0 };
pub const VEKA_UNIT_BOTTOM: VekaUnitPoint = VekaUnitPoint { x: 0.5, y: 1.0 };
pub const VEKA_UNIT_BOTTOM_TRAILING: VekaUnitPoint = VekaUnitPoint { x: 1.0, y: 1.0 };

/// Any point (`VEKA_UNIT_CENTER`… for the usual ones).
#[unsafe(no_mangle)]
pub extern "C" fn veka_unit_point(x: f32, y: f32) -> VekaUnitPoint {
    VekaUnitPoint { x, y }
}

/// Level of a token: 100%, 60%, 30% or 18% opacity.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaHierarchy {
    Primary,
    Secondary,
    Tertiary,
    Quaternary,
}

impl From<VekaHierarchy> for Hierarchy {
    fn from(h: VekaHierarchy) -> Self {
        match h {
            VekaHierarchy::Primary => Hierarchy::Primary,
            VekaHierarchy::Secondary => Hierarchy::Secondary,
            VekaHierarchy::Tertiary => Hierarchy::Tertiary,
            VekaHierarchy::Quaternary => Hierarchy::Quaternary,
        }
    }
}

/// Space in which a gradient interpolates (Oklab by default).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaColorSpace {
    Oklab,
    OkLch,
    Linear,
    Srgb,
}

impl From<VekaColorSpace> for ColorSpace {
    fn from(s: VekaColorSpace) -> Self {
        match s {
            VekaColorSpace::Oklab => ColorSpace::Oklab,
            VekaColorSpace::OkLch => ColorSpace::OkLch,
            VekaColorSpace::Linear => ColorSpace::Linear,
            VekaColorSpace::Srgb => ColorSpace::Srgb,
        }
    }
}

/// Light or dark mode.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaColorScheme {
    Light,
    Dark,
}

/// A gradient stop: a color, or a token if `token` is not NULL, at the position `location` (0 to 1).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaStop {
    pub color: VekaColor,
    pub token: *const c_char,
    pub hierarchy: VekaHierarchy,
    pub location: f32,
}

fn boxed(paint: Paint) -> *mut VekaPaint {
    Box::into_raw(Box::new(VekaPaint { paint }))
}

/// Takes back a paint given by C.
pub(crate) unsafe fn take_paint(paint: *mut VekaPaint) -> Result<Paint, String> {
    if paint.is_null() {
        return Err("peinture NULL".into());
    }
    // SAFETY: pointer obtained from `boxed` and not consumed yet (contract of the API).
    Ok(unsafe { Box::from_raw(paint) }.paint)
}

unsafe fn colors<'a>(colors: *const VekaColor, count: usize) -> Result<&'a [VekaColor], String> {
    if count == 0 {
        return Ok(&[]);
    }
    if colors.is_null() {
        return Err("NULL array of colors".into());
    }
    // SAFETY: `count` readable colors (contract of the API).
    Ok(unsafe { std::slice::from_raw_parts(colors, count) })
}

unsafe fn gradient(c: *const VekaColor, count: usize) -> Result<Gradient, String> {
    // SAFETY: contract of the API.
    let c = unsafe { colors(c, count) }?;
    Ok(Gradient::new(c.iter().map(|&c| veka_foundation::Color::from(c))))
}

// --- Peintures -------------------------------------------------------------------------------

/// Une couleur unie.
#[unsafe(no_mangle)]
pub extern "C" fn veka_solid(color: VekaColor) -> *mut VekaPaint {
    boxed(Paint::Solid(color.into()))
}

/// A theme token by its name (`"Accent"`, `"Foreground"`, `"Brand.Background"`…). An unknown token shows in
/// magenta.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_token(name: *const c_char, hierarchy: VekaHierarchy) -> *mut VekaPaint {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let name = unsafe { string(name, "token") }?;
        Ok(boxed(Paint::Token(Token::named(name), hierarchy.into())))
    })
}

/// Linear gradient from `from` to `to`, colors spread evenly.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_linear_gradient(
    colors: *const VekaColor,
    count: usize,
    from: VekaUnitPoint,
    to: VekaUnitPoint,
) -> *mut VekaPaint {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let g = unsafe { gradient(colors, count) }?;
        Ok(boxed(
            LinearGradient::with(g).from(from.into()).to(to.into()).into(),
        ))
    })
}

/// Radial gradient around `center`, radii in points.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_radial_gradient(
    colors: *const VekaColor,
    count: usize,
    center: VekaUnitPoint,
    start_radius: f32,
    end_radius: f32,
) -> *mut VekaPaint {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let g = unsafe { gradient(colors, count) }?;
        Ok(boxed(
            RadialGradient::with(g, end_radius)
                .center(center.into())
                .start_radius(start_radius)
                .into(),
        ))
    })
}

/// Elliptical gradient: radii as a fraction of half the size of the shape (0 to 1).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_elliptical_gradient(
    colors: *const VekaColor,
    count: usize,
    center: VekaUnitPoint,
    start_fraction: f32,
    end_fraction: f32,
) -> *mut VekaPaint {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let g = unsafe { gradient(colors, count) }?;
        Ok(boxed(
            EllipticalGradient::with(g)
                .center(center.into())
                .fractions(start_fraction, end_fraction)
                .into(),
        ))
    })
}

/// Angular gradient around `center`: angles in degrees, clockwise from the right.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_angular_gradient(
    colors: *const VekaColor,
    count: usize,
    center: VekaUnitPoint,
    start_angle: f32,
    end_angle: f32,
) -> *mut VekaPaint {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let g = unsafe { gradient(colors, count) }?;
        Ok(boxed(
            AngularGradient::with(g)
                .center(center.into())
                .angles(start_angle, end_angle)
                .into(),
        ))
    })
}

/// Mesh gradient of `width` × `height` points (at least 2 × 2), colors row by row. `positions` may be NULL:
/// regular grid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_mesh_gradient(
    width: usize,
    height: usize,
    positions: *const VekaUnitPoint,
    colors: *const VekaColor,
) -> *mut VekaPaint {
    guard(std::ptr::null_mut(), || {
        if width < 2 || height < 2 {
            return Err("mesh gradient: at least 2 × 2 points".into());
        }
        let n = width * height;
        // SAFETY: contract of the API.
        let c = unsafe { self::colors(colors, n) }?;
        let mut mesh = MeshGradient::grid(width, height, c.iter().map(|&c| veka_foundation::Color::from(c)));
        if !positions.is_null() {
            // SAFETY: `width × height` readable points (contract of the API).
            let pos = unsafe { std::slice::from_raw_parts(positions, n) };
            for (point, &p) in mesh.points.iter_mut().zip(pos) {
                *point = MeshPoint {
                    position: p.into(),
                    ink: point.ink.clone(),
                };
            }
        }
        Ok(boxed(mesh.into()))
    })
}

/// Replaces the stops of a gradient (to put tokens or free positions in it). For a mesh gradient, the colors
/// of the points in order (the positions of the stops are ignored). `paint` is consumed; returns the changed
/// paint, or NULL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_paint_stops(
    paint: *mut VekaPaint,
    stops: *const VekaStop,
    count: usize,
) -> *mut VekaPaint {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let mut paint = unsafe { take_paint(paint) }?;
        if count > 0 && stops.is_null() {
            return Err("NULL array of stops".into());
        }
        let raw = if count == 0 {
            &[][..]
        } else {
            // SAFETY: `count` readable stops (contract of the API).
            unsafe { std::slice::from_raw_parts(stops, count) }
        };
        let mut list = Vec::with_capacity(count);
        for s in raw {
            let ink = if s.token.is_null() {
                Ink::Color(s.color.into())
            } else {
                // SAFETY: contract of the API.
                let name = unsafe { string(s.token, "jeton") }?;
                Ink::Token(Token::named(name), s.hierarchy.into())
            };
            list.push(Stop::new(ink, s.location));
        }
        let gradient = match &mut paint {
            Paint::Linear(g) => &mut g.gradient,
            Paint::Radial(g) => &mut g.gradient,
            Paint::Elliptical(g) => &mut g.gradient,
            Paint::Angular(g) => &mut g.gradient,
            Paint::Mesh(m) => {
                for (point, stop) in m.points.iter_mut().zip(list) {
                    point.ink = stop.ink;
                }
                return Ok(boxed(paint));
            }
            Paint::Solid(_) | Paint::Token(..) => return Err("veka_paint_stops: not a gradient".into()),
        };
        gradient.stops = list;
        Ok(boxed(paint))
    })
}

/// Chooses the interpolation space of a gradient. `paint` is consumed; returns the changed paint (unchanged
/// if it is not a gradient).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_paint_space(paint: *mut VekaPaint, space: VekaColorSpace) -> *mut VekaPaint {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let mut paint = unsafe { take_paint(paint) }?;
        let space = space.into();
        match &mut paint {
            Paint::Linear(g) => g.gradient.space = space,
            Paint::Radial(g) => g.gradient.space = space,
            Paint::Elliptical(g) => g.gradient.space = space,
            Paint::Angular(g) => g.gradient.space = space,
            Paint::Mesh(m) => m.space = space,
            Paint::Solid(_) | Paint::Token(..) => {}
        }
        Ok(boxed(paint))
    })
}

/// A copy of the paint (which is not consumed).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_paint_copy(paint: *const VekaPaint) -> *mut VekaPaint {
    guard(std::ptr::null_mut(), || {
        if paint.is_null() {
            return Err("peinture NULL".into());
        }
        // SAFETY: valid paint (contract of the API).
        Ok(boxed(unsafe { &*paint }.paint.clone()))
    })
}

/// Frees a paint that was given to nobody.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_paint_free(paint: *mut VekaPaint) {
    if !paint.is_null() {
        // SAFETY: contract of the API.
        drop(unsafe { take_paint(paint) });
    }
}

// --- Modifiers -------------------------------------------------------------------------------

/// A modifier with a paint: the element and the paint are consumed.
unsafe fn modify_paint(
    element: *mut VekaElement,
    paint: *mut VekaPaint,
    name: &str,
    extra: Params,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API. Both are taken back before any error.
        let child = unsafe { take(element) };
        let paint = unsafe { take_paint(paint) };
        let (child, paint) = (child?, paint?);
        let mut params = Params::new().with("paint", Value::Paint(paint));
        params.0.extend(extra.0);
        build_boxed(name, params, vec![child])
    })
}

unsafe fn modify(element: *mut VekaElement, name: &str, params: Params) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let child = unsafe { take(element) }?;
        build_boxed(name, params, vec![child])
    })
}

/// Fills a shape with a paint (consumed).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_fill_paint(
    element: *mut VekaElement,
    paint: *mut VekaPaint,
) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe { modify_paint(element, paint, "fill", Params::new()) }
}

/// Outline of a shape with a paint (consumed).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_stroke_paint(
    element: *mut VekaElement,
    paint: *mut VekaPaint,
    line_width: f32,
) -> *mut VekaElement {
    let extra = Params::new().with("lineWidth", Value::Float(line_width as f64));
    // SAFETY: contract of the API.
    unsafe { modify_paint(element, paint, "stroke", extra) }
}

/// Color of the text and of the unfilled shapes of the content (paint consumed).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_foreground_paint(
    element: *mut VekaElement,
    paint: *mut VekaPaint,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API. Both are taken back before any error.
        let (child, paint) = unsafe { (take(element), take_paint(paint)) };
        let (child, paint) = (child?, paint?);
        let params = Params::new().with("primary", Value::Paint(paint));
        build_boxed("foregroundStyle", params, vec![child])
    })
}

/// Accent color of the content (paint consumed).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_tint_paint(
    element: *mut VekaElement,
    paint: *mut VekaPaint,
) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe { modify_paint(element, paint, "tint", Params::new()) }
}

/// Background behind the content (paint consumed).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_background_paint(
    element: *mut VekaElement,
    paint: *mut VekaPaint,
) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe { modify_paint(element, paint, "background", Params::new()) }
}

/// Applies a theme to the content. The theme is not consumed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_theme(element: *mut VekaElement, theme: *const VekaTheme) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let child = unsafe { take(element) }?;
        if theme.is_null() {
            return Err("NULL theme".into());
        }
        // SAFETY: valid theme (contract of the API).
        let theme = unsafe { &*theme }.theme.clone();
        build_boxed(
            "theme",
            Params::new().with("theme", Value::Theme(theme)),
            vec![child],
        )
    })
}

/// Forces the light or dark mode of the content (otherwise: the one of the system).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_color_scheme(
    element: *mut VekaElement,
    scheme: VekaColorScheme,
) -> *mut VekaElement {
    let name = match scheme {
        VekaColorScheme::Light => "light",
        VekaColorScheme::Dark => "dark",
    };
    let params = Params::new().with("scheme", Value::Enum(Rc::from(name)));
    // SAFETY: contract of the API.
    unsafe { modify(element, "colorScheme", params) }
}

/// A color adjustment: a single parameter `amount`.
unsafe fn adjust(element: *mut VekaElement, name: &str, amount: f32) -> *mut VekaElement {
    let params = Params::new().with("amount", Value::Float(amount as f64));
    // SAFETY: contract of the API.
    unsafe { modify(element, name, params) }
}

/// Adds `amount` (-1 to 1) to each component of the colors of the content.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_brightness(element: *mut VekaElement, amount: f32) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe { adjust(element, "brightness", amount) }
}

/// Contrast of the content (1 = unchanged).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_contrast(element: *mut VekaElement, amount: f32) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe { adjust(element, "contrast", amount) }
}

/// Saturation of the content (0 = gray, 1 = unchanged).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_saturation(element: *mut VekaElement, amount: f32) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe { adjust(element, "saturation", amount) }
}

/// Hue rotation of the content, in degrees.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_hue_rotation(element: *mut VekaElement, amount: f32) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe { adjust(element, "hueRotation", amount) }
}

/// Grayscale (0 = unchanged, 1 = entirely gray).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_grayscale(element: *mut VekaElement, amount: f32) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe { adjust(element, "grayscale", amount) }
}

// --- Themes ----------------------------------------------------------------------------------

/// An empty theme: any missing token comes from `parent` (which may be NULL), then from Veka. The parent is
/// copied: changing it afterwards does not change this theme.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_theme_new(name: *const c_char, parent: *const VekaTheme) -> *mut VekaTheme {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let name = unsafe { string(name, "name of the theme") }?;
        let mut theme = Theme::new(name);
        if !parent.is_null() {
            // SAFETY: valid theme (contract of the API).
            theme = theme.parent(unsafe { &*parent }.theme.clone());
        }
        Ok(Box::into_raw(Box::new(VekaTheme {
            theme: Arc::new(theme),
        })))
    })
}

/// Value of a token in light mode and in dark mode (`dark` NULL: the same). The paints are consumed. Returns
/// 0, or -1 on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_theme_set_color(
    theme: *mut VekaTheme,
    token: *const c_char,
    light: *mut VekaPaint,
    dark: *mut VekaPaint,
) -> i32 {
    guard(-1, || {
        // SAFETY: contract of the API. The paints are taken back before any error.
        let light = unsafe { take_paint(light) };
        let dark = if dark.is_null() {
            None
        } else {
            Some(unsafe { take_paint(dark) })
        };
        let light = light?;
        let dark = match dark {
            Some(d) => d?,
            None => light.clone(),
        };
        let token = unsafe { string(token, "token") }?;
        if theme.is_null() {
            return Err("NULL theme".into());
        }
        // SAFETY: theme valid and exclusive during the call (contract of the API).
        let t = Arc::make_mut(&mut unsafe { &mut *theme }.theme);
        *t = std::mem::take(t).color(Token::named(token), light, dark);
        Ok(0)
    })
}

/// A design measure of the theme (`"CornerRadius.Card"`…). Returns 0, or -1 on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_theme_set_metric(
    theme: *mut VekaTheme,
    name: *const c_char,
    value: f32,
) -> i32 {
    guard(-1, || {
        // SAFETY: contract of the API.
        let name = unsafe { string(name, "measure") }?;
        if theme.is_null() {
            return Err("NULL theme".into());
        }
        // SAFETY: theme valid and exclusive during the call (contract of the API).
        let t = Arc::make_mut(&mut unsafe { &mut *theme }.theme);
        *t = std::mem::take(t).metric(name, value);
        Ok(0)
    })
}

/// Frees a theme. The elements that use it keep their copy.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_theme_free(theme: *mut VekaTheme) {
    if !theme.is_null() {
        // SAFETY: pointer obtained from `veka_theme_new` (contract of the API).
        drop(unsafe { Box::from_raw(theme) });
    }
}
