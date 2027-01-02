//! Host mode: Veka inside the window of another program.
//!
//! The host keeps its window, its loop and its GPU. On each frame it gives Veka the size, the events
//! and the time; Veka says what it took (so the host does not also act on it) and draws.
//!
//! ```no_run
//! use veka_app::host::{Host, Taken};
//! use veka_ui::prelude::*;
//! use veka_ui::{InputEvent, Point, Size};
//!
//! let mut host = Host::headless(Text("Hello")).unwrap();
//! host.resize(Size::new(800.0, 600.0), 2.0);
//! let taken = host.event(InputEvent::PointerMoved { position: Point::new(10.0, 10.0) });
//! if !taken.pointer() {
//!     // the host's own scene gets the mouse
//! }
//! if let Some(frame) = host.render_rgba(0.016) {
//!     // frame.pixels: RGBA, frame.width × frame.height
//!     let _ = frame;
//! }
//! ```
//!
//! Everything runs on one thread, the host's interface thread. Dropping the [`Host`] is synchronous:
//! afterwards no callback runs and the GPU resources of the host are released, so a new one can be
//! created at once (hot reload).

use veka_foundation::{Cursor, Instant, Key, Modifiers, Point, Rect};
use veka_render::FrameInfo;
#[cfg(all(not(target_vendor = "apple"), not(target_arch = "wasm32")))]
pub use veka_render_wgpu::VulkanDevice;
pub use veka_render_wgpu::{Gpu, HostFormat, HostTextureUse};
use veka_render_wgpu::{OffscreenRenderer, Painter};
use veka_ui::ImageData;
use veka_ui::views::FloatingWindow;
use veka_ui::{InputEvent, Size, Surface, View};
/// A texture of the GPU (`wgpu::Texture`).
pub use wgpu::Texture;

use crate::AppError;

/// What Veka took of an event, or wants right now: a set of three flags.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Taken(u32);

impl Taken {
    pub const NONE: Taken = Taken(0);
    /// The pointer: it fell on a Veka view that reacts, or a drag started in Veka goes on.
    pub const POINTER: Taken = Taken(1);
    /// The keyboard: a Veka view has the focus, or a Veka shortcut matches.
    pub const KEYBOARD: Taken = Taken(2);
    /// Text: a Veka text field has the focus.
    pub const TEXT: Taken = Taken(4);

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn from_bits(bits: u32) -> Taken {
        Taken(bits & 7)
    }

    pub const fn pointer(self) -> bool {
        self.0 & 1 != 0
    }

    pub const fn keyboard(self) -> bool {
        self.0 & 2 != 0
    }

    pub const fn text(self) -> bool {
        self.0 & 4 != 0
    }

    pub const fn any(self) -> bool {
        self.0 != 0
    }
}

impl std::ops::BitOr for Taken {
    type Output = Taken;
    fn bitor(self, rhs: Taken) -> Taken {
        Taken(self.0 | rhs.0)
    }
}

impl std::ops::BitOrAssign for Taken {
    fn bitor_assign(&mut self, rhs: Taken) {
        self.0 |= rhs.0;
    }
}

/// A picture drawn by [`Host::render_rgba`].
#[derive(Clone, Debug)]
pub struct HostFrame {
    /// RGBA, 8 bits, sRGB, rows from the top, `width * height * 4` bytes.
    pub pixels: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// Who owns a drag: it goes on to the same owner until the button is released.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Owner {
    Veka,
    Host,
}

/// Veka without a window: a [`Surface`] and a renderer, driven by the host.
pub struct Host {
    surface: Surface,
    gpu: Gpu,
    /// The pixel fallback, made on first use.
    renderer: Option<OffscreenRenderer>,
    /// One painter per target format the host drew into.
    painters: Vec<(wgpu::TextureFormat, Painter)>,
    /// The host's textures shown by `Image`s, by the id of their `ImageData`.
    textures: Vec<(u64, wgpu::TextureView)>,
    /// The last list drawn, drawn again over a target the host repainted.
    list: Option<veka_ui::DrawList>,
    size: Size,
    scale: f32,
    pointer: Option<Point>,
    buttons_down: u8,
    drag: Option<Owner>,
    /// The keys whose press Veka took: their release is Veka's too.
    taken_keys: Vec<Key>,
    drawn_once: bool,
    /// The floating windows the views declared (`floating_window`), opened by the host.
    windows: Vec<HostWindow>,
    /// What the host must do with its windows ([`Host::take_window_changes`]).
    changes: Vec<WindowChange>,
    /// Screen readers in the host's window, and where Veka's area is in it (points).
    #[cfg(any(windows, target_os = "macos"))]
    access: Option<(NativeAccess, Point)>,
}

/// The tree of `surface` for screen readers, its root placed at `origin` (points) in the host's window.
fn tree_at(surface: &Surface, scale: f32, origin: Point) -> veka_ui::access::accesskit::TreeUpdate {
    let mut update = surface.accessibility_update();
    if origin != Point::ZERO
        && let Some(root) = update.tree.as_ref().map(|t| t.root)
        && let Some((_, node)) = update.nodes.iter_mut().find(|(id, _)| *id == root)
    {
        use veka_ui::access::accesskit::{Affine, Vec2};
        node.set_transform(
            Affine::scale(scale as f64) * Affine::translate(Vec2::new(origin.x as f64, origin.y as f64)),
        );
    }
    update
}

#[cfg(target_os = "macos")]
use veka_platform_macos::NativeAccess;
#[cfg(windows)]
use veka_platform_windows::NativeAccess;

/// A floating window of the host: what a view declared, and the surface that shows its content.
struct HostWindow {
    decl: FloatingWindow,
    surface: Surface,
    scale: f32,
    /// The frame the host knows (given in `Open` or `Move`, or reported by `window_moved`).
    frame: Rect,
    list: Option<veka_ui::DrawList>,
    drawn_once: bool,
}

/// What the host does with its windows, in order ([`Host::take_window_changes`]).
#[derive(Clone, Debug, PartialEq)]
pub enum WindowChange {
    /// Open a window `id` at `frame` (points, from the top left corner of the host's Veka area), with
    /// `title`, then draw it with [`Host::window_render`] or [`Host::window_render_rgba`] and give it its
    /// events with [`Host::window_event`].
    Open { id: String, frame: Rect, title: String },
    /// The views moved or resized it.
    Move { id: String, frame: Rect },
    /// Its title changed.
    Title { id: String, title: String },
    /// Close it: the view that declared it is gone.
    Close { id: String },
}

impl std::fmt::Debug for Host {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Host")
            .field("size", &self.size)
            .field("scale", &self.scale)
            .finish()
    }
}

impl Host {
    /// A host that draws with `gpu` into pixels ([`render_rgba`](Self::render_rgba)).
    ///
    /// The window background is transparent: the picture has alpha 0 where nothing is drawn, so the
    /// host can put it over its own scene. [`set_opaque_background`](Self::set_opaque_background)
    /// gives the theme's background back.
    pub fn new(gpu: Gpu, root: impl View) -> Host {
        // Ctrl+C / Ctrl+V in a Veka field use the system clipboard here too, not an internal one.
        #[cfg(any(windows, target_os = "macos"))]
        veka_ui::set_clipboard(std::rc::Rc::new(crate::SystemClipboard));
        // A host that opens links itself plugs in its own function after this (`veka_set_open_url`).
        crate::install_open_url();
        let mut surface = Surface::new(root);
        let mut env = surface.environment().clone();
        env.background = veka_ui::Color::Clear.into();
        surface.set_environment(env);
        Host {
            surface,
            gpu,
            renderer: None,
            painters: Vec::new(),
            textures: Vec::new(),
            list: None,
            size: Size::ZERO,
            scale: 1.0,
            pointer: None,
            buttons_down: 0,
            drag: None,
            taken_keys: Vec::new(),
            drawn_once: false,
            windows: Vec::new(),
            changes: Vec::new(),
            #[cfg(any(windows, target_os = "macos"))]
            access: None,
        }
    }

    /// Plugs screen readers (Narrator, VoiceOver) into the host's window: its `HWND` on Windows (the host
    /// then forwards `WM_GETOBJECT` to [`Host::handle_wm_getobject`]), its `NSView` on macOS. `origin`:
    /// where Veka's area is in that window, in points. Does nothing on other systems.
    ///
    /// # Safety
    ///
    /// `native` is a valid window (or view), alive as long as this host.
    pub unsafe fn set_native_window(&mut self, native: *mut std::ffi::c_void, origin: Point) {
        #[cfg(windows)]
        {
            self.access = Some((NativeAccess::new(native as isize, true), origin));
        }
        #[cfg(target_os = "macos")]
        {
            // SAFETY: contract of the function.
            self.access = Some((unsafe { NativeAccess::new(native) }, origin));
        }
        #[cfg(not(any(windows, target_os = "macos")))]
        let _ = (native, origin);
    }

    /// Answers `WM_GETOBJECT` of the host's window (Windows): `Some(result)` to return from its window
    /// procedure, `None` to give the message to `DefWindowProc`.
    pub fn handle_wm_getobject(&mut self, wparam: usize, lparam: isize) -> Option<isize> {
        #[cfg(windows)]
        {
            self.access.as_mut()?.0.handle_wm_getobject(wparam, lparam)
        }
        #[cfg(not(windows))]
        {
            let _ = (wparam, lparam);
            None
        }
    }

    /// The tree of Veka's area for screen readers, for hosts that add it to their own (its root is placed
    /// at the origin given to [`Host::set_native_window`]).
    pub fn accessibility_tree(&self) -> veka_ui::access::accesskit::TreeUpdate {
        #[cfg(any(windows, target_os = "macos"))]
        let origin = self.access.as_ref().map_or(Point::ZERO, |a| a.1);
        #[cfg(not(any(windows, target_os = "macos")))]
        let origin = Point::ZERO;
        tree_at(&self.surface, self.scale, origin)
    }

    /// Does what screen readers asked, and gives them the tree if they listen.
    fn sync_access(&mut self) {
        #[cfg(any(windows, target_os = "macos"))]
        {
            let Some((access, _)) = self.access.as_ref() else {
                return;
            };
            for r in access.take_requests() {
                self.surface.perform_accessibility_action(r);
            }
            let (surface, scale) = (&self.surface, self.scale);
            if let Some((access, origin)) = self.access.as_mut() {
                let origin = *origin;
                access.update(&mut || tree_at(surface, scale, origin));
            }
        }
    }

    /// Paints the theme's window background (`true`) or leaves it transparent (`false`, the default).
    pub fn set_opaque_background(&mut self, opaque: bool) {
        let mut env = self.surface.environment().clone();
        env.background = if opaque {
            veka_ui::Token::Background.into()
        } else {
            veka_ui::Color::Clear.into()
        };
        self.surface.set_environment(env);
    }

    /// A host with its own GPU (the default one of the system, a software one if there is none).
    pub fn headless(root: impl View) -> Result<Host, AppError> {
        let gpu = Gpu::headless().map_err(AppError::Render)?;
        Ok(Host::new(gpu, root))
    }

    /// The Veka surface (for what the host needs beyond this API: the environment, the clipboard…).
    pub fn surface(&mut self) -> &mut Surface {
        &mut self.surface
    }

    /// The size in points and the display scale (2.0 on a Retina screen, 1.5 at 150 %…).
    pub fn resize(&mut self, size: Size, scale: f32) {
        self.size = size;
        self.scale = scale;
        self.surface.resize(size, scale);
    }

    /// The size of the picture in pixels.
    pub fn pixel_size(&self) -> (u32, u32) {
        (
            (self.size.width * self.scale).round().max(1.0) as u32,
            (self.size.height * self.scale).round().max(1.0) as u32,
        )
    }

    /// Gives Veka an event of the host. Returns what Veka took: do not act on it yourself.
    pub fn event(&mut self, event: InputEvent) -> Taken {
        self.sync_access();
        match event {
            InputEvent::PointerMoved { position } => {
                self.pointer = Some(position);
                match self.drag {
                    Some(Owner::Host) => Taken::NONE,
                    Some(Owner::Veka) => {
                        self.surface.handle(event);
                        Taken::POINTER
                    }
                    None => {
                        let taken = self.surface.pointer_taken_shown(position);
                        self.surface.handle(event);
                        if taken { Taken::POINTER } else { Taken::NONE }
                    }
                }
            }
            InputEvent::PointerDown { position, .. } => {
                self.pointer = Some(position);
                let veka = self.drag == Some(Owner::Veka)
                    || (self.drag.is_none() && self.surface.pointer_taken(position));
                if self.drag.is_none() {
                    self.drag = Some(if veka { Owner::Veka } else { Owner::Host });
                }
                self.buttons_down = self.buttons_down.saturating_add(1);
                // A click in the void still goes to Veka: it removes the focus of a text field.
                if veka || self.drag != Some(Owner::Host) || self.buttons_down == 1 {
                    self.surface.handle(event);
                }
                if veka { Taken::POINTER } else { Taken::NONE }
            }
            InputEvent::PointerUp { position, .. } => {
                self.pointer = Some(position);
                let owner = self.drag;
                self.buttons_down = self.buttons_down.saturating_sub(1);
                if self.buttons_down == 0 {
                    self.drag = None;
                }
                match owner {
                    Some(Owner::Host) => Taken::NONE,
                    Some(Owner::Veka) => {
                        self.surface.handle(event);
                        Taken::POINTER
                    }
                    None => {
                        // A release without a press seen: Veka's only if it is over Veka.
                        let taken = self.surface.pointer_taken(position);
                        self.surface.handle(event);
                        if taken { Taken::POINTER } else { Taken::NONE }
                    }
                }
            }
            InputEvent::PointerLeft => {
                self.pointer = None;
                if self.drag != Some(Owner::Host) {
                    self.surface.handle(event);
                }
                Taken::NONE
            }
            InputEvent::Scroll { position, .. }
            | InputEvent::Magnify { position, .. }
            | InputEvent::Rotate { position, .. } => {
                if self.drag == Some(Owner::Host) || !self.surface.pointer_taken(position) {
                    return Taken::NONE;
                }
                self.surface.handle(event);
                Taken::POINTER
            }
            InputEvent::Modifiers(_) => {
                self.surface.handle(event);
                Taken::NONE
            }
            InputEvent::Key {
                key,
                modifiers,
                pressed,
                ..
            } => {
                if pressed {
                    let taken =
                        self.surface.wants_keyboard() || self.surface.shortcut_matches(key, modifiers);
                    if taken {
                        if !self.taken_keys.contains(&key) {
                            self.taken_keys.push(key);
                        }
                        self.surface.handle(event);
                        Taken::KEYBOARD
                    } else {
                        self.surface.handle(InputEvent::Modifiers(modifiers));
                        Taken::NONE
                    }
                } else if let Some(i) = self.taken_keys.iter().position(|k| *k == key) {
                    self.taken_keys.swap_remove(i);
                    self.surface.handle(event);
                    Taken::KEYBOARD
                } else {
                    self.surface.handle(InputEvent::Modifiers(modifiers));
                    Taken::NONE
                }
            }
            InputEvent::Char(_) => {
                if self.surface.wants_text() {
                    self.surface.handle(event);
                    Taken::TEXT
                } else {
                    Taken::NONE
                }
            }
        }
    }

    /// Names the window of this view for `SceneStorage`: views with the same id find the same values.
    pub fn set_scene_id(&mut self, id: &str) {
        self.surface.set_scene_id(id);
    }

    /// The language of the system (`"fr-FR"`): texts are translated and formatted for it.
    pub fn set_locale(&mut self, identifier: &str) {
        self.surface.set_locale(veka_ui::Locale::new(identifier));
    }

    /// The host window gained or lost the focus. On loss, a drag stops and the pointer leaves.
    pub fn set_window_focus(&mut self, focused: bool) {
        #[cfg(any(windows, target_os = "macos"))]
        if let Some((access, _)) = self.access.as_mut() {
            access.set_focused(focused);
        }
        if !focused {
            self.drag = None;
            self.buttons_down = 0;
            self.taken_keys.clear();
            self.pointer = None;
            self.surface.handle(InputEvent::PointerLeft);
            self.surface.handle(InputEvent::Modifiers(Modifiers::NONE));
        }
    }

    /// What Veka wants now, like ImGui's `WantCaptureMouse`, `WantCaptureKeyboard` and `WantTextInput`.
    /// For hosts that decide before they dispatch.
    pub fn wants(&mut self) -> Taken {
        let mut t = Taken::NONE;
        let pointer = self.pointer;
        if self.drag == Some(Owner::Veka)
            || pointer.is_some_and(|p| self.drag.is_none() && self.surface.pointer_taken(p))
        {
            t |= Taken::POINTER;
        }
        if self.surface.wants_keyboard() {
            t |= Taken::KEYBOARD;
        }
        if self.surface.wants_text() {
            t |= Taken::TEXT;
        }
        t
    }

    /// The window commands the views asked for since the last call (the buttons of `WindowControls` or
    /// `TitleBar`), for the host to run on its own window: minimize, maximize, close…
    pub fn take_window_actions(&mut self) -> Vec<veka_foundation::WindowAction> {
        self.surface.take_window_actions()
    }

    /// Tells the views whether the host's window is maximized (the icon and label of the zoom button).
    pub fn set_window_maximized(&mut self, maximized: bool) {
        let info = self.surface.window_info();
        if info.maximized != maximized {
            self.surface
                .set_window_info(veka_foundation::WindowInfo { maximized, ..info });
        }
    }

    /// What the window region at `p` is for (the last region drawn over `p`): `Drag` moves the window and
    /// a double click there maximizes it, `Control` is a window button, `Client` a view that keeps the
    /// pointer. `None`: no region there.
    pub fn region_at(&self, p: Point) -> Option<veka_foundation::RegionKind> {
        self.surface
            .regions()
            .iter()
            .rev()
            .find(|r| r.rect.contains(p))
            .map(|r| r.kind)
    }

    /// The cursor the views under the pointer ask for (apply it when [`wants`](Self::wants) has the pointer).
    pub fn cursor(&self) -> Cursor {
        self.surface.cursor()
    }

    /// `true` if something changed or animates. At rest it is `false`: Veka does no work.
    pub fn needs_frame(&self) -> bool {
        // What other threads gave to this one.
        veka_ui::run_main_thread();
        #[cfg(any(windows, target_os = "macos"))]
        if self.access.as_ref().is_some_and(|a| a.0.wants_tree()) {
            return true;
        }
        !self.drawn_once || self.surface.needs_frame()
    }

    /// Advances the animations to `now` (the host's time, in seconds) and draws if needed. `None` when
    /// nothing changed since the last picture.
    pub fn render_rgba(&mut self, now: f64) -> Option<HostFrame> {
        let gpu = self.gpu.clone();
        gpu.opengl_scope(|| self.render_rgba_now(now))
    }

    fn render_rgba_now(&mut self, now: f64) -> Option<HostFrame> {
        if !self.needs_frame() {
            return None;
        }
        let list = self
            .surface
            .frame_at(Instant::from_nanos((now.max(0.0) * 1.0e9) as u64))
            .clone();
        self.sync_windows();
        let (width, height) = self.pixel_size();
        let renderer = self.renderer.get_or_insert_with(|| {
            let mut r = OffscreenRenderer::new(self.gpu.clone());
            for (id, view) in &self.textures {
                r.set_texture(*id, view);
            }
            r
        });
        let pixels = renderer.render_rgba(
            &list,
            FrameInfo {
                width,
                height,
                scale: self.scale,
            },
        );
        self.drawn_once = true;
        self.sync_access();
        Some(HostFrame {
            pixels,
            width,
            height,
        })
    }

    /// The GPU Veka draws with.
    pub fn gpu(&self) -> &Gpu {
        &self.gpu
    }

    /// Advances the animations to `now` (seconds, the host's time) and draws into `target`, a texture of
    /// this GPU ([`Gpu::texture_from_vulkan`]…, or one made with `gpu().device`) that can be rendered to.
    ///
    /// With `keep`, Veka draws over what `target` holds (the interface over the game): it then draws on
    /// every call, since the host repaints the target each frame, but only lays the views out again when
    /// something changed. Without `keep`, the target is cleared first and nothing is drawn at rest: the
    /// return value says whether Veka drew.
    pub fn render(&mut self, now: f64, target: &wgpu::Texture, keep: bool) -> bool {
        let gpu = self.gpu.clone();
        gpu.opengl_scope(|| self.render_now(now, target, keep))
    }

    fn render_now(&mut self, now: f64, target: &wgpu::Texture, keep: bool) -> bool {
        let changed = self.needs_frame();
        if !changed && !keep {
            return false;
        }
        if changed || self.list.is_none() {
            let list = self
                .surface
                .frame_at(Instant::from_nanos((now.max(0.0) * 1.0e9) as u64))
                .clone();
            self.list = Some(list);
            self.sync_windows();
        }
        let format = target.format();
        let i = match self.painters.iter().position(|(f, _)| *f == format) {
            Some(i) => i,
            None => {
                let mut p = Painter::new(&self.gpu.device, format);
                for (id, view) in &self.textures {
                    p.set_texture(&self.gpu.device, *id, view);
                }
                self.painters.push((format, p));
                self.painters.len() - 1
            }
        };
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        self.painters[i].1.draw_onto(
            &self.gpu.device,
            &self.gpu.queue,
            self.list.as_ref().expect("a list"),
            FrameInfo {
                width: target.width(),
                height: target.height(),
                scale: self.scale,
            },
            &view,
            keep,
        );
        // D3D12: Veka has its own device next to the host's (see `Gpu::from_d3d12`); its work is done
        // before the host uses the shared texture again.
        if self.gpu.adapter.get_info().backend == wgpu::Backend::Dx12 {
            let _ = self.gpu.device.poll(wgpu::PollType::wait_indefinitely());
        }
        self.drawn_once = true;
        self.sync_access();
        true
    }

    /// A texture of the host (of this GPU, made with `TEXTURE_BINDING`) to show with `Image(…)`. The
    /// returned image draws this texture, without copy, as long as it is not removed.
    pub fn add_texture(&mut self, texture: &wgpu::Texture) -> ImageData {
        let gpu = self.gpu.clone();
        gpu.opengl_scope(|| self.add_texture_now(texture))
    }

    fn add_texture_now(&mut self, texture: &wgpu::Texture) -> ImageData {
        let image = ImageData::external(texture.width(), texture.height());
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        for (_, p) in &mut self.painters {
            p.set_texture(&self.gpu.device, image.id, &view);
        }
        if let Some(r) = &mut self.renderer {
            r.set_texture(image.id, &view);
        }
        self.textures.push((image.id, view));
        image
    }

    /// The host changed data its view reads outside any `State` (a texture made after the view): the
    /// view is built again.
    pub fn refresh(&mut self) {
        self.surface.refresh();
    }

    /// The host changed what the texture holds (a game viewport, each frame): Veka draws again.
    pub fn texture_changed(&mut self) {
        self.surface.invalidate();
    }

    /// Forgets a texture of the host; the `Image`s that show it draw nothing.
    pub fn remove_texture(&mut self, image: &ImageData) {
        let gpu = self.gpu.clone();
        gpu.opengl_scope(|| self.remove_texture_now(image))
    }

    fn remove_texture_now(&mut self, image: &ImageData) {
        self.textures.retain(|(id, _)| *id != image.id);
        for (_, p) in &mut self.painters {
            p.remove_texture(image.id);
        }
        if let Some(r) = &mut self.renderer {
            r.remove_texture(image.id);
        }
    }

    // --- Floating windows ---------------------------------------------------------------------------

    /// Compares the floating windows the views declare with those the host has: new ones are opened,
    /// gone ones closed, moved ones moved, and the content of each follows its declaration.
    fn sync_windows(&mut self) {
        let declared = self.surface.floating_windows();
        let mut i = 0;
        while i < self.windows.len() {
            if declared.iter().any(|d| d.id == self.windows[i].decl.id) {
                i += 1;
            } else {
                let w = self.windows.remove(i);
                self.changes.push(WindowChange::Close {
                    id: w.decl.id.to_string(),
                });
            }
        }
        for d in declared {
            match self.windows.iter_mut().find(|w| w.decl.id == d.id) {
                Some(w) => {
                    if w.decl.generation != d.generation {
                        w.surface.set_root(d.content.clone());
                    }
                    if d.frame != w.frame {
                        w.frame = d.frame;
                        w.surface.resize(d.frame.size, w.scale);
                        self.changes.push(WindowChange::Move {
                            id: d.id.to_string(),
                            frame: d.frame,
                        });
                    }
                    if d.title != w.decl.title {
                        self.changes.push(WindowChange::Title {
                            id: d.id.to_string(),
                            title: d.title.to_string(),
                        });
                    }
                    w.decl = d;
                }
                None => {
                    let mut surface = Surface::new(d.content.clone());
                    surface.resize(d.frame.size, self.scale);
                    self.changes.push(WindowChange::Open {
                        id: d.id.to_string(),
                        frame: d.frame,
                        title: d.title.to_string(),
                    });
                    self.windows.push(HostWindow {
                        frame: d.frame,
                        decl: d,
                        surface,
                        scale: self.scale,
                        list: None,
                        drawn_once: false,
                    });
                }
            }
        }
    }

    /// What the host must do with its floating windows since the last call: open, move, retitle or close
    /// them. Changes come after the main picture is drawn ([`render`](Self::render),
    /// [`render_rgba`](Self::render_rgba)).
    pub fn take_window_changes(&mut self) -> Vec<WindowChange> {
        std::mem::take(&mut self.changes)
    }

    /// The ids of the floating windows open now.
    pub fn window_ids(&self) -> Vec<String> {
        self.windows.iter().map(|w| w.decl.id.to_string()).collect()
    }

    fn window(&mut self, id: &str) -> Option<&mut HostWindow> {
        self.windows.iter_mut().find(|w| &*w.decl.id == id)
    }

    /// The size of the window `id` in points and its display scale (its frame gives the size at first).
    pub fn window_resize(&mut self, id: &str, size: Size, scale: f32) {
        if let Some(w) = self.window(id) {
            w.scale = scale;
            w.surface.resize(size, scale);
        }
    }

    /// The person moved or resized the window `id` (its new frame, as in [`WindowChange::Open`]): the
    /// view that declared it is told (`on_move`), and its size follows.
    pub fn window_moved(&mut self, id: &str, frame: Rect) {
        let Some(w) = self.window(id) else {
            return;
        };
        w.frame = frame;
        let scale = w.scale;
        w.surface.resize(frame.size, scale);
        if let Some(f) = w.decl.on_move.clone() {
            f(frame);
        }
    }

    /// The person asked to close the window `id` (its close button): the view that declared it decides
    /// (`on_close`). The window closes when the view no longer declares it ([`WindowChange::Close`]).
    pub fn window_close(&mut self, id: &str) {
        if let Some(a) = self.window(id).and_then(|w| w.decl.on_close.clone()) {
            a.call();
        }
    }

    /// Gives Veka an event of the window `id` (positions in points of that window). The window is all
    /// Veka's: everything is taken except a key nobody wants.
    pub fn window_event(&mut self, id: &str, event: InputEvent) -> Taken {
        let Some(w) = self.window(id) else {
            return Taken::NONE;
        };
        let taken = match event {
            InputEvent::Key { key, modifiers, .. } => {
                if w.surface.wants_keyboard() || w.surface.shortcut_matches(key, modifiers) {
                    Taken::KEYBOARD
                } else {
                    Taken::NONE
                }
            }
            InputEvent::Char(_) => {
                if w.surface.wants_text() {
                    Taken::TEXT
                } else {
                    Taken::NONE
                }
            }
            InputEvent::Modifiers(_) | InputEvent::PointerLeft => Taken::NONE,
            _ => Taken::POINTER,
        };
        w.surface.handle(event);
        taken
    }

    /// The cursor the views of the window `id` ask for.
    pub fn window_cursor(&self, id: &str) -> Cursor {
        self.windows
            .iter()
            .find(|w| &*w.decl.id == id)
            .map_or(Cursor::Arrow, |w| w.surface.cursor())
    }

    /// The size of the picture of the window `id` in pixels.
    pub fn window_pixel_size(&self, id: &str) -> Option<(u32, u32)> {
        self.windows.iter().find(|w| &*w.decl.id == id).map(|w| {
            let size = w.surface.size();
            (
                (size.width * w.scale).round().max(1.0) as u32,
                (size.height * w.scale).round().max(1.0) as u32,
            )
        })
    }

    /// `true` if the window `id` must be drawn again.
    pub fn window_needs_frame(&self, id: &str) -> bool {
        self.windows
            .iter()
            .find(|w| &*w.decl.id == id)
            .is_some_and(|w| !w.drawn_once || w.surface.needs_frame())
    }

    /// Like [`render_rgba`](Self::render_rgba), for the window `id`.
    pub fn window_render_rgba(&mut self, id: &str, now: f64) -> Option<HostFrame> {
        let gpu = self.gpu.clone();
        gpu.opengl_scope(|| {
            if !self.window_needs_frame(id) {
                return None;
            }
            let (width, height) = self.window_pixel_size(id)?;
            let w = self.windows.iter_mut().find(|w| &*w.decl.id == id)?;
            let list = w
                .surface
                .frame_at(Instant::from_nanos((now.max(0.0) * 1.0e9) as u64))
                .clone();
            let scale = w.scale;
            w.drawn_once = true;
            let renderer = self.renderer.get_or_insert_with(|| {
                let mut r = OffscreenRenderer::new(self.gpu.clone());
                for (tid, view) in &self.textures {
                    r.set_texture(*tid, view);
                }
                r
            });
            let pixels = renderer.render_rgba(&list, FrameInfo { width, height, scale });
            Some(HostFrame {
                pixels,
                width,
                height,
            })
        })
    }

    /// Like [`render`](Self::render), for the window `id` (its own texture of the host).
    pub fn window_render(&mut self, id: &str, now: f64, target: &wgpu::Texture, keep: bool) -> bool {
        let gpu = self.gpu.clone();
        gpu.opengl_scope(|| {
            let changed = self.window_needs_frame(id);
            let Some(w) = self.windows.iter_mut().find(|w| &*w.decl.id == id) else {
                return false;
            };
            if !changed && !keep {
                return false;
            }
            if changed || w.list.is_none() {
                let list = w
                    .surface
                    .frame_at(Instant::from_nanos((now.max(0.0) * 1.0e9) as u64))
                    .clone();
                w.list = Some(list);
            }
            w.drawn_once = true;
            let list = w.list.clone().expect("a list");
            let scale = w.scale;
            let format = target.format();
            let i = match self.painters.iter().position(|(f, _)| *f == format) {
                Some(i) => i,
                None => {
                    let mut p = Painter::new(&self.gpu.device, format);
                    for (tid, view) in &self.textures {
                        p.set_texture(&self.gpu.device, *tid, view);
                    }
                    self.painters.push((format, p));
                    self.painters.len() - 1
                }
            };
            let view = target.create_view(&wgpu::TextureViewDescriptor::default());
            self.painters[i].1.draw_onto(
                &self.gpu.device,
                &self.gpu.queue,
                &list,
                FrameInfo {
                    width: target.width(),
                    height: target.height(),
                    scale,
                },
                &view,
                keep,
            );
            if self.gpu.adapter.get_info().backend == wgpu::Backend::Dx12 {
                let _ = self.gpu.device.poll(wgpu::PollType::wait_indefinitely());
            }
            true
        })
    }

    /// The surface of the window `id` (tests, and what the host needs beyond this API).
    pub fn window_surface(&mut self, id: &str) -> Option<&mut Surface> {
        self.window(id).map(|w| &mut w.surface)
    }
}
