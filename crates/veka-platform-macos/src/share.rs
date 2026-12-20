//! The share sheet of macOS (`NSSharingServicePicker`), for `ShareLink`.

use std::cell::RefCell;

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{AllocAnyThread, MainThreadMarker};
use objc2_app_kit::{NSApplication, NSSharingServicePicker};
use objc2_foundation::{NSArray, NSPoint, NSRect, NSRectEdge, NSSize, NSString, NSURL};

thread_local! {
    /// The picker shown last: kept alive while it is on screen.
    static PICKER: RefCell<Option<Retained<NSSharingServicePicker>>> = const { RefCell::new(None) };
}

/// Shows the share sheet of the active window, pointing at `anchor` (x, y, width, height in points, from the
/// top-left of the window's content), with `texts`, web addresses `urls` and file paths `files`. False when
/// there is nothing to share or no window.
pub fn share(texts: &[String], urls: &[String], files: &[String], anchor: [f64; 4]) -> bool {
    let Some(mtm) = MainThreadMarker::new() else {
        return false;
    };
    let app = NSApplication::sharedApplication(mtm);
    let Some(window) = app.keyWindow().or_else(|| app.mainWindow()) else {
        return false;
    };
    let Some(view) = window.contentView() else {
        return false;
    };
    let mut items: Vec<Retained<AnyObject>> = Vec::new();
    for t in texts {
        items.push(Retained::into_super(Retained::into_super(NSString::from_str(t))));
    }
    for u in urls {
        if let Some(url) = NSURL::URLWithString(&NSString::from_str(u)) {
            items.push(Retained::into_super(Retained::into_super(url)));
        }
    }
    for f in files {
        let url = NSURL::fileURLWithPath(&NSString::from_str(f));
        items.push(Retained::into_super(Retained::into_super(url)));
    }
    if items.is_empty() {
        return false;
    }
    let array = NSArray::from_retained_slice(&items);
    let [x, y, w, h] = anchor;
    // From the top-left: the content view may count from the bottom.
    let y = if view.isFlipped() {
        y
    } else {
        view.bounds().size.height - y - h
    };
    let rect = NSRect::new(NSPoint::new(x, y), NSSize::new(w.max(1.0), h.max(1.0)));
    // SAFETY: the items are NSString and NSURL, which the picker takes (NSPasteboardWriting).
    let picker = unsafe { NSSharingServicePicker::initWithItems(NSSharingServicePicker::alloc(), &array) };
    picker.showRelativeToRect_ofView_preferredEdge(rect, &view, NSRectEdge::MinY);
    PICKER.with(|p| *p.borrow_mut() = Some(picker));
    true
}
