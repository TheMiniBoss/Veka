//! The icon of the app in the menu bar (`NSStatusItem`), with its menu.

use std::cell::RefCell;

use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyObject, Bool};
use objc2::{MainThreadOnly, class, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSMenu, NSMenuItem, NSStatusBar, NSStatusItem, NSVariableStatusItemLength,
};
use objc2_foundation::{MainThreadMarker, NSSize, NSString};
use veka_platform::{StatusIcon, StatusItem};

thread_local! {
    static ITEM: RefCell<Option<Retained<NSStatusItem>>> = const { RefCell::new(None) };
}

/// An `NSImage` of `icon`, as a template (macOS gives it the color of the menu bar), 18 points high.
fn image(icon: &StatusIcon) -> Option<Retained<AnyObject>> {
    let (w, h) = (icon.width as isize, icon.height as isize);
    if icon.rgba.len() < (w * h * 4) as usize {
        return None;
    }
    // SAFETY: NSBitmapImageRep allocates its own pixels (NULL planes), `w × h` RGBA rows of `w × 4`
    // bytes, filled below within that size; NSImage keeps the representation.
    unsafe {
        let rep: Allocated<AnyObject> = msg_send![class!(NSBitmapImageRep), alloc];
        let rep: Option<Retained<AnyObject>> = msg_send![
            rep,
            initWithBitmapDataPlanes: std::ptr::null_mut::<*mut u8>(),
            pixelsWide: w,
            pixelsHigh: h,
            bitsPerSample: 8isize,
            samplesPerPixel: 4isize,
            hasAlpha: Bool::YES,
            isPlanar: Bool::NO,
            colorSpaceName: &*NSString::from_str("NSDeviceRGBColorSpace"),
            bytesPerRow: w * 4,
            bitsPerPixel: 32isize
        ];
        let rep = rep?;
        let data: *mut u8 = msg_send![&*rep, bitmapData];
        if data.is_null() {
            return None;
        }
        // The representation wants premultiplied colors: black stays black.
        std::ptr::copy_nonoverlapping(icon.rgba.as_ptr(), data, icon.rgba.len());
        let size = NSSize::new(18.0 * icon.width as f64 / icon.height.max(1) as f64, 18.0);
        let img: Allocated<AnyObject> = msg_send![class!(NSImage), alloc];
        let img: Option<Retained<AnyObject>> = msg_send![img, initWithSize: size];
        let img = img?;
        let _: () = msg_send![&*img, addRepresentation: &*rep];
        let _: () = msg_send![&*img, setTemplate: Bool::YES];
        Some(img)
    }
}

/// Shows `item` in the menu bar (`None`: removes it).
pub fn set_status_item(mtm: MainThreadMarker, item: Option<&StatusItem>) {
    let Some(item) = item else {
        if let Some(old) = ITEM.with(|i| i.borrow_mut().take()) {
            NSStatusBar::systemStatusBar().removeStatusItem(&old);
        }
        return;
    };
    let status = ITEM.with(|i| {
        i.borrow_mut()
            .get_or_insert_with(|| {
                NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength)
            })
            .clone()
    });
    if let Some(button) = status.button(mtm) {
        let tip = NSString::from_str(&item.title);
        button.setToolTip(Some(&tip));
        match item.icon.as_ref().and_then(image) {
            Some(img) => {
                // SAFETY: an NSImage for the button.
                let _: () = unsafe { msg_send![&*button, setImage: &*img] };
                button.setTitle(&NSString::from_str(""));
            }
            None => button.setTitle(&tip),
        }
    }
    let app = NSApplication::sharedApplication(mtm);
    let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(&item.title));
    let new_item = move |title: &str, action: Option<objc2::runtime::Sel>, key: &str| {
        // SAFETY: designated initializer; the action goes up the responder chain to the app's delegate.
        unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                &NSString::from_str(title),
                action,
                &NSString::from_str(key),
            )
        }
    };
    crate::mac::fill_menu(
        mtm,
        &app,
        &menu,
        &item.menu.items,
        &new_item,
        sel!(vekaStatusItem:),
    );
    status.setMenu(Some(&menu));
}
