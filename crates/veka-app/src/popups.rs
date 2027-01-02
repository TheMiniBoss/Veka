//! The small windows of the menus and popovers that do not fit in theirs ([`Surface::outside`]). They only show and
//! point: the keyboard stays where it was, and what happens in them goes to the surface of the window they belong to.

use veka_platform::{
    Chrome, PlatformContext, PlatformEvent, PlatformWindow, Point, Rect, Screen, WindowDesc, WindowId,
    WindowLevel,
};
use veka_render_wgpu::{FrameInfo, RenderError, SurfaceOptions};

use crate::{Host, gpu_clock, output};

pub(crate) struct Popup {
    parent: WindowId,
    /// [`veka_ui::Outside::id`].
    layer: u64,
    /// In the coordinates of its parent.
    frame: Rect,
    renderer: output::Output,
}

/// Where a menu of `window` can go: what the bars of the system leave free on its screen, in the coordinates of the
/// window.
pub(crate) fn overlay_area(window: &dyn PlatformWindow, screens: &[Screen]) -> Option<Rect> {
    let (at, size) = (window.position()?, window.size());
    let id = window.screen();
    let center = Point::new(at.x + size.width * 0.5, at.y + size.height * 0.5);
    let screen = screens
        .iter()
        .find(|s| Some(&s.id) == id.as_ref())
        .or_else(|| Screen::at(screens, center, None))?;
    let area = if window.info().fullscreen {
        screen.frame
    } else {
        screen.work_area
    };
    Some(Rect::new(
        area.x() - at.x,
        area.y() - at.y,
        area.width(),
        area.height(),
    ))
}

impl Host {
    /// An event of a small window, as its parent's; `None` when nothing is left to do. Any other event, as it is.
    pub(crate) fn popup_event(
        &mut self,
        ctx: &mut dyn PlatformContext,
        mut event: PlatformEvent,
    ) -> Option<PlatformEvent> {
        use PlatformEvent as E;
        // The pointer is already in the other window of the two: this is late.
        match &event {
            E::PointerMoved { window, .. } => self.pointer_in = Some(*window),
            E::PointerLeft { window } => {
                let now = self.pointer_in.take_if(|now| now == window).or(self.pointer_in);
                if now.is_some_and(|now| now != *window && self.family(now) == self.family(*window)) {
                    return None;
                }
            }
            E::PointerButton {
                window,
                pressed: true,
                ..
            } => {
                let family = self.family(*window);
                self.dismiss_popups(ctx, |parent| parent != family);
            }
            E::PressedElsewhere => {
                self.dismiss_popups(ctx, |_| true);
            }
            E::WindowStateChanged { window, info } if !info.active => {
                let window = *window;
                if self.windows.get(&window).is_some_and(|w| w.activates) {
                    self.dismiss_popups(ctx, |parent| parent == window);
                }
            }
            E::WindowMoved { window, .. } if self.popups.values().any(|p| p.parent == *window) => {
                ctx.window(*window).request_redraw();
            }
            _ => {}
        }
        if self.popups.is_empty() {
            return Some(event);
        }
        let to_parent = |host: &Self, window: &mut WindowId, position: Option<&mut Point>| {
            if let Some(p) = host.popups.get(window) {
                *window = p.parent;
                if let Some(at) = position {
                    *at = Point::new(at.x + p.frame.x(), at.y + p.frame.y());
                }
            }
        };
        match &mut event {
            E::PointerMoved { window, position }
            | E::PointerButton { window, position, .. }
            | E::Scroll { window, position, .. }
            | E::Magnify { window, position, .. }
            | E::DragOver { window, position, .. }
            | E::Dropped { window, position, .. } => to_parent(self, window, Some(position)),
            E::PointerLeft { window }
            | E::DragLeft { window }
            | E::DragEnded { window, .. }
            | E::ModifiersChanged { window, .. }
            | E::Key { window, .. }
            | E::Char { window, .. }
            | E::Ime { window, .. } => to_parent(self, window, None),
            E::RedrawRequested { window } if self.popups.contains_key(window) => {
                let window = *window;
                self.draw_popup(ctx, window);
                return None;
            }
            E::WindowResized {
                window,
                width,
                height,
                ..
            } => {
                let p = self.popups.get_mut(window)?;
                let scale = ctx.window(*window).scale();
                p.renderer.resize(FrameInfo {
                    width: *width,
                    height: *height,
                    scale,
                });
                ctx.window(*window).request_redraw();
                return None;
            }
            E::WindowMoved { window, .. }
            | E::ScaleChanged { window, .. }
            | E::WindowStateChanged { window, .. }
            | E::CloseRequested { window }
            | E::AccessibilityAction { window, .. }
                if self.popups.contains_key(window) =>
            {
                return None;
            }
            E::WindowClosed { window } if self.popups.remove(window).is_some() => return None,
            _ => {}
        }
        Some(event)
    }

    /// The window `id`, or the one it is a small window of.
    pub(crate) fn family(&self, id: WindowId) -> WindowId {
        self.popups.get(&id).map_or(id, |p| p.parent)
    }

    /// Opens, moves and closes the small windows of `parent`, which was just drawn.
    pub(crate) fn sync_popups(&mut self, ctx: &mut dyn PlatformContext, parent: WindowId) {
        let Some(w) = self.windows.get(&parent) else {
            return;
        };
        let shown = w.surface.outside();
        let mine = |p: &Popup| p.parent == parent;
        if shown.is_empty() && !self.popups.values().any(mine) {
            return;
        }
        let gone: Vec<WindowId> = self
            .popups
            .iter()
            .filter(|(_, p)| mine(p) && !shown.iter().any(|o| o.id() == p.layer))
            .map(|(&id, _)| id)
            .collect();
        let origin = ctx.window(parent).position().unwrap_or(Point::ZERO);
        let level = match w.level {
            WindowLevel::Floating => WindowLevel::Floating,
            _ => WindowLevel::Normal,
        };
        for o in shown {
            let frame = o.frame();
            let screen = Rect::new(
                origin.x + frame.x(),
                origin.y + frame.y(),
                frame.width(),
                frame.height(),
            );
            let open = self.popups.iter_mut().find(|(_, p)| mine(p) && p.layer == o.id());
            let id = if let Some((&id, p)) = open {
                let at = ctx.window(id).position();
                if p.frame.size != frame.size
                    || at.is_none_or(|at| (at.x - screen.x()).abs() > 0.5 || (at.y - screen.y()).abs() > 0.5)
                {
                    ctx.window(id).set_frame(screen);
                }
                p.frame = frame;
                id
            } else {
                let desc = WindowDesc::new(w.title.clone())
                    .size(frame.size)
                    .position(screen.origin)
                    .chrome(Chrome::transparent())
                    .resizable(false)
                    .owner(parent)
                    .level(level)
                    .activates(false)
                    .in_task_switcher(false);
                let id = match ctx.create_window(desc) {
                    Ok(id) => id,
                    Err(e) => {
                        eprintln!("Veka: the window of a menu did not open: {e}");
                        continue;
                    }
                };
                let window = ctx.window(id);
                let (width, height) = window.pixel_size();
                let info = FrameInfo {
                    width,
                    height,
                    scale: window.scale(),
                };
                // SAFETY: `close_popup` drops the renderer before it closes the window.
                match unsafe { output::Output::open(window, info, SurfaceOptions { transparent: true }) } {
                    Ok(renderer) => {
                        let popup = Popup {
                            parent,
                            layer: o.id(),
                            frame,
                            renderer,
                        };
                        self.popups.insert(id, popup);
                    }
                    Err(e) => {
                        eprintln!("Veka: the window of a menu cannot be drawn: {e}");
                        ctx.close_window(id);
                        continue;
                    }
                }
                id
            };
            ctx.window(id).request_redraw();
        }
        for id in gone {
            self.close_popup(ctx, id);
        }
        ctx.watch_presses(!self.popups.is_empty());
    }

    fn draw_popup(&mut self, ctx: &mut dyn PlatformContext, id: WindowId) {
        let Some(p) = self.popups.get_mut(&id) else { return };
        let surface = self.windows.get(&p.parent).map(|w| &w.surface);
        let layer = surface.and_then(|s| s.outside().iter().find(|o| o.id() == p.layer));
        let Some(layer) = layer else { return };
        let list = layer.draw_list();
        ctx.window(id).set_hit_area(Some(&list.painted_bounds(16)));
        p.renderer.set_time(gpu_clock());
        match p.renderer.render(list) {
            Ok(()) if !p.renderer.wants_frame() => {}
            Ok(()) | Err(RenderError::Lost) => ctx.window(id).request_redraw(),
            Err(e) => eprintln!("Veka: the window of a menu cannot be drawn: {e}"),
        }
    }

    fn close_popup(&mut self, ctx: &mut dyn PlatformContext, id: WindowId) {
        // Its renderer first.
        if self.popups.remove(&id).is_some() {
            ctx.close_window(id);
        }
        if self.pointer_in == Some(id) {
            self.pointer_in = None;
        }
    }

    /// Closes the small windows of `parent`, which closes or hides.
    pub(crate) fn close_popups(&mut self, ctx: &mut dyn PlatformContext, parent: WindowId) {
        let ids: Vec<WindowId> = self
            .popups
            .iter()
            .filter(|(_, p)| p.parent == parent)
            .map(|(&id, _)| id)
            .collect();
        if ids.is_empty() {
            return;
        }
        if let Some(w) = self.windows.get_mut(&parent) {
            w.surface.set_now(ctx.now());
            w.surface.dismiss_outside();
        }
        for id in ids {
            self.close_popup(ctx, id);
        }
        ctx.watch_presses(!self.popups.is_empty());
    }

    /// Asks the menus and popovers out of the windows that `of` picks to close.
    fn dismiss_popups(&mut self, ctx: &mut dyn PlatformContext, of: impl Fn(WindowId) -> bool) {
        let mut parents: Vec<WindowId> = self
            .popups
            .values()
            .map(|p| p.parent)
            .filter(|&p| of(p))
            .collect();
        parents.sort_by_key(|id| id.0);
        parents.dedup();
        for id in parents {
            if let Some(w) = self.windows.get_mut(&id) {
                w.surface.set_now(ctx.now());
                w.surface.dismiss_outside();
                self.after_input(ctx, id);
            }
        }
    }
}

// The windows without a screen exist only where Veka has no platform.
#[cfg(all(test, debug_assertions, not(any(windows, target_os = "macos"))))]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use veka_platform::{Modifiers, MouseButton, Size};
    use veka_ui::views::{Button, Menu};

    use super::*;
    use crate::App;
    use crate::drive::headless::{Driven, Script};

    fn press(app: &mut Driven<'_>, window: WindowId, position: Point) {
        app.event(PlatformEvent::PointerMoved { window, position });
        for pressed in [true, false] {
            app.event(PlatformEvent::PointerButton {
                window,
                position,
                button: MouseButton::Primary,
                pressed,
                modifiers: Modifiers::default(),
            });
        }
    }

    /// A dock at the bottom of the screen, 400 x 60 points, with a menu of 10 lines.
    fn dock(steps: impl FnOnce(&mut Driven<'_>, WindowId, Rc<Cell<usize>>) + 'static) {
        if cfg!(target_os = "linux") && veka_render_wgpu::Gpu::headless().is_err() {
            return;
        }
        veka_ui::window::set_screens(crate::drive::headless::screens());
        let chosen = Rc::new(Cell::new(0));
        let of_view = chosen.clone();
        let view = move || {
            let lines = (0..10).map(|i| {
                let chosen = of_view.clone();
                Button(format!("Line {i}"), move || chosen.set(i + 1))
            });
            Menu("Open", lines.collect())
        };
        let desc = WindowDesc::new("Dock")
            .size(Size::new(400.0, 60.0))
            .position(Point::new(500.0, 780.0))
            .activates(false);
        App::new()
            .window_with(desc, view)
            .run_on(Script(Box::new(move |app| {
                let id = app.windows()[0].0;
                steps(app, id, chosen);
            })))
            .unwrap();
    }

    #[test]
    fn a_menu_out_of_its_window_has_one_of_its_own() {
        dock(|app, dock, chosen| {
            assert!(!app.watches_presses());
            press(app, dock, Point::new(200.0, 30.0));
            let windows = app.windows();
            assert_eq!(windows.len(), 2, "{windows:?}");
            let (menu, frame) = windows[1];
            // Above the dock, within the screen.
            assert!(
                frame.y() > 0.0 && frame.y() < 600.0 && frame.max_y() <= 852.0,
                "{frame:?}"
            );
            assert!(app.watches_presses());

            // It follows its window.
            app.move_window(dock, Point::new(300.0, 780.0));
            let moved = app.windows()[1].1;
            assert!((moved.x() - frame.x() + 200.0).abs() < 1.0, "{moved:?}");

            // The pointer leaves the dock after it entered the menu.
            let middle = Point::new(frame.width() * 0.5, frame.height() * 0.5);
            app.event(PlatformEvent::PointerMoved {
                window: menu,
                position: middle,
            });
            app.event(PlatformEvent::PointerLeft { window: dock });
            press(app, menu, middle);
            assert!((4..=7).contains(&chosen.get()), "{}", chosen.get());
            assert_eq!(app.windows().len(), 1);
            assert!(!app.watches_presses());
        });
    }

    #[test]
    fn a_window_shows_the_cursor_its_views_ask_for() {
        if cfg!(target_os = "linux") && veka_render_wgpu::Gpu::headless().is_err() {
            return;
        }
        use veka_foundation::Cursor;
        let view = || {
            use veka_ui::prelude::*;
            HStack![
                spacing: 0;
                Rectangle().frame(100, 100).cursor(Cursor::Text),
                Rectangle().frame(100, 100)
            ]
        };
        let desc = WindowDesc::new("Cursors").size(Size::new(200.0, 100.0));
        App::new()
            .window_with(desc, view)
            .run_on(Script(Box::new(|app| {
                let window = app.windows()[0].0;
                let mut at = |x| {
                    let position = Point::new(x, 50.0);
                    app.event(PlatformEvent::PointerMoved { window, position });
                    app.cursor(window)
                };
                assert_eq!(at(50.0), Cursor::Text);
                assert_eq!(at(150.0), Cursor::Arrow);
            })))
            .unwrap();
    }

    #[test]
    fn a_press_in_another_app_closes_it() {
        dock(|app, dock, chosen| {
            press(app, dock, Point::new(200.0, 30.0));
            assert_eq!(app.windows().len(), 2);
            app.event(PlatformEvent::PressedElsewhere);
            assert_eq!(app.windows().len(), 1);
            assert_eq!(chosen.get(), 0);
            // And it opens again.
            press(app, dock, Point::new(200.0, 30.0));
            assert_eq!(app.windows().len(), 2);
        });
    }

    #[test]
    fn it_closes_with_its_window() {
        dock(|app, dock, _| {
            press(app, dock, Point::new(200.0, 30.0));
            assert_eq!(app.windows().len(), 2);
            app.event(PlatformEvent::CloseRequested { window: dock });
            assert!(app.windows().is_empty(), "{:?}", app.windows());
        });
    }
}
