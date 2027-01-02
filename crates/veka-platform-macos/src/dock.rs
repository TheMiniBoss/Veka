//! The badge and the progress on the icon of the app in the Dock (`NSDockTile`).

use std::cell::Cell;

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{MainThreadOnly, class, define_class, msg_send};
use objc2_app_kit::{NSApplication, NSColor, NSView};
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize, NSString};
use veka_platform::AppProgress;

thread_local! {
    static PROGRESS: Cell<Option<AppProgress>> = const { Cell::new(None) };
}

define_class!(
    // SAFETY: NSView has no rule for subclasses that only draw; no `Drop`.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "VekaDockTile"]
    struct DockTile;

    impl DockTile {
        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            draw(self.bounds());
        }
    }
);

fn fill(rect: NSRect, color: &NSColor) {
    let radius = rect.size.height / 2.0;
    color.setFill();
    // SAFETY: NSBezierPath as documented, inside `drawRect:`.
    unsafe {
        let path: Retained<AnyObject> = msg_send![
            class!(NSBezierPath),
            bezierPathWithRoundedRect: rect,
            xRadius: radius,
            yRadius: radius
        ];
        let _: () = msg_send![&*path, fill];
    }
}

/// The icon of the app, then the bar over its lower part.
fn draw(bounds: NSRect) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let app = NSApplication::sharedApplication(mtm);
    // SAFETY: an NSImage, or nothing, drawn inside `drawRect:`.
    unsafe {
        let icon: Option<Retained<AnyObject>> = msg_send![&*app, applicationIconImage];
        if let Some(icon) = icon {
            let _: () = msg_send![&*icon, drawInRect: bounds];
        }
    }
    let Some(progress) = PROGRESS.get() else { return };
    let (w, h) = (bounds.size.width, bounds.size.height);
    let bar = |x: f64, width: f64, inset: f64| {
        NSRect::new(
            NSPoint::new(w * 0.1 + x + inset, h * 0.12 + inset),
            NSSize::new(width - inset * 2.0, h * 0.11 - inset * 2.0),
        )
    };
    let length = w * 0.8;
    let gray =
        |white: f64, alpha: f64| NSColor::colorWithSRGBRed_green_blue_alpha(white, white, white, alpha);
    fill(bar(0.0, length, 0.0), &gray(1.0, 0.9));
    let inset = h * 0.012;
    fill(bar(0.0, length, inset), &gray(0.1, 0.75));
    let (start, part, color) = match progress {
        AppProgress::Value(v) => (0.0, v, NSColor::controlAccentColor()),
        AppProgress::Paused(v) => (0.0, v, NSColor::systemOrangeColor()),
        AppProgress::Error(v) => (0.0, v, NSColor::systemRedColor()),
        // The Dock does not animate a tile by itself: a piece in the middle says « at work ».
        AppProgress::Indeterminate => (0.3, 0.4, NSColor::controlAccentColor()),
    };
    if part > 0.0 {
        // At least a dot: a shorter pill would not be round.
        let width = (length * f64::from(part)).max(h * 0.11);
        fill(bar(length * start, width, inset), &color);
    }
}

/// A number or a short text on the icon (`""`: none).
pub fn set_app_badge(label: &str) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let app = NSApplication::sharedApplication(mtm);
    let label = (!label.is_empty()).then(|| NSString::from_str(label));
    // SAFETY: NSDockTile as documented, on the main thread.
    unsafe {
        let tile: Retained<AnyObject> = msg_send![&*app, dockTile];
        let _: () = msg_send![&*tile, setBadgeLabel: label.as_deref()];
    }
}

pub fn set_app_progress(progress: Option<AppProgress>) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    PROGRESS.set(progress);
    let app = NSApplication::sharedApplication(mtm);
    // SAFETY: NSDockTile as documented, on the main thread; it keeps the view.
    unsafe {
        let tile: Retained<AnyObject> = msg_send![&*app, dockTile];
        let view: Option<Retained<DockTile>> = progress.map(|_| {
            let size: NSSize = msg_send![&*tile, size];
            msg_send![DockTile::alloc(mtm), initWithFrame: NSRect::new(NSPoint::new(0.0, 0.0), size)]
        });
        // Without a view, the Dock shows the icon itself again.
        let _: () = msg_send![&*tile, setContentView: view.as_deref()];
        let _: () = msg_send![&*tile, display];
    }
}
