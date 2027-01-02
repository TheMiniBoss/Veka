//! The settings of a `.vk` `window`: read once here, for the windows of `veka-app` and for the window
//! previews of `VkPreview`.

use veka_foundation::{Point, Size, WindowLevel};
use veka_ui::window::{PreviewBackdrop, PreviewChrome, PreviewWindow};

use crate::value::Val;

/// The settings of a `window` (`title:`, `width:`, `height:`, `minWidth:`, `minHeight:`, `resizable:`,
/// `chrome: .system / .hidden / .custom / .transparent`, `backdrop: .none / .mica / .micaAlt / .acrylic`,
/// `level: .desktop / .normal / .floating`, `activates:`, `inTaskSwitcher:`, `visible:`,
/// `captureBehind:`, `restoresFrame:`, `x:` and `y:`),
/// over the defaults of [`PreviewWindow::new`] with the title `id`. `style` stays the platform's.
pub fn window_settings(id: &str, args: &[(Option<String>, Val)]) -> Result<PreviewWindow, String> {
    let mut w = PreviewWindow::new(id);
    let num = |l: &str, v: &Val| {
        v.as_f64()
            .map(|n| n as f32)
            .ok_or_else(|| format!("`{l}:`: a number is expected"))
    };
    let sym = |l: &str, v: &Val| match v {
        Val::Sym(s) => Ok(s.name.clone()),
        _ => Err(format!("`{l}:`: a `.name` is expected")),
    };
    let flag = |l: &str, v: &Val| v.as_bool().ok_or_else(|| format!("`{l}:`: `true` or `false`"));
    let (mut x, mut y) = (None, None);
    for (label, v) in args {
        let Some(l) = label.as_deref() else {
            return Err("each setting has a name (`title: \"…\"`)".into());
        };
        match l {
            "title" => match v {
                Val::Str(t) => w.title = t.to_string(),
                _ => return Err("`title:`: a text is expected".into()),
            },
            "width" => w.size.width = num(l, v)?,
            "height" => w.size.height = num(l, v)?,
            "minWidth" => w.min_size.width = num(l, v)?,
            "minHeight" => w.min_size.height = num(l, v)?,
            "resizable" => w.resizable = flag(l, v)?,
            "x" => x = Some(num(l, v)?),
            "y" => y = Some(num(l, v)?),
            "activates" => w.activates = flag(l, v)?,
            "inTaskSwitcher" => w.in_task_switcher = flag(l, v)?,
            "visible" => w.visible = flag(l, v)?,
            "captureBehind" => w.capture_behind = flag(l, v)?,
            "restoresFrame" => w.restores_frame = Some(flag(l, v)?),
            "level" => {
                w.level = match sym(l, v)?.as_str() {
                    "desktop" => WindowLevel::Desktop,
                    "normal" => WindowLevel::Normal,
                    "floating" => WindowLevel::Floating,
                    n => {
                        return Err(format!(
                            "unknown `level: .{n}` (`.desktop`, `.normal`, `.floating`)"
                        ));
                    }
                }
            }
            "chrome" => {
                w.chrome = match sym(l, v)?.as_str() {
                    "system" => PreviewChrome::System,
                    "hidden" => PreviewChrome::Hidden,
                    "custom" => PreviewChrome::Custom,
                    "transparent" => PreviewChrome::Transparent,
                    n => {
                        return Err(format!(
                            "unknown `chrome: .{n}` (`.system`, `.hidden`, `.custom`, `.transparent`)"
                        ));
                    }
                }
            }
            "backdrop" => {
                w.backdrop = match sym(l, v)?.as_str() {
                    "none" => PreviewBackdrop::None,
                    "mica" => PreviewBackdrop::Mica,
                    "micaAlt" => PreviewBackdrop::MicaAlt,
                    "acrylic" => PreviewBackdrop::Acrylic,
                    n => {
                        return Err(format!(
                            "unknown `backdrop: .{n}` (`.none`, `.mica`, `.micaAlt`, `.acrylic`)"
                        ));
                    }
                }
            }
            _ => {
                return Err(format!(
                    "unknown setting `{l}:` (`title`, `width`, `height`, `minWidth`, `minHeight`, `resizable`, `chrome`, `backdrop`, `x`, `y`, `level`, `activates`, `inTaskSwitcher`, `visible`, `captureBehind`, `restoresFrame`)"
                ));
            }
        }
    }
    w.position = match (x, y) {
        (None, None) => None,
        (Some(x), Some(y)) => Some(Point::new(x, y)),
        _ => return Err("`x:` and `y:` go together".into()),
    };
    Ok(w)
}

/// A size given as `[largeur, hauteur]` or `{ width, height }`.
pub(crate) fn size_val(v: &Val) -> Option<Size> {
    let n = |v: Option<Val>| v.and_then(|v| v.as_f64()).map(|n| n as f32);
    match v {
        Val::Array(a) if a.len() == 2 => Some(Size::new(n(a.first().cloned())?, n(a.get(1).cloned())?)),
        Val::Record(_) => Some(Size::new(n(v.get("width"))?, n(v.get("height"))?)),
        _ => None,
    }
}
