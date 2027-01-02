//! `WebView`, a web page in the interface, and `WebBrowser`, the same page with an address bar.
//!
//! The engine of the system draws the page under the window's own drawing, which leaves it a hole
//! ([`crate::web`]): menus, sheets and anything else over the page stay in front of it.

use std::cell::RefCell;
use std::rc::Rc;

use veka_colora::Token;
use veka_foundation::{Insets, Key, Modifiers, Rect, Size};
use veka_graphics::{BlendMode, DrawCommand, Image, Paint, Shape};

use crate::element::{Element, View, component};
use crate::layout::{Alignment, Axis};
use crate::primitive::{LayoutCx, PaintCx, Primitive, Proposal};
use crate::state::State;
use crate::views::{
    Bind, Button, ButtonStyle, ButtonWith, ContentUnavailableView, Divider, Spacer, SystemImage, Text,
    TextField, Toggle, stack, stack_aligned,
};
use crate::web::{WebExtension, WebPage, WebProfile, has_web_engine, web_address};
use crate::{ContentType, Flex, Font, Verbatim};

/// The size of a page that is offered none.
const IDEAL: Size = Size {
    width: 640.0,
    height: 480.0,
};

const FILL: Flex = Flex {
    min: None,
    ideal: None,
    max: Some(f32::INFINITY),
};

/// Shows `page`, as `WebView(page)` of SwiftUI. It takes the space it is given. A page shows in one view at
/// a time.
#[allow(non_snake_case)]
pub fn WebView(page: &WebPage) -> Element {
    let page = page.clone();
    component(move || {
        let info = page.info();
        if !has_web_engine() {
            return fill(ContentUnavailableView::new(
                word("Web pages do not show here"),
                "globe",
            ));
        }
        if let Some(error) = info.error {
            let again = page.clone();
            return fill(
                ContentUnavailableView::new(word("The page did not open"), "exclamationmark.triangle")
                    .description(word(&error))
                    .actions(vec![Button(word("Try Again"), move || again.reload())]),
            );
        }
        Element::new(
            WebViewPrim {
                page: page.clone(),
                ready: info.is_ready,
                picture: info.picture,
            },
            Vec::new(),
        )
    })
}

/// Erases `rect`: the page under the window shows there.
fn hole(rect: Rect) -> [DrawCommand; 3] {
    [
        DrawCommand::PushGroup {
            blend: BlendMode::DestinationOut,
            opacity: 1.0,
        },
        DrawCommand::FillShape {
            shape: Shape::Rectangle,
            rect,
            paint: Paint::Solid(crate::Color::Black),
        },
        DrawCommand::PopGroup,
    ]
}

/// The holes of the pages in `commands`, each in its clips and its transforms: a hole only erases the layer
/// it is drawn in, and the background of the window is under the layer of its content.
pub(crate) fn holes(commands: &[DrawCommand]) -> Vec<DrawCommand> {
    if !crate::web::uses_web() {
        return Vec::new();
    }
    let (mut open, mut out) = (Vec::new(), Vec::new());
    for (i, c) in commands.iter().enumerate() {
        match c {
            DrawCommand::PushClip { .. } | DrawCommand::PushTransform(_) => open.push(c.clone()),
            DrawCommand::PopClip | DrawCommand::PopTransform => {
                open.pop();
            }
            DrawCommand::FillShape { rect, .. } if i > 0 => {
                let hole = hole(*rect);
                if commands.get(i - 1..i + 2) == Some(&hole[..]) {
                    out.extend(open.iter().cloned());
                    out.extend(hole);
                    out.extend(open.iter().rev().map(|c| match c {
                        DrawCommand::PushClip { .. } => DrawCommand::PopClip,
                        _ => DrawCommand::PopTransform,
                    }));
                }
            }
            _ => {}
        }
    }
    out
}

/// How far past its edge a material bends what is behind it, in points.
const REACH: f32 = 64.0;

/// Whether a material of `commands` bends what is at `rect`.
pub(crate) fn covered(commands: &[DrawCommand], rect: Rect) -> bool {
    let first = commands
        .windows(3)
        .position(|c| matches!(&c[1], DrawCommand::FillShape { rect, .. } if c == hole(*rect)));
    let mut moved = 0;
    commands[first.unwrap_or(commands.len())..].iter().any(|c| {
        match c {
            DrawCommand::PushTransform(_) => moved += 1,
            DrawCommand::PopTransform => moved -= 1,
            // Under a transform, its place is not known here.
            DrawCommand::Backdrop { rect: r, .. } => {
                return moved > 0 || r.inset(Insets::all(-REACH)).intersection(&rect).is_some();
            }
            _ => {}
        }
        false
    })
}

/// One opaque pixel of `color`, kept: what the materials over a page see of it.
pub(crate) fn backing(color: veka_foundation::Color) -> Image {
    thread_local!(static LAST: RefCell<Option<([u8; 4], Image)>> = const { RefCell::new(None) });
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    let pixel = [byte(color.r), byte(color.g), byte(color.b), 255];
    LAST.with_borrow_mut(|last| match last {
        Some((p, image)) if *p == pixel => image.clone(),
        _ => {
            let image = Image::from_rgba(1, 1, pixel.to_vec()).expect("one pixel");
            *last = Some((pixel, image.clone()));
            image
        }
    })
}

/// What the browser says, in the language of the view being evaluated.
fn word(english: &str) -> String {
    crate::localization::translation(&format!("web.{english}")).unwrap_or_else(|| english.to_owned())
}

fn fill(v: ContentUnavailableView) -> Element {
    v.into_element().frame_flex(FILL, FILL)
}

/// A page of `profile` whose address is a state: writing `url` opens it, and it follows the links clicked
/// (`WebView(url: $address)` in `.vk`).
#[allow(non_snake_case)]
pub fn WebViewAt(url: impl Into<Bind<String>>, profile: WebProfile) -> Element {
    bound(url.into(), profile, WebView)
}

/// [`WebBrowser`] on a page whose address is a state, as [`WebViewAt`]. `style` changes its bar (`|b| b`: as
/// it is).
#[allow(non_snake_case)]
pub fn WebBrowserAt(
    url: impl Into<Bind<String>>,
    profile: WebProfile,
    style: impl Fn(WebBrowserView) -> WebBrowserView + 'static,
) -> Element {
    bound(url.into(), profile, move |page| {
        style(WebBrowser(page)).into_element()
    })
}

fn bound(url: Bind<String>, profile: WebProfile, content: impl Fn(&WebPage) -> Element + 'static) -> Element {
    component(move || {
        let page = State::new_with(|| WebPage::with_profile(profile.clone())).get();
        // The last address read from the state, and the last one written to it.
        let read = State::new_with(|| Rc::new(RefCell::new(String::new()))).get();
        let written = State::new_with(|| Rc::new(RefCell::new(String::new()))).get();
        let asked = (url.get)();
        if asked != *read.borrow() {
            read.replace(asked.clone());
            if asked != *written.borrow() {
                page.load(&asked);
            }
        }
        let shown = page.url();
        let (set, page2) = (url.set.clone(), page.clone());
        content(&page).on_change(shown, move || {
            let now = page2.url();
            if now != *written.borrow() {
                written.replace(now.clone());
                set(now);
            }
        })
    })
}

/// The primitive of [`WebView`]: the hole in the window where the page shows.
#[derive(Clone, Debug, PartialEq)]
pub struct WebViewPrim {
    pub page: WebPage,
    /// The engine shows the page: until then, its place is painted.
    pub ready: bool,
    /// What the materials over the page bend: a new one paints the window again.
    pub picture: Option<Image>,
}

impl Primitive for WebViewPrim {
    fn name(&self) -> &'static str {
        "WebView"
    }

    fn size_that_fits(&self, _: &mut LayoutCx<'_>, p: Proposal) -> Size {
        Size::new(p.width.unwrap_or(IDEAL.width), p.height.unwrap_or(IDEAL.height))
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        if !self.ready {
            let color = cx.env().color(&Token::WindowBackground.into());
            cx.list().fill(Shape::Rectangle, rect, color);
            return;
        }
        cx.list().commands.extend(hole(rect));
    }

    fn accessibility(
        &self,
        _: &dyn std::any::Any,
        _: &crate::env::Environment,
    ) -> Option<crate::access::AccessInfo> {
        let mut info = crate::access::AccessInfo::new(accesskit::Role::WebView);
        info.label = Some(self.page.title());
        Some(info)
    }

    // The engine takes the pointer over the page, as a host does over its zones.
    fn passes_pointer_to_host(&self) -> bool {
        true
    }
}

// --- WebBrowser --------------------------------------------------------------------------------------

/// Where the words typed in the address bar are searched.
pub const DEFAULT_SEARCH: &str = "https://duckduckgo.com/?q=%s";

/// A browser being built: `.search_engine(…)`, `.extensions(false)`, then used as a view.
#[derive(Clone)]
pub struct WebBrowserView {
    page: WebPage,
    search: String,
    extensions: bool,
}

/// Shows `page` under a bar: Back, Forward, Reload, the address, and the extensions of its profile.
///
/// ```
/// # use veka_ui::prelude::*;
/// # fn view() -> impl View {
/// let page = State::new_with(|| WebPage::with_url("https://veka.dev")).get();
/// WebBrowser(&page)
/// # }
/// ```
#[allow(non_snake_case)]
pub fn WebBrowser(page: &WebPage) -> WebBrowserView {
    WebBrowserView {
        page: page.clone(),
        search: DEFAULT_SEARCH.to_owned(),
        extensions: true,
    }
}

impl WebBrowserView {
    /// Where the words typed in the address bar are searched: an address with `%s` in place of them.
    pub fn search_engine(mut self, address: impl Into<String>) -> Self {
        self.search = address.into();
        self
    }

    /// Whether the bar has the button of the extensions (it has by default). A private page never has it.
    pub fn extensions(mut self, shown: bool) -> Self {
        self.extensions = shown;
        self
    }
}

impl View for WebBrowserView {
    fn into_element(self) -> Element {
        component(move || {
            stack(
                Axis::Vertical,
                0.0,
                vec![self.bar(), Divider(), WebView(&self.page)],
            )
        })
    }
}

impl WebBrowserView {
    fn bar(&self) -> Element {
        let this = self.clone();
        component(move || {
            let (page, info) = (&this.page, this.page.info());
            let typed = State::new(String::new());
            let editing = State::new(false);
            // Until something is typed, the bar follows the page.
            let text = Bind::new(
                {
                    let url = info.url.clone();
                    move || if editing.get() { typed.get() } else { url.clone() }
                },
                move |t| {
                    typed.set(t);
                    editing.set(true);
                },
            );
            let (go, search, url) = (page.clone(), this.search.clone(), info.url.clone());
            let address = TextField(word("Search or enter an address"), text)
                .on_editing_changed(move |on| {
                    if !on {
                        editing.set(false);
                    }
                })
                .on_submit(move || {
                    let text = if editing.get() { typed.get() } else { url.clone() };
                    go.load(&web_address(&text, &search));
                    editing.set(false);
                })
                .accessibility_label(word("Address"))
                .frame_flex(FILL, Flex::default());

            let (back, forward, again) = (page.clone(), page.clone(), page.clone());
            let loading = info.is_loading;
            let (name, symbol) = if loading {
                ("Stop", "xmark")
            } else {
                ("Reload", "arrow.clockwise")
            };
            let mut items = vec![
                bar_button("Back", "chevron.backward", move || back.go_back())
                    .keyboard_shortcut(Key::ArrowLeft, Modifiers::ALT)
                    .disabled(!info.can_go_back),
                bar_button("Forward", "chevron.forward", move || forward.go_forward())
                    .keyboard_shortcut(Key::ArrowRight, Modifiers::ALT)
                    .disabled(!info.can_go_forward),
                bar_button(
                    name,
                    symbol,
                    move || if loading { again.stop() } else { again.reload() },
                )
                .keyboard_shortcut(Key::Character('r'), Modifiers::COMMAND),
                address,
            ];
            if this.extensions && !page.profile().is_private() {
                items.push(extensions_button(page));
            }
            stack_aligned(Axis::Horizontal, Alignment::Center, 4.0, items).padding_hv(8.0, 6.0)
        })
    }
}

fn bar_button(name: &str, symbol: &str, action: impl FnMut() + 'static) -> Element {
    let name = word(name);
    ButtonWith(SystemImage(symbol), action)
        .button_style(ButtonStyle::Borderless)
        .accessibility_label(name.clone())
        .help(name)
}

/// The button of the extensions of the page's profile, and their list.
fn extensions_button(page: &WebPage) -> Element {
    let page = page.clone();
    component(move || {
        let open = State::new(false);
        bar_button("Extensions", "puzzlepiece", move || open.toggle())
            .popover(open, extensions_list(&page, open))
    })
}

fn extensions_list(page: &WebPage, open: State<bool>) -> Element {
    let page = page.clone();
    component(move || {
        let picking = State::new(false);
        let profile = page.profile().clone();
        let mut rows = vec![Text(word("Extensions")).font(Font::Headline)];
        let extensions = profile.extensions();
        if extensions.is_empty() {
            rows.push(
                Text(word("Add an ad blocker or another browser extension."))
                    .foreground(Token::Foreground.secondary()),
            );
        }
        rows.extend(extensions.iter().map(|e| extension_row(e, &page, open)));
        if let Some(error) = profile.error() {
            rows.push(Text(Verbatim(word(&error))).foreground(Token::Danger));
        }
        let adding = profile.is_installing();
        let add = if adding { "Adding…" } else { "Add Extension…" };
        rows.push(
            Button(word(add), move || picking.set(true))
                .disabled(adding)
                .file_importer(
                    picking,
                    vec![ContentType::new(
                        word("Extension"),
                        &["zip", "crx", "xpi", "json"],
                    )],
                    false,
                    move |paths| {
                        if let Some(path) = paths.ok().and_then(|p| p.into_iter().next()) {
                            profile.add_extension(path);
                        }
                    },
                ),
        );
        stack_aligned(Axis::Vertical, Alignment::Leading, 10.0, rows)
            .frame_width(300.0)
            .padding(16.0)
    })
}

fn extension_row(e: &WebExtension, page: &WebPage, open: State<bool>) -> Element {
    let (profile, id, enabled) = (page.profile().clone(), e.id.clone(), e.enabled);
    let (p, i) = (profile.clone(), id.clone());
    let mut row = vec![
        Toggle(
            e.name.clone(),
            Bind::new(move || enabled, move |on| p.set_extension_enabled(&i, on)),
        ),
        Spacer(),
    ];
    if let Some(url) = e.settings_url.clone().filter(|_| enabled) {
        let page = page.clone();
        row.push(bar_button("Settings", "gearshape", move || {
            page.load(&url);
            open.set(false);
        }));
    }
    row.push(bar_button("Remove", "trash", move || {
        profile.remove_extension(&id)
    }));
    let row = stack_aligned(Axis::Horizontal, Alignment::Center, 4.0, row);
    let row = match &e.error {
        Some(error) => stack_aligned(
            Axis::Vertical,
            Alignment::Leading,
            2.0,
            vec![
                row,
                Text(Verbatim(word(error)))
                    .font(Font::Caption)
                    .foreground(Token::Danger),
            ],
        ),
        None => row,
    };
    row.id(e.id.clone())
}
