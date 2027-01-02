//! The AppKit implementation.
//!
//! As on Windows, AppKit may call our methods while the app is already handling an event (creating a window
//! causes a resize). Events therefore go through a queue, emptied only when the app is free.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::Rc;

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, ProtocolObject, Sel};
use objc2::{
    AnyThread, ClassType, DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send,
    sel,
};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSApplication,
    NSApplicationActivationPolicy, NSApplicationDelegate, NSApplicationDidChangeScreenParametersNotification,
    NSApplicationTerminateReply, NSBackingStoreType, NSColor, NSColorSpace, NSCursor,
    NSCursorFrameResizeDirections, NSCursorFrameResizePosition, NSDragOperation, NSDraggingContext,
    NSDraggingDestination, NSDraggingInfo, NSDraggingItem, NSDraggingSession, NSDraggingSource, NSEvent,
    NSEventMask, NSEventModifierFlags, NSEventPhase, NSEventType, NSFloatingWindowLevel, NSMenu, NSMenuItem,
    NSNormalWindowLevel, NSPanel, NSPasteboard, NSPasteboardTypeFileURL, NSPasteboardTypeRTF,
    NSPasteboardTypeString, NSPasteboardWriting, NSResponder, NSRunningApplication, NSScreen,
    NSSystemColorsDidChangeNotification, NSTextInputClient, NSTrackingArea, NSTrackingAreaOptions, NSView,
    NSWindow, NSWindowButton, NSWindowCollectionBehavior, NSWindowDelegate, NSWindowStyleMask,
    NSWindowTabbingMode, NSWindowTitleVisibility, NSWorkspace,
    NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification,
};
use objc2_foundation::{
    NSArray, NSAttributedString, NSAttributedStringKey, NSData, NSNotFound, NSNotification,
    NSNotificationCenter, NSNumber, NSObject, NSObjectProtocol, NSPoint, NSProcessInfo, NSRange,
    NSRangePointer, NSRect, NSSize, NSString, NSUInteger, NSURL, NSUserDefaults, ns_string,
};
use raw_window_handle::{
    AppKitWindowHandle, DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, RawWindowHandle,
    WindowHandle,
};
use veka_platform::{
    Appearance, Chrome, Color, ColorScheme, Cursor, DragData, DropOffer, DropOperation, DropOperations, Ime,
    Instant, Key, Modifiers, MouseButton, Platform, PlatformApp, PlatformContext, PlatformError,
    PlatformEvent, PlatformWindow, Point, Rect, RegionKind, Result, Screen, ScrollPhase, Size, Vector,
    WindowAction, WindowDesc, WindowId, WindowInfo, WindowLevel, WindowRegion,
};

/// A line of the wheel, in points.
const WHEEL_LINE: f32 = 20.0;

/// The macOS platform. `MacPlatform::new().run(app)` opens the loop (on the main thread).
#[derive(Debug, Default)]
pub struct MacPlatform;

impl MacPlatform {
    pub fn new() -> Self {
        Self
    }
}

/// What the view and the delegate must know about a window.
#[derive(Debug)]
struct WinData {
    id: WindowId,
    scale: Cell<f32>,
    size: Cell<Size>,
    regions: RefCell<Vec<WindowRegion>>,
    /// The view draws its own bar (`Chrome::Hidden` or `Chrome::Custom`).
    custom: bool,
    /// `Chrome::Custom { transparent: true }`.
    transparent: bool,
    /// `WindowDesc::window_buttons`.
    buttons: Option<Point>,
    /// The last state sent to the app.
    info: Cell<WindowInfo>,
    /// Transparent window: the drawn areas (points), outside which clicks go through.
    hit_area: RefCell<Option<Vec<Rect>>>,
    /// The area of the edited text (points), for the IME's window. `None`: nothing takes text.
    ime_area: Cell<Option<Rect>>,
    /// What a drop can do with the drag carried out of the window.
    drag_operations: Cell<DropOperations>,
    /// VoiceOver (AccessKit).
    access: crate::access::Access,
    /// `WindowDesc::activates`.
    activates: bool,
    /// The pointer is over a web page under the view: the presses go to it ([`let_pointer_through`]).
    passes: Cell<bool>,
    /// The cursor the views ask for.
    cursor: Cell<Cursor>,
    /// The keys the app answers while a web page has the keyboard.
    page_shortcuts: RefCell<Vec<(Key, Modifiers)>>,
}

// ---------------------------------------------------------------------------------------------
// La vue

#[derive(Debug)]
struct ViewIvars {
    data: Rc<WinData>,
    /// The view's `CADisplayLink` (macOS 14+), created at the first frame asked for. It paces the animations:
    /// AppKit forgets a `setNeedsDisplay` called during `drawRect:`, so an animation that asks for a frame
    /// from its rendering would stop after the first.
    link: RefCell<Option<Retained<AnyObject>>>,
    /// A frame is asked for at the next vertical sync.
    wants_frame: Cell<bool>,
    /// Transparent window: a timer that checks whether the pointer is over a drawn area.
    poll: RefCell<Option<Retained<AnyObject>>>,
    /// The text being composed (IME, dead key), empty otherwise.
    marked: RefCell<String>,
}

define_class!(
    // SAFETY: NSView has no special requirement to be subclassed; no `Drop`.
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "VekaView"]
    #[ivars = ViewIvars]
    #[derive(Debug)]
    struct VekaView;

    impl VekaView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstResponder))]
        fn accepts_first_responder(&self) -> bool {
            true
        }

        // `nil`: the view is not there, and AppKit asks the web page under it.
        #[unsafe(method_id(hitTest:))]
        fn hit_test(&self, point: NSPoint) -> Option<Retained<NSView>> {
            let passes = self.ivars().data.passes.get();
            // SAFETY: NSView's own implementation, with the same argument.
            let hit = || unsafe { msg_send![super(self), hitTest: point] };
            if passes { None } else { hit() }
        }

        // AppKit asks every view of the window, before the one that has the keyboard: a shortcut of the app
        // answers from a web page too.
        #[unsafe(method(performKeyEquivalent:))]
        fn perform_key_equivalent(&self, event: &NSEvent) -> bool {
            // SAFETY: NSView's own implementation, with the same argument.
            self.page_shortcut(event) || unsafe { msg_send![super(self), performKeyEquivalent: event] }
        }

        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: &NSEvent) {
            self.key(event, true);
        }

        // Shift, ⌃, ⌥ and ⌘ come here, not in `keyDown:`.
        #[unsafe(method(flagsChanged:))]
        fn flags_changed(&self, event: &NSEvent) {
            push(PlatformEvent::ModifiersChanged {
                window: self.id(),
                modifiers: modifiers_of(event),
            });
            pump();
        }

        #[unsafe(method(keyUp:))]
        fn key_up(&self, event: &NSEvent) {
            self.key(event, false);
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            push(PlatformEvent::RedrawRequested { window: self.id() });
            pump();
        }

        #[unsafe(method(vekaDisplayLinkFired:))]
        fn display_link_fired(&self, _link: &AnyObject) {
            if self.ivars().wants_frame.replace(false) {
                push(PlatformEvent::RedrawRequested { window: self.id() });
                pump();
            }
            // Nothing asked again during the rendering: the link stops (0 % CPU at rest).
            if !self.ivars().wants_frame.get() {
                self.set_link_paused(true);
            }
        }

        /// Transparent window: outside the drawn areas, the window ignores the mouse and clicks go to the
        /// windows below (not during a drag).
        #[unsafe(method(vekaPollPointer:))]
        fn poll_pointer(&self, _timer: &AnyObject) {
            let Some(window) = self.window() else {
                return;
            };
            if NSEvent::pressedMouseButtons() != 0 {
                return;
            }
            let in_window = window.convertPointFromScreen(NSEvent::mouseLocation());
            let p = self.convertPoint_fromView(in_window, None);
            let p = Point::new(p.x as f32, p.y as f32);
            let ignore = match self.ivars().data.hit_area.borrow().as_ref() {
                Some(area) => !area.iter().any(|r| r.contains(p)),
                None => false,
            };
            if window.ignoresMouseEvents() != ignore {
                window.setIgnoresMouseEvents(ignore);
            }
        }

        #[unsafe(method(setFrameSize:))]
        fn set_frame_size(&self, size: NSSize) {
            // SAFETY: calls NSView's implementation with the same argument.
            let _: () = unsafe { msg_send![super(self), setFrameSize: size] };
            self.update_size();
            self.setNeedsDisplay(true);
        }

        #[unsafe(method(viewDidChangeBackingProperties))]
        fn did_change_backing(&self) {
            let scale = self.window().map_or(1.0, |w| w.backingScaleFactor() as f32);
            let data = &self.ivars().data;
            if scale != data.scale.get() {
                data.scale.set(scale);
                push(PlatformEvent::ScaleChanged { window: data.id, scale });
                self.update_size();
                self.setNeedsDisplay(true);
            }
        }

        #[unsafe(method(vekaPlaceButtons))]
        fn veka_place_buttons(&self) {
            self.place_buttons_again();
        }

        #[unsafe(method(viewDidChangeEffectiveAppearance))]
        fn did_change_appearance(&self) {
            self.keep_buttons_in_place();
            refresh_appearance(MainThreadMarker::from(self));
            pump();
        }

        #[unsafe(method(scrollWheel:))]
        fn scroll_wheel(&self, event: &NSEvent) {
            self.scroll(event);
        }

        #[unsafe(method(magnifyWithEvent:))]
        fn magnify_with_event(&self, event: &NSEvent) {
            self.magnify(event);
        }

        // AppKit shows it again by itself when the pointer comes back from an edge or from another window.
        #[unsafe(method(resetCursorRects))]
        fn reset_cursor_rects(&self) {
            let data = &self.ivars().data;
            // A web page sets its own.
            if !data.passes.get() {
                self.addCursorRect_cursor(self.bounds(), &system_cursor(data.cursor.get()));
            }
        }

        #[unsafe(method(mouseMoved:))]
        fn mouse_moved(&self, event: &NSEvent) {
            self.hold_still_over(self.position(event));
            self.moved(event);
        }

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, event: &NSEvent) {
            self.moved(event);
        }

        #[unsafe(method(rightMouseDragged:))]
        fn right_mouse_dragged(&self, event: &NSEvent) {
            self.moved(event);
        }

        #[unsafe(method(otherMouseDragged:))]
        fn other_mouse_dragged(&self, event: &NSEvent) {
            self.moved(event);
        }

        #[unsafe(method(mouseExited:))]
        fn mouse_exited(&self, _event: &NSEvent) {
            if let Some(window) = self.window() {
                window.setMovable(true);
            }
            self.show_cursor(Cursor::Arrow);
            push(PlatformEvent::PointerLeft { window: self.id() });
            pump();
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            self.hold_still_over(self.position(event));
            if self.drag_window(event) {
                return;
            }
            self.button(event, MouseButton::Primary, true);
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, event: &NSEvent) {
            self.button(event, MouseButton::Primary, false);
        }

        #[unsafe(method(rightMouseDown:))]
        fn right_mouse_down(&self, event: &NSEvent) {
            self.button(event, MouseButton::Secondary, true);
        }

        #[unsafe(method(rightMouseUp:))]
        fn right_mouse_up(&self, event: &NSEvent) {
            self.button(event, MouseButton::Secondary, false);
        }

        #[unsafe(method(otherMouseDown:))]
        fn other_mouse_down(&self, event: &NSEvent) {
            self.button(event, other_button(event), true);
        }

        #[unsafe(method(otherMouseUp:))]
        fn other_mouse_up(&self, event: &NSEvent) {
            self.button(event, other_button(event), false);
        }
    }

    unsafe impl NSObjectProtocol for VekaView {}

    // Drags of text and files from the other apps.
    unsafe impl NSDraggingDestination for VekaView {
        #[unsafe(method(draggingEntered:))]
        fn dragging_entered(&self, sender: &ProtocolObject<dyn NSDraggingInfo>) -> NSDragOperation {
            self.drag_over(sender)
        }

        #[unsafe(method(draggingUpdated:))]
        fn dragging_updated(&self, sender: &ProtocolObject<dyn NSDraggingInfo>) -> NSDragOperation {
            self.drag_over(sender)
        }

        #[unsafe(method(draggingExited:))]
        fn dragging_exited(&self, _sender: Option<&ProtocolObject<dyn NSDraggingInfo>>) {
            push(PlatformEvent::DragLeft { window: self.id() });
            pump();
        }

        #[unsafe(method(prepareForDragOperation:))]
        fn prepare_for_drag(&self, _sender: &ProtocolObject<dyn NSDraggingInfo>) -> bool {
            true
        }

        #[unsafe(method(performDragOperation:))]
        fn perform_drag(&self, sender: &ProtocolObject<dyn NSDraggingInfo>) -> bool {
            DROP_ANSWER.with(|a| a.set(None));
            push(PlatformEvent::Dropped {
                window: self.id(),
                position: self.drag_position(sender),
                items: drag_items(&sender.draggingPasteboard()),
                offer: drop_offer(sender.draggingSourceOperationMask()),
            });
            pump();
            DROP_ANSWER.with(|a| a.get()).is_some()
        }
    }

    // A drag carried out of the window, to the other apps.
    unsafe impl NSDraggingSource for VekaView {
        #[unsafe(method(draggingSession:sourceOperationMaskForDraggingContext:))]
        fn source_operation_mask(&self, _session: &NSDraggingSession, _context: NSDraggingContext) -> NSDragOperation {
            drag_mask(self.ivars().data.drag_operations.get())
        }

        #[unsafe(method(draggingSession:endedAtPoint:operation:))]
        fn ended(&self, _session: &NSDraggingSession, _point: NSPoint, operation: NSDragOperation) {
            // The session took the button release: the press is over.
            push(PlatformEvent::PointerLeft { window: self.id() });
            push(PlatformEvent::DragEnded {
                window: self.id(),
                operation: drag_operations(operation).iter().next(),
            });
            pump();
        }
    }

    // The IME and the dead keys go through `interpretKeyEvents:`, which calls these methods back.
    unsafe impl NSTextInputClient for VekaView {
        #[unsafe(method(insertText:replacementRange:))]
        unsafe fn insert_text(&self, string: &AnyObject, _replacement: NSRange) {
            let text = ns_text(string);
            let had_marked = !std::mem::take(&mut *self.ivars().marked.borrow_mut()).is_empty();
            let window = self.id();
            let text: String = text.chars().filter(|c| !c.is_control()).collect();
            let mut chars = text.chars();
            match (chars.next(), chars.next()) {
                (Some(ch), None) if !had_marked && !('\u{F700}'..='\u{F8FF}').contains(&ch) => {
                    push(PlatformEvent::Char { window, ch })
                }
                _ if text.is_empty() && !had_marked => {}
                _ => push(PlatformEvent::Ime {
                    window,
                    ime: Ime::Commit(text),
                }),
            }
        }

        #[unsafe(method(doCommandBySelector:))]
        unsafe fn do_command_by_selector(&self, _selector: Sel) {
            // Enter, Backspace, arrows… already left as `PlatformEvent::Key`.
        }

        #[unsafe(method(setMarkedText:selectedRange:replacementRange:))]
        unsafe fn set_marked_text(&self, string: &AnyObject, selected: NSRange, _replacement: NSRange) {
            let text = ns_text(string);
            let units: Vec<u16> = text.encode_utf16().collect();
            let start = byte_offset(&units, selected.location);
            let end = byte_offset(&units, selected.location.saturating_add(selected.length));
            *self.ivars().marked.borrow_mut() = text.clone();
            let cursor = (!text.is_empty()).then_some((start, end));
            push(PlatformEvent::Ime {
                window: self.id(),
                ime: Ime::Preedit { text, cursor },
            });
        }

        #[unsafe(method(unmarkText))]
        fn unmark_text(&self) {
            let text = std::mem::take(&mut *self.ivars().marked.borrow_mut());
            if !text.is_empty() {
                push(PlatformEvent::Ime {
                    window: self.id(),
                    ime: Ime::Commit(text),
                });
            }
        }

        #[unsafe(method(selectedRange))]
        fn selected_range(&self) -> NSRange {
            NSRange::new(NSNotFound as usize, 0)
        }

        #[unsafe(method(markedRange))]
        fn marked_range(&self) -> NSRange {
            let marked = self.ivars().marked.borrow();
            if marked.is_empty() {
                NSRange::new(NSNotFound as usize, 0)
            } else {
                NSRange::new(0, marked.encode_utf16().count())
            }
        }

        #[unsafe(method(hasMarkedText))]
        fn has_marked_text(&self) -> bool {
            !self.ivars().marked.borrow().is_empty()
        }

        #[unsafe(method_id(attributedSubstringForProposedRange:actualRange:))]
        unsafe fn attributed_substring(
            &self,
            _range: NSRange,
            _actual: NSRangePointer,
        ) -> Option<Retained<NSAttributedString>> {
            None
        }

        #[unsafe(method_id(validAttributesForMarkedText))]
        fn valid_attributes(&self) -> Retained<NSArray<NSAttributedStringKey>> {
            NSArray::new()
        }

        #[unsafe(method(firstRectForCharacterRange:actualRange:))]
        unsafe fn first_rect(&self, _range: NSRange, _actual: NSRangePointer) -> NSRect {
            let Some(area) = self.ivars().data.ime_area.get() else {
                return NSRect::ZERO;
            };
            let local = NSRect::new(
                NSPoint::new(area.x() as f64, area.y() as f64),
                NSSize::new(area.width() as f64, area.height() as f64),
            );
            let in_window = self.convertRect_toView(local, None);
            match self.window() {
                Some(w) => w.convertRectToScreen(in_window),
                None => in_window,
            }
        }

        #[unsafe(method(characterIndexForPoint:))]
        fn character_index(&self, _point: NSPoint) -> NSUInteger {
            NSNotFound as NSUInteger
        }
    }
);

/// The modifiers of an event.
fn modifiers_of(event: &NSEvent) -> Modifiers {
    modifiers_from(event.modifierFlags())
}

fn modifiers_from(f: NSEventModifierFlags) -> Modifiers {
    let mut m = Modifiers::NONE;
    if f.contains(NSEventModifierFlags::Shift) {
        m |= Modifiers::SHIFT;
    }
    if f.contains(NSEventModifierFlags::Control) {
        m |= Modifiers::CONTROL;
    }
    if f.contains(NSEventModifierFlags::Option) {
        m |= Modifiers::ALT;
    }
    if f.contains(NSEventModifierFlags::Command) {
        m |= Modifiers::META;
    }
    m
}

/// The logical key of an event: named keys by their code (kVK_*), the others by their character without
/// modifiers, in the active layout.
fn key_of(event: &NSEvent) -> Option<Key> {
    Some(match event.keyCode() {
        36 | 76 => Key::Enter,
        48 => Key::Tab,
        53 => Key::Escape,
        51 => Key::Backspace,
        117 => Key::Delete,
        114 => Key::Insert,
        123 => Key::ArrowLeft,
        124 => Key::ArrowRight,
        125 => Key::ArrowDown,
        126 => Key::ArrowUp,
        115 => Key::Home,
        119 => Key::End,
        116 => Key::PageUp,
        121 => Key::PageDown,
        122 => Key::F(1),
        120 => Key::F(2),
        99 => Key::F(3),
        118 => Key::F(4),
        96 => Key::F(5),
        97 => Key::F(6),
        98 => Key::F(7),
        100 => Key::F(8),
        101 => Key::F(9),
        109 => Key::F(10),
        103 => Key::F(11),
        111 => Key::F(12),
        105 => Key::F(13),
        107 => Key::F(14),
        113 => Key::F(15),
        106 => Key::F(16),
        64 => Key::F(17),
        79 => Key::F(18),
        80 => Key::F(19),
        90 => Key::F(20),
        _ => {
            let s = event.charactersIgnoringModifiers()?.to_string();
            let c = s.chars().next().filter(|c| !c.is_control())?;
            // AppKit's function keys (U+F700…) without a known code are ignored.
            if ('\u{F700}'..='\u{F8FF}').contains(&c) {
                return None;
            }
            Key::Character(c.to_lowercase().next().unwrap_or(c))
        }
    })
}

/// The text of an `NSString` or an `NSAttributedString` received from the IME.
fn ns_text(object: &AnyObject) -> String {
    if let Some(s) = object.downcast_ref::<NSAttributedString>() {
        return s.string().to_string();
    }
    if let Some(s) = object.downcast_ref::<NSString>() {
        return s.to_string();
    }
    String::new()
}

/// The position in UTF-8 bytes that matches `units` UTF-16 units of the text.
fn byte_offset(text: &[u16], units: usize) -> usize {
    char::decode_utf16(text[..units.min(text.len())].iter().copied())
        .map(|c| c.map_or(3, char::len_utf8))
        .sum()
}

/// The text of the system clipboard.
pub fn clipboard_text() -> Option<String> {
    // SAFETY: `NSPasteboardTypeString` is a constant of AppKit.
    let kind = unsafe { NSPasteboardTypeString };
    NSPasteboard::generalPasteboard()
        .stringForType(kind)
        .map(|s| s.to_string())
}

/// Puts text in the system clipboard.
pub fn set_clipboard_text(text: &str) {
    let board = NSPasteboard::generalPasteboard();
    board.clearContents();
    // SAFETY : voir `clipboard_text`.
    let kind = unsafe { NSPasteboardTypeString };
    board.setString_forType(&NSString::from_str(text), kind);
}

/// The rich text (RTF) on the system's clipboard, if any.
pub fn clipboard_rtf() -> Option<Vec<u8>> {
    // SAFETY: an AppKit constant.
    let kind = unsafe { NSPasteboardTypeRTF };
    NSPasteboard::generalPasteboard()
        .dataForType(kind)
        .map(|d| d.to_vec())
}

/// Puts a text and its rich form (RTF) on the system's clipboard.
pub fn set_clipboard_rtf(text: &str, rtf: &[u8]) {
    set_clipboard_text(text);
    // SAFETY: an AppKit constant.
    let kind = unsafe { NSPasteboardTypeRTF };
    NSPasteboard::generalPasteboard().setData_forType(Some(&NSData::with_bytes(rtf)), kind);
}

/// Opens a web address (or any URL) with its app: the default browser for `https`. False when the
/// address is not valid or nothing opened it.
pub fn open_url(url: &str) -> bool {
    match NSURL::URLWithString(&NSString::from_str(url)) {
        Some(u) => NSWorkspace::sharedWorkspace().openURL(&u),
        None => false,
    }
}

fn other_button(event: &NSEvent) -> MouseButton {
    match event.buttonNumber() {
        2 => MouseButton::Middle,
        n => MouseButton::Other(n as u16),
    }
}

impl VekaView {
    /// Gives `event` to the views if it is a shortcut of the app, typed in a web page.
    fn page_shortcut(&self, event: &NSEvent) -> bool {
        let shortcuts = self.ivars().data.page_shortcuts.borrow().clone();
        let found = !shortcuts.is_empty()
            && !self.has_keyboard()
            && key_of(event).is_some_and(|key| shortcuts.contains(&(key, modifiers_of(event))));
        if found {
            self.key(event, true);
            self.key(event, false);
        }
        found
    }

    fn has_keyboard(&self) -> bool {
        let first = self.window().and_then(|w| w.firstResponder());
        let this: &NSResponder = self;
        first.is_some_and(|f| std::ptr::eq(&*f, this))
    }

    fn new(mtm: MainThreadMarker, data: Rc<WinData>, frame: NSRect) -> Retained<Self> {
        // A dock is never the key window: it follows the pointer whatever app is in front.
        let active = if data.activates {
            NSTrackingAreaOptions::ActiveInKeyWindow
        } else {
            NSTrackingAreaOptions::ActiveAlways
        };
        let this = Self::alloc(mtm).set_ivars(ViewIvars {
            data,
            link: RefCell::new(None),
            wants_frame: Cell::new(false),
            poll: RefCell::new(None),
            marked: RefCell::new(String::new()),
        });
        // SAFETY: `initWithFrame:` is the designated initializer of NSView.
        let view: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: frame] };
        view.setWantsLayer(true);
        // Hover and exit, over the whole view whatever its size.
        let options = NSTrackingAreaOptions::MouseEnteredAndExited
            | NSTrackingAreaOptions::MouseMoved
            | active
            | NSTrackingAreaOptions::InVisibleRect;
        // SAFETY: the view owns the tracking area and outlives it.
        let area = unsafe {
            NSTrackingArea::initWithRect_options_owner_userInfo(
                NSTrackingArea::alloc(),
                NSRect::ZERO,
                options,
                Some(&view),
                None,
            )
        };
        view.addTrackingArea(&area);
        // SAFETY: AppKit's pasteboard types, constant strings.
        let types = unsafe { [NSPasteboardTypeFileURL, NSPasteboardTypeString] };
        view.registerForDraggedTypes(&NSArray::from_slice(&types));
        view
    }

    /// Where a drag from another app is, in the view.
    fn drag_position(&self, sender: &ProtocolObject<dyn NSDraggingInfo>) -> Point {
        let p = self.convertPoint_fromView(sender.draggingLocation(), None);
        Point::new(p.x as f32, p.y as f32)
    }

    /// A drag from another app over the view: whether the app takes it there.
    fn drag_over(&self, sender: &ProtocolObject<dyn NSDraggingInfo>) -> NSDragOperation {
        DROP_ANSWER.with(|a| a.set(None));
        let mask = sender.draggingSourceOperationMask();
        push(PlatformEvent::DragOver {
            window: self.id(),
            position: self.drag_position(sender),
            items: drag_items(&sender.draggingPasteboard()),
            offer: drop_offer(mask),
        });
        pump();
        match DROP_ANSWER.with(|a| a.get()) {
            Some(DropOperation::Copy) => NSDragOperation::Copy,
            Some(DropOperation::Link) => NSDragOperation::Link,
            // With ⌘ held, a source can offer the generic operation only.
            Some(DropOperation::Move) if !mask.contains(NSDragOperation::Move) => NSDragOperation::Generic,
            Some(DropOperation::Move) => NSDragOperation::Move,
            None => NSDragOperation::None,
        }
    }

    /// Carries `items` out of the window, from the mouse event in progress.
    fn start_drag(&self, items: &[DragData], operations: DropOperations) -> bool {
        let mtm = self.mtm();
        let Some(event) = NSApplication::sharedApplication(mtm).currentEvent() else {
            return false;
        };
        let p = self.convertPoint_fromView(event.locationInWindow(), None);
        let frame = NSRect::new(NSPoint::new(p.x - 16.0, p.y - 16.0), NSSize::new(32.0, 32.0));
        let mut out = Vec::new();
        for item in items {
            let writer: Retained<ProtocolObject<dyn NSPasteboardWriting>> = match item {
                DragData::Text(t) => ProtocolObject::from_retained(NSString::from_str(t)),
                DragData::File(path) => ProtocolObject::from_retained(NSURL::fileURLWithPath(
                    &NSString::from_str(&path.to_string_lossy()),
                )),
            };
            let d = NSDraggingItem::initWithPasteboardWriter(NSDraggingItem::alloc(), &writer);
            // SAFETY: no image: the system shows its own.
            unsafe { d.setDraggingFrame_contents(frame, None) };
            out.push(d);
        }
        if out.is_empty() {
            return false;
        }
        self.ivars().data.drag_operations.set(operations);
        let source = ProtocolObject::from_ref(self);
        self.beginDraggingSessionWithItems_event_source(&NSArray::from_retained_slice(&out), &event, source);
        true
    }

    fn id(&self) -> WindowId {
        self.ivars().data.id
    }

    /// A key: the `Key` event, then, on a press, the typed text (without ⌘ or Ctrl, which make shortcuts).
    /// `characters` already gives the composed character after a dead key.
    fn key(&self, event: &NSEvent, pressed: bool) {
        let window = self.id();
        let modifiers = modifiers_of(event);
        let composing = !self.ivars().marked.borrow().is_empty();
        // During a composition, the keys (Enter, arrows…) belong to the IME.
        if !composing && let Some(key) = key_of(event) {
            push(PlatformEvent::Key {
                window,
                key,
                modifiers,
                pressed,
                repeat: pressed && event.isARepeat(),
            });
        }
        let shortcut = modifiers.contains(Modifiers::META) || modifiers.contains(Modifiers::CONTROL);
        if pressed && self.ivars().data.ime_area.get().is_some() && (composing || !shortcut) {
            // A field has the focus: the IME and the dead keys, which call `insertText:` and `setMarkedText:`
            // back.
            let events = NSArray::from_retained_slice(&[event.retain()]);
            self.interpretKeyEvents(&events);
        } else if pressed && !shortcut {
            let text = event.characters().map(|s| s.to_string()).unwrap_or_default();
            for ch in text.chars() {
                if !ch.is_control() && !('\u{F700}'..='\u{F8FF}').contains(&ch) {
                    push(PlatformEvent::Char { window, ch });
                }
            }
        }
        pump();
    }

    /// Asks for a frame at the next vertical sync of the window's screen.
    fn request_frame(&self) {
        self.ivars().wants_frame.set(true);
        if self.ivars().link.borrow().is_none() {
            // SAFETY: `displayLinkWithTarget:selector:` (NSView, macOS 14) returns an autoreleased
            // CADisplayLink; the target (the view) responds to the selector. The link retains the view: it is
            // invalidated on closing (`invalidate_link`).
            let has_link: bool =
                unsafe { msg_send![self, respondsToSelector: sel!(displayLinkWithTarget:selector:)] };
            let link: Option<Retained<AnyObject>> = if has_link {
                unsafe { msg_send![self, displayLinkWithTarget: self, selector: sel!(vekaDisplayLinkFired:)] }
            } else {
                None
            };
            let Some(link) = link else {
                // Without a link (an older macOS): AppKit's drawing, outside `drawRect:`.
                let view = self.retain();
                // SAFETY: the main queue exists for the whole life of the process.
                unsafe {
                    dispatch_async_f(
                        &raw const _dispatch_main_q,
                        Retained::into_raw(view).cast(),
                        needs_display_on_main,
                    )
                };
                return;
            };
            let run_loop = AnyClass::get(c"NSRunLoop").expect("NSRunLoop");
            // SAFETY: `mainRunLoop` always exists; `NSRunLoopCommonModes` is a constant of Foundation. The
            // common modes keep the animations during a resize.
            unsafe {
                let main: *mut AnyObject = msg_send![run_loop, mainRunLoop];
                let _: () = msg_send![&*link, addToRunLoop: main, forMode: NSRunLoopCommonModes];
            }
            *self.ivars().link.borrow_mut() = Some(link);
        }
        self.set_link_paused(false);
    }

    fn set_link_paused(&self, paused: bool) {
        if let Some(link) = self.ivars().link.borrow().as_ref() {
            // SAFETY: `setPaused:` of CADisplayLink.
            let _: () = unsafe { msg_send![&**link, setPaused: paused] };
        }
    }

    /// Starts the timer of `vekaPollPointer:` (20 times per second), only once.
    fn start_pointer_poll(&self) {
        if self.ivars().poll.borrow().is_some() {
            return;
        }
        let class = AnyClass::get(c"NSTimer").expect("NSTimer");
        // SAFETY: `scheduledTimerWithTimeInterval:target:selector:userInfo:repeats:` adds the timer to the
        // current loop (the main one); the view responds to the selector. The timer retains the view: it is
        // invalidated on closing.
        let timer: Option<Retained<AnyObject>> = unsafe {
            msg_send![class, scheduledTimerWithTimeInterval: 0.05f64, target: self,
                selector: sel!(vekaPollPointer:), userInfo: std::ptr::null::<AnyObject>(), repeats: true]
        };
        *self.ivars().poll.borrow_mut() = timer;
    }

    /// Removes the link from the loop (it retains the view).
    fn invalidate_link(&self) {
        if let Some(timer) = self.ivars().poll.borrow_mut().take() {
            // SAFETY: `invalidate` of NSTimer.
            let _: () = unsafe { msg_send![&*timer, invalidate] };
        }
        if let Some(link) = self.ivars().link.borrow_mut().take() {
            // SAFETY: `invalidate` of CADisplayLink.
            let _: () = unsafe { msg_send![&*link, invalidate] };
        }
    }

    fn update_size(&self) {
        let data = &self.ivars().data;
        let frame = self.frame();
        let size = Size::new(frame.size.width as f32, frame.size.height as f32);
        data.size.set(size);
        let scale = data.scale.get();
        let (width, height) = pixels(size, scale);
        push(PlatformEvent::WindowResized {
            window: data.id,
            size,
            width,
            height,
        });
        pump();
    }

    /// The wheel or the trackpad. The system's momentum (`momentumPhase`) is ignored: Veka computes its own,
    /// the same on Windows and on macOS.
    fn scroll(&self, event: &NSEvent) {
        if event.momentumPhase() != NSEventPhase::None {
            return;
        }
        let precise = event.hasPreciseScrollingDeltas();
        // A mouse wheel gives lines; the trackpad gives points.
        let unit = if precise { 1.0 } else { WHEEL_LINE };
        let delta = Vector::new(
            -(event.scrollingDeltaX() as f32) * unit,
            -(event.scrollingDeltaY() as f32) * unit,
        );
        let phase = event.phase();
        let phase = if !precise {
            ScrollPhase::Wheel
        } else if phase.intersects(NSEventPhase::Began | NSEventPhase::MayBegin) {
            ScrollPhase::Began
        } else if phase.intersects(NSEventPhase::Ended | NSEventPhase::Cancelled) {
            ScrollPhase::Ended
        } else {
            ScrollPhase::Changed
        };
        if phase == ScrollPhase::Wheel && delta == Vector::new(0.0, 0.0) {
            return;
        }
        push(PlatformEvent::Scroll {
            window: self.id(),
            position: self.position(event),
            delta,
            phase,
        });
        pump();
    }

    /// A pinch on the trackpad.
    fn magnify(&self, event: &NSEvent) {
        let phase = event.phase();
        let phase = if phase.intersects(NSEventPhase::Began | NSEventPhase::MayBegin) {
            ScrollPhase::Began
        } else if phase.intersects(NSEventPhase::Ended | NSEventPhase::Cancelled) {
            ScrollPhase::Ended
        } else {
            ScrollPhase::Changed
        };
        push(PlatformEvent::Magnify {
            window: self.id(),
            position: self.position(event),
            delta: event.magnification() as f32,
            phase,
        });
        pump();
    }

    fn position(&self, event: &NSEvent) -> Point {
        let p = self.convertPoint_fromView(event.locationInWindow(), None);
        Point::new(p.x as f32, p.y as f32)
    }

    /// AppKit puts the window's buttons back in their system place when the appearance changes: places
    /// them again, now and on the next turn of the run loop, once AppKit has laid the title bar out.
    fn keep_buttons_in_place(&self) {
        if self.ivars().data.buttons.is_none() {
            return;
        }
        self.place_buttons_again();
        let none = std::ptr::null::<AnyObject>();
        // SAFETY: `vekaPlaceButtons` takes no argument, and the run loop retains the view until then.
        let _: () = unsafe {
            msg_send![self, performSelector: sel!(vekaPlaceButtons), withObject: none, afterDelay: 0.0f64]
        };
    }

    fn place_buttons_again(&self) {
        if let (Some(at), Some(window)) = (self.ivars().data.buttons, self.window()) {
            place_window_buttons(&window, at);
        }
    }

    /// The cursor of the views, where the pointer is. Only when it changes: near an edge that resizes the
    /// window, AppKit shows its own over the arrow.
    fn show_cursor(&self, cursor: Cursor) {
        let data = &self.ivars().data;
        if data.cursor.replace(cursor) != cursor && !data.passes.get() {
            self.refresh_cursor();
        }
    }

    fn refresh_cursor(&self) {
        if let Some(window) = self.window() {
            window.invalidateCursorRectsForView(self);
        }
        // At once: AppKit does not look at the rectangles while a button is held, nor for a dock.
        system_cursor(self.ivars().data.cursor.get()).set();
    }

    /// What the last region drawn over `p` is for.
    fn region_at(&self, p: Point) -> Option<RegionKind> {
        let regions = self.ivars().data.regions.borrow();
        regions.iter().rev().find(|r| r.rect.contains(p)).map(|r| r.kind)
    }

    /// AppKit moves a window by any view under its title bar, so a drag from a button of the bar would
    /// carry the window along and then press it. While the pointer is over a view that takes it inside a
    /// drag area, the window holds still; the drag areas still move it.
    fn hold_still_over(&self, p: Point) {
        if !self.ivars().data.custom {
            return;
        }
        let taken = matches!(
            self.region_at(p),
            Some(RegionKind::Client | RegionKind::Control(_))
        );
        if let Some(window) = self.window() {
            window.setMovable(!taken);
        }
    }

    /// A click in a drag area: AppKit moves the window, and a double click follows the system setting (zoom
    /// or minimize). Returns `true` if the click is taken.
    fn drag_window(&self, event: &NSEvent) -> bool {
        let data = &self.ivars().data;
        if !data.custom {
            return false;
        }
        if self.region_at(self.position(event)) != Some(RegionKind::Drag) {
            return false;
        }
        let Some(window) = self.window() else {
            return false;
        };
        if event.clickCount() == 2 {
            let action = NSUserDefaults::standardUserDefaults()
                .stringForKey(&NSString::from_str("AppleActionOnDoubleClick"))
                .map(|s| s.to_string());
            match action.as_deref() {
                Some("Minimize") => window.miniaturize(None),
                Some("None") => {}
                _ => window.zoom(None),
            }
        } else {
            window.performWindowDragWithEvent(event);
        }
        true
    }

    fn moved(&self, event: &NSEvent) {
        push(PlatformEvent::PointerMoved {
            window: self.id(),
            position: self.position(event),
        });
        pump();
    }

    fn button(&self, event: &NSEvent, button: MouseButton, pressed: bool) {
        push(PlatformEvent::PointerButton {
            window: self.id(),
            position: self.position(event),
            button,
            pressed,
            modifiers: modifiers_of(event),
        });
        pump();
    }
}

fn pixels(size: Size, scale: f32) -> (u32, u32) {
    (
        (size.width * scale).round() as u32,
        (size.height * scale).round() as u32,
    )
}

// --------------------------------------------------------------------------------------------- The window
// delegate

#[derive(Debug)]
struct DelegateIvars {
    data: Rc<WinData>,
}

define_class!(
    // SAFETY: NSPanel may be subclassed, and only what it answers changes; no `Drop`.
    /// The window of `WindowDesc::activates(false)`. `becomesKeyOnlyIfNeeded` is not enough: a view that
    /// takes keys, as Veka's, makes the panel the key window at the first click.
    #[unsafe(super(NSPanel, NSWindow, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "VekaPanel"]
    #[derive(Debug)]
    struct VekaPanel;

    impl VekaPanel {
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key_window(&self) -> bool {
            false
        }

        #[unsafe(method(canBecomeMainWindow))]
        fn can_become_main_window(&self) -> bool {
            false
        }
    }
);

impl VekaPanel {
    fn new(mtm: MainThreadMarker, rect: NSRect, style: NSWindowStyleMask) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        // SAFETY: the designated initializer of NSWindow, on the main thread.
        unsafe {
            msg_send![
                super(this),
                initWithContentRect: rect,
                styleMask: style | NSWindowStyleMask::NonactivatingPanel,
                backing: NSBackingStoreType::Buffered,
                defer: false,
            ]
        }
    }
}

define_class!(
    // SAFETY: NSObject has no requirement to be subclassed; no `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "VekaWindowDelegate"]
    #[ivars = DelegateIvars]
    #[derive(Debug)]
    struct WindowDelegate;

    unsafe impl NSObjectProtocol for WindowDelegate {}

    unsafe impl NSWindowDelegate for WindowDelegate {
        #[unsafe(method(windowShouldClose:))]
        fn window_should_close(&self, _sender: &NSWindow) -> bool {
            // The app decides to close.
            push(PlatformEvent::CloseRequested {
                window: self.ivars().data.id,
            });
            pump();
            false
        }

        #[unsafe(method(windowWillClose:))]
        fn window_will_close(&self, _notification: &NSNotification) {
            push(PlatformEvent::WindowClosed {
                window: self.ivars().data.id,
            });
            pump();
        }

        #[unsafe(method(windowDidResize:))]
        fn did_resize(&self, notification: &NSNotification) {
            self.place_buttons(notification);
            self.state_changed(notification);
        }

        #[unsafe(method(windowDidMove:))]
        fn did_move(&self, notification: &NSNotification) {
            let Some(window) = notification.object().and_then(|o| o.downcast::<NSWindow>().ok()) else {
                return;
            };
            push(PlatformEvent::WindowMoved {
                window: self.ivars().data.id,
                position: content_position(&window),
            });
            pump();
        }

        #[unsafe(method(windowDidBecomeKey:))]
        fn did_become_key(&self, notification: &NSNotification) {
            // The accent color sends no notice to the view: it is read again when the window comes back.
            refresh_appearance(MainThreadMarker::from(self));
            self.state_changed(notification);
        }

        #[unsafe(method(windowDidResignKey:))]
        fn did_resign_key(&self, notification: &NSNotification) {
            self.state_changed(notification);
        }

        #[unsafe(method(windowDidEnterFullScreen:))]
        fn did_enter_full_screen(&self, notification: &NSNotification) {
            self.state_changed(notification);
        }

        #[unsafe(method(windowDidExitFullScreen:))]
        fn did_exit_full_screen(&self, notification: &NSNotification) {
            self.place_buttons(notification);
            self.state_changed(notification);
        }
    }
);

/// Puts the close, minimize and zoom buttons at `at` (`WindowDesc::window_buttons`), in a title bar made
/// tall enough to center them. AppKit puts them back when the window is resized, leaves full screen or
/// changes appearance, so this runs again then. In full screen the system places them.
fn place_window_buttons(window: &NSWindow, at: Point) {
    if window.styleMask().contains(NSWindowStyleMask::FullScreen) {
        return;
    }
    let [Some(close), Some(mini), Some(zoom)] = [
        NSWindowButton::CloseButton,
        NSWindowButton::MiniaturizeButton,
        NSWindowButton::ZoomButton,
    ]
    .map(|b| window.standardWindowButton(b)) else {
        return;
    };
    // The buttons sit in the title bar view, itself in the title bar's container.
    // SAFETY: the window retains these views while we use them.
    let Some(container) = (unsafe { close.superview().and_then(|bar| bar.superview()) }) else {
        return;
    };
    let button = close.frame().size;
    let height = button.height + 2.0 * f64::from(at.y);
    let mut frame = container.frame();
    frame.size.height = height;
    frame.origin.y = window.frame().size.height - height;
    container.setFrame(frame);
    let step = mini.frame().origin.x - close.frame().origin.x;
    for (i, b) in [close, mini, zoom].into_iter().enumerate() {
        let x = f64::from(at.x) + i as f64 * step;
        b.setFrameOrigin(NSPoint::new(x, (height - button.height) / 2.0));
    }
}

/// The height of the main screen: AppKit counts up from its bottom, Veka down from its top.
fn screen_height(mtm: MainThreadMarker) -> f64 {
    NSScreen::screens(mtm)
        .firstObject()
        .map_or(0.0, |s| s.frame().size.height)
}

/// The screens of the computer, the main one first. Works before the app runs; empty off the main thread.
pub fn screens() -> Vec<Screen> {
    let Some(mtm) = MainThreadMarker::new() else {
        return Vec::new();
    };
    let height = screen_height(mtm);
    // From AppKit's coordinates, which count up from the bottom of the main screen.
    let rect = |r: NSRect| {
        Rect::new(
            r.origin.x as f32,
            (height - r.origin.y - r.size.height) as f32,
            r.size.width as f32,
            r.size.height as f32,
        )
    };
    NSScreen::screens(mtm)
        .to_vec()
        .iter()
        .enumerate()
        .map(|(i, s)| Screen {
            id: screen_number(s).unwrap_or(i as u32).to_string(),
            name: s.localizedName().to_string(),
            frame: rect(s.frame()),
            work_area: rect(s.visibleFrame()),
            scale: s.backingScaleFactor() as f32,
            // AppKit puts the screen of the menu bar first.
            primary: i == 0,
        })
        .collect()
}

/// The `CGDirectDisplayID` of a screen.
fn screen_number(screen: &NSScreen) -> Option<u32> {
    let description = screen.deviceDescription();
    let number = description.objectForKey(ns_string!("NSScreenNumber"))?;
    Some(number.downcast_ref::<NSNumber>()?.as_u32())
}

/// Where the content's top-left corner is, in points from the top-left of the main screen.
fn content_position(window: &NSWindow) -> Point {
    let content = window.contentRectForFrameRect(window.frame());
    let top = screen_height(MainThreadMarker::from(window)) - (content.origin.y + content.size.height);
    Point::new(content.origin.x as f32, top as f32)
}

/// The content rectangle, in AppKit's screen coordinates, of a frame in Veka's (see `content_position`).
fn appkit_rect(mtm: MainThreadMarker, frame: Rect) -> NSRect {
    let bottom = screen_height(mtm) - frame.max_y() as f64;
    NSRect::new(
        NSPoint::new(frame.x() as f64, bottom),
        NSSize::new(frame.width() as f64, frame.height() as f64),
    )
}

// `frameResizeCursorFromPosition:…` replaces the deprecated ones, from macOS 15 only.
#[allow(deprecated)]
fn system_cursor(cursor: Cursor) -> Retained<NSCursor> {
    match cursor {
        Cursor::Arrow => NSCursor::arrowCursor(),
        Cursor::Text => NSCursor::IBeamCursor(),
        Cursor::PointingHand => NSCursor::pointingHandCursor(),
        Cursor::ResizeHorizontal => NSCursor::resizeLeftRightCursor(),
        Cursor::ResizeVertical => NSCursor::resizeUpDownCursor(),
        // macOS has no four arrows: what moves freely is held by the hand.
        Cursor::OpenHand | Cursor::ResizeAll => NSCursor::openHandCursor(),
        Cursor::ClosedHand => NSCursor::closedHandCursor(),
        Cursor::NotAllowed => NSCursor::operationNotAllowedCursor(),
        Cursor::ResizeNwse => corner_cursor(NSCursorFrameResizePosition::BottomRight),
        Cursor::ResizeNesw => corner_cursor(NSCursorFrameResizePosition::BottomLeft),
        Cursor::Crosshair => NSCursor::crosshairCursor(),
    }
}

/// The diagonal arrows, public since macOS 15; a crosshair before.
fn corner_cursor(position: NSCursorFrameResizePosition) -> Retained<NSCursor> {
    let known = sel!(frameResizeCursorFromPosition:inDirections:);
    if NSCursor::class().metaclass().responds_to(known) {
        NSCursor::frameResizeCursorFromPosition_inDirections(position, NSCursorFrameResizeDirections::All)
    } else {
        NSCursor::crosshairCursor()
    }
}

fn window_info(window: &NSWindow) -> WindowInfo {
    WindowInfo {
        maximized: window.isZoomed(),
        fullscreen: window.styleMask().contains(NSWindowStyleMask::FullScreen),
        active: window.isKeyWindow(),
        resizable: window.styleMask().contains(NSWindowStyleMask::Resizable),
    }
}

impl WindowDelegate {
    fn new(mtm: MainThreadMarker, data: Rc<WinData>) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(DelegateIvars { data });
        // SAFETY: `init` of NSObject.
        unsafe { msg_send![super(this), init] }
    }

    fn place_buttons(&self, notification: &NSNotification) {
        let Some(at) = self.ivars().data.buttons else {
            return;
        };
        if let Some(window) = notification.object().and_then(|o| o.downcast::<NSWindow>().ok()) {
            place_window_buttons(&window, at);
        }
    }

    /// Sends the new state of the window if it changed.
    fn state_changed(&self, notification: &NSNotification) {
        let Some(object) = notification.object() else {
            return;
        };
        let Ok(window) = object.downcast::<NSWindow>() else {
            return;
        };
        let info = window_info(&window);
        let data = &self.ivars().data;
        if info.active != data.info.get().active {
            data.access.focus_changed(info.active);
        }
        if info != data.info.replace(info) {
            push(PlatformEvent::WindowStateChanged {
                window: data.id,
                info,
            });
            pump();
        }
    }
}

// --------------------------------------------------------------------------------------------- The app
// delegate

define_class!(
    // SAFETY: NSObject has no requirement to be subclassed; no `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "VekaAppDelegate"]
    struct AppDelegate;

    unsafe impl NSObjectProtocol for AppDelegate {}

    unsafe impl NSApplicationDelegate for AppDelegate {
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn did_finish_launching(&self, _notification: &NSNotification) {
            let mtm = MainThreadMarker::from(self);
            NSApplication::sharedApplication(mtm).activate();
            push(PlatformEvent::Resumed);
            pump();
            LAUNCHED.with(|l| l.set(true));
        }

        /// A double click on a document of the app in the Finder, or a link of the app's scheme (`veka://…`),
        /// both declared in the `Info.plist`, at launch as well as while the app runs.
        #[unsafe(method(application:openURLs:))]
        fn open_urls(&self, application: &NSApplication, urls: &NSArray<NSURL>) {
            // Already open: the app comes to the front, as at launch.
            application.activate();
            let paths: Vec<std::path::PathBuf> = (0..urls.count())
                .filter_map(|i| {
                    let url = urls.objectAtIndex(i);
                    // A file by its path, a link as it is.
                    if url.isFileURL() {
                        url.path()
                    } else {
                        url.absoluteString()
                    }
                })
                .map(|p| std::path::PathBuf::from(p.to_string()))
                .collect();
            if !paths.is_empty() {
                push(PlatformEvent::OpenFiles { paths });
                pump();
            }
        }

        /// ⌘Q, "Quit" in the Dock, log out: as on Windows, each window receives a request to close and the
        /// app decides; the loop stops when the last one is closed. So AppKit never ends the process itself
        /// (the renderers are destroyed cleanly).
        #[unsafe(method(applicationShouldTerminate:))]
        fn should_terminate(&self, _sender: &NSApplication) -> NSApplicationTerminateReply {
            request_close_all();
            NSApplicationTerminateReply::TerminateCancel
        }
    }

    impl AppDelegate {
        /// A line of the menu bar made from the app's menus (`set_menu_bar`): its tag is its id.
        #[unsafe(method(vekaMenuItem:))]
        fn menu_item(&self, sender: &NSMenuItem) {
            push(PlatformEvent::MenuCommand {
                id: sender.tag() as u32,
            });
            pump();
        }

        /// A line of the menu of the status item (`set_status_item`): its tag is its id.
        #[unsafe(method(vekaStatusItem:))]
        fn status_item(&self, sender: &NSMenuItem) {
            push(PlatformEvent::StatusItemCommand {
                id: sender.tag() as u32,
            });
            pump();
        }

        /// "Reduce motion", contrast… (Settings > Accessibility) or the accent color changed while the app
        /// runs.
        #[unsafe(method(vekaSystemSettingsChanged:))]
        fn system_settings_changed(&self, _notification: &NSNotification) {
            refresh_appearance(MainThreadMarker::from(self));
            pump();
        }

        /// A screen came, left or changed, or the Dock moved.
        #[unsafe(method(vekaScreensChanged:))]
        fn screens_changed(&self, _notification: &NSNotification) {
            refresh_screens();
            pump();
        }
    }
);

impl AppDelegate {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        // SAFETY: `init` of NSObject.
        let this: Retained<Self> = unsafe { msg_send![super(this), init] };
        let selector = sel!(vekaSystemSettingsChanged:);
        // SAFETY: the delegate responds to the selector; it lives until the end of `run`, where it is removed
        // from both centers (`stop_observing`).
        unsafe {
            NSWorkspace::sharedWorkspace()
                .notificationCenter()
                .addObserver_selector_name_object(
                    &this,
                    selector,
                    Some(NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification),
                    None,
                );
            NSNotificationCenter::defaultCenter().addObserver_selector_name_object(
                &this,
                selector,
                Some(NSSystemColorsDidChangeNotification),
                None,
            );
            NSNotificationCenter::defaultCenter().addObserver_selector_name_object(
                &this,
                sel!(vekaScreensChanged:),
                Some(NSApplicationDidChangeScreenParametersNotification),
                None,
            );
        }
        this
    }

    fn stop_observing(&self) {
        // SAFETY: removes the observer added in `new`.
        unsafe {
            NSWorkspace::sharedWorkspace()
                .notificationCenter()
                .removeObserver(self);
            NSNotificationCenter::defaultCenter().removeObserver(self);
        }
    }
}

/// Asks all the windows to close (see `applicationShouldTerminate:`).
fn request_close_all() {
    let ids: Vec<WindowId> = RUNNER.with(|r| {
        r.try_borrow()
            .ok()
            .and_then(|g| g.as_ref().map(|r| r.ctx.windows.keys().copied().collect()))
            .unwrap_or_default()
    });
    for window in ids {
        push(PlatformEvent::CloseRequested { window });
    }
    pump();
}

/// The name of the .app bundle if there is one, otherwise that of the executable.
fn app_name() -> String {
    NSRunningApplication::currentApplication()
        .localizedName()
        .unwrap_or_else(|| NSProcessInfo::processInfo().processName())
        .to_string()
}

/// The key equivalent of a shortcut, for `NSMenuItem`: its character and its modifiers.
fn key_equivalent(key: Key, modifiers: Modifiers) -> Option<(String, NSEventModifierFlags)> {
    let c: char = match key {
        Key::Character(c) => c,
        Key::Enter => '\r',
        Key::Tab => '\t',
        Key::Escape => '\u{1b}',
        Key::Backspace => '\u{8}',
        Key::Delete => '\u{F728}',
        Key::ArrowUp => '\u{F700}',
        Key::ArrowDown => '\u{F701}',
        Key::ArrowLeft => '\u{F702}',
        Key::ArrowRight => '\u{F703}',
        Key::Home => '\u{F729}',
        Key::End => '\u{F72B}',
        Key::PageUp => '\u{F72C}',
        Key::PageDown => '\u{F72D}',
        Key::F(n) if (1..=35).contains(&n) => char::from_u32(0xF704 + n as u32 - 1)?,
        _ => return None,
    };
    let mut mask = NSEventModifierFlags::empty();
    for (m, f) in [
        (Modifiers::META, NSEventModifierFlags::Command),
        (Modifiers::ALT, NSEventModifierFlags::Option),
        (Modifiers::CONTROL, NSEventModifierFlags::Control),
        (Modifiers::SHIFT, NSEventModifierFlags::Shift),
    ] {
        if modifiers.contains(m) {
            mask |= f;
        }
    }
    Some((c.to_string(), mask))
}

/// The selector of AppKit for a command it runs itself; `None`: the app runs it (`vekaMenuItem:`).
fn native_action(command: veka_platform::menu::StandardCommand) -> Option<Sel> {
    use veka_platform::menu::StandardCommand as S;
    Some(match command {
        S::About => sel!(orderFrontStandardAboutPanel:),
        S::Hide => sel!(hide:),
        S::HideOthers => sel!(hideOtherApplications:),
        S::ShowAll => sel!(unhideAllApplications:),
        S::Quit => sel!(terminate:),
        S::CloseWindow => sel!(performClose:),
        // `miniaturize:` and `zoom:`: the `perform…` ones press the buttons, hidden with `Chrome::Custom`.
        S::Minimize => sel!(miniaturize:),
        S::Zoom => sel!(zoom:),
        S::ToggleFullScreen => sel!(toggleFullScreen:),
        S::BringAllToFront => sel!(arrangeInFront:),
        _ => return None,
    })
}

/// Makes a line of a menu: its title, its action and its key equivalent.
type NewItem = dyn Fn(&str, Option<Sel>, &str) -> Retained<NSMenuItem>;

/// Puts `items` in `menu`; a chosen line sends `action` (with its id as tag) unless the system runs it.
pub(crate) fn fill_menu(
    mtm: MainThreadMarker,
    app: &NSApplication,
    menu: &NSMenu,
    items: &[veka_platform::menu::MenuItem],
    new_item: &NewItem,
    action: Sel,
) {
    use veka_platform::menu::{MenuItem, StandardCommand};
    // The lines say themselves whether they can be chosen.
    menu.setAutoenablesItems(false);
    for item in items {
        match item {
            MenuItem::Separator => menu.addItem(&NSMenuItem::separatorItem(mtm)),
            MenuItem::Header(title) => {
                let i = new_item(title, None, "");
                i.setEnabled(false);
                menu.addItem(&i);
            }
            MenuItem::Submenu {
                title,
                enabled,
                items,
            } => {
                let sub = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(title));
                fill_menu(mtm, app, &sub, items, new_item, action);
                let i = new_item(title, None, "");
                i.setSubmenu(Some(&sub));
                i.setEnabled(*enabled);
                menu.addItem(&i);
            }
            MenuItem::Action {
                id,
                title,
                shortcut,
                enabled,
                checked,
                standard,
            } => {
                if *standard == Some(StandardCommand::Services) {
                    let sub = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(title));
                    let i = new_item(title, None, "");
                    i.setSubmenu(Some(&sub));
                    app.setServicesMenu(Some(&sub));
                    menu.addItem(&i);
                    continue;
                }
                let action = standard.and_then(native_action).unwrap_or(action);
                let key = shortcut.and_then(|(k, m)| key_equivalent(k, m));
                let i = new_item(title, Some(action), key.as_ref().map_or("", |(k, _)| k));
                if let Some((_, mask)) = key {
                    i.setKeyEquivalentModifierMask(mask);
                }
                i.setTag(*id as isize);
                i.setEnabled(*enabled);
                if let Some(on) = checked {
                    i.setState(if *on {
                        objc2_app_kit::NSControlStateValueOn
                    } else {
                        objc2_app_kit::NSControlStateValueOff
                    });
                }
                menu.addItem(&i);
            }
        }
    }
}

/// The menu bar of the app, from its menus: replaces the one of `install_menu`.
fn set_menu_bar(mtm: MainThreadMarker, bar: &veka_platform::menu::MenuBar) {
    use veka_platform::menu::MenuRole;
    let app = NSApplication::sharedApplication(mtm);
    let new_item = move |title: &str, action: Option<Sel>, key: &str| {
        // SAFETY: designated initializer; the action goes to the responder chain (the app's delegate responds
        // to `vekaMenuItem:`).
        unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                &NSString::from_str(title),
                action,
                &NSString::from_str(key),
            )
        }
    };
    let main = NSMenu::new(mtm);
    for m in &bar.menus {
        let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(&m.title));
        fill_menu(mtm, &app, &menu, &m.items, &new_item, sel!(vekaMenuItem:));
        let top = new_item(&m.title, None, "");
        top.setSubmenu(Some(&menu));
        main.addItem(&top);
        match m.role {
            // macOS adds the list of the windows.
            MenuRole::Window => app.setWindowsMenu(Some(&menu)),
            // macOS adds its search field.
            MenuRole::Help => app.setHelpMenu(Some(&menu)),
            _ => {}
        }
    }
    app.setMainMenu(Some(&main));
}

/// The smallest app menu that macOS expects: without it, no ⌘Q, ⌘H or ⌘W.
fn install_menu(mtm: MainThreadMarker, app: &NSApplication) {
    let name = app_name();
    // The names macOS itself uses, in the two languages of the framework's catalog.
    let fr = crate::locale::read_locale().identifier.starts_with("fr");
    let tr = |en: &'static str, french: &'static str| if fr { french } else { en };
    let item = |title: &str, action: Option<objc2::runtime::Sel>, key: &str| {
        // SAFETY: designated initializer; the actions are standard methods of AppKit, sent to the responder
        // chain.
        unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                &NSString::from_str(title),
                action,
                &NSString::from_str(key),
            )
        }
    };
    let submenu = |title: &str, items: Vec<Retained<NSMenuItem>>| {
        let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(title));
        for i in &items {
            menu.addItem(i);
        }
        let top = item(title, None, "");
        top.setSubmenu(Some(&menu));
        (top, menu)
    };

    let hide_others = item(
        tr("Hide Others", "Masquer les autres"),
        Some(sel!(hideOtherApplications:)),
        "h",
    );
    hide_others.setKeyEquivalentModifierMask(NSEventModifierFlags::Command | NSEventModifierFlags::Option);
    let (app_item, _) = submenu(
        &name,
        vec![
            item(
                &format!("{} {name}", tr("Hide", "Masquer")),
                Some(sel!(hide:)),
                "h",
            ),
            hide_others,
            item(
                tr("Show All", "Tout afficher"),
                Some(sel!(unhideAllApplications:)),
                "",
            ),
            NSMenuItem::separatorItem(mtm),
            item(
                &format!("{} {name}", tr("Quit", "Quitter")),
                Some(sel!(terminate:)),
                "q",
            ),
        ],
    );
    let full_screen = item(
        tr("Full Screen", "Plein écran"),
        Some(sel!(toggleFullScreen:)),
        "f",
    );
    full_screen.setKeyEquivalentModifierMask(NSEventModifierFlags::Command | NSEventModifierFlags::Control);
    // `miniaturize:` and `zoom:` rather than `performMiniaturize:` / `performZoom:`: those simulate a click
    // on the buttons, which are hidden with `Chrome::Custom`.
    let (window_item, window_menu) = submenu(
        tr("Window", "Fenêtre"),
        vec![
            item(tr("Minimize", "Réduire"), Some(sel!(miniaturize:)), "m"),
            item("Zoom", Some(sel!(zoom:)), ""),
            full_screen,
            NSMenuItem::separatorItem(mtm),
            item(tr("Close", "Fermer"), Some(sel!(performClose:)), "w"),
        ],
    );
    let bar = NSMenu::new(mtm);
    bar.addItem(&app_item);
    bar.addItem(&window_item);
    app.setMainMenu(Some(&bar));
    app.setWindowsMenu(Some(&window_menu));
}

// --------------------------------------------------------------------------------------------- Window and
// context

/// An AppKit window opened by Veka.
#[derive(Debug)]
pub struct MacWindow {
    data: Rc<WinData>,
    window: Retained<NSWindow>,
    view: Retained<VekaView>,
    _delegate: Retained<WindowDelegate>,
}

impl MacWindow {
    pub fn ns_view(&self) -> &NSView {
        &self.view
    }

    /// The areas sent by [`PlatformWindow::set_regions`] (used by `Chrome::Custom`).
    pub fn regions(&self) -> Vec<WindowRegion> {
        self.data.regions.borrow().clone()
    }
}

impl HasWindowHandle for MacWindow {
    fn window_handle(&self) -> std::result::Result<WindowHandle<'_>, HandleError> {
        let view = NonNull::from(&*self.view).cast::<c_void>();
        // SAFETY: this `MacWindow` retains the view.
        Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::AppKit(AppKitWindowHandle::new(view))) })
    }
}

impl HasDisplayHandle for MacWindow {
    fn display_handle(&self) -> std::result::Result<DisplayHandle<'_>, HandleError> {
        Ok(DisplayHandle::appkit())
    }
}

impl PlatformWindow for MacWindow {
    fn id(&self) -> WindowId {
        self.data.id
    }

    fn size(&self) -> Size {
        self.data.size.get()
    }

    fn pixel_size(&self) -> (u32, u32) {
        pixels(self.data.size.get(), self.data.scale.get())
    }

    fn scale(&self) -> f32 {
        self.data.scale.get()
    }

    fn set_title(&self, title: &str) {
        self.window.setTitle(&NSString::from_str(title));
    }

    fn set_document(&self, edited: bool, path: Option<&std::path::Path>) {
        self.window.setDocumentEdited(edited);
        let file = path.map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        self.window.setRepresentedFilename(&NSString::from_str(&file));
    }

    fn request_redraw(&self) {
        self.view.request_frame();
    }

    fn redraw_requester(&self) -> Box<dyn Fn() + 'static> {
        let view = self.view.clone();
        Box::new(move || view.request_frame())
    }

    fn set_regions(&self, regions: &[WindowRegion]) {
        *self.data.regions.borrow_mut() = regions.to_vec();
    }

    fn set_ime_area(&self, area: Option<Rect>) {
        self.data.ime_area.set(area);
        if area.is_none() && !self.view.ivars().marked.borrow().is_empty() {
            self.view.ivars().marked.borrow_mut().clear();
            if let Some(cx) = self.view.inputContext() {
                cx.discardMarkedText();
            }
        } else if area.is_some()
            && let Some(cx) = self.view.inputContext()
        {
            cx.invalidateCharacterCoordinates();
        }
    }

    fn set_cursor(&self, cursor: Cursor) {
        self.view.show_cursor(cursor);
    }

    fn set_hit_area(&self, area: Option<&[Rect]>) {
        if !self.data.transparent {
            return;
        }
        *self.data.hit_area.borrow_mut() = area.map(<[Rect]>::to_vec);
        if area.is_some() {
            self.view.start_pointer_poll();
        }
    }

    fn set_color_scheme(&self, scheme: Option<ColorScheme>) {
        // `nil`: the window takes the app's appearance again (the system's). SAFETY: constants of AppKit,
        // read on the main thread.
        let name = unsafe {
            match scheme {
                Some(ColorScheme::Dark) => Some(NSAppearanceNameDarkAqua),
                Some(ColorScheme::Light) => Some(NSAppearanceNameAqua),
                None => None,
            }
        };
        let appearance = name.and_then(NSAppearance::appearanceNamed);
        self.window.setAppearance(appearance.as_deref());
        self.view.keep_buttons_in_place();
    }

    fn end_first_color(&self) {
        self.window
            .setBackgroundColor(Some(&NSColor::windowBackgroundColor()));
    }

    fn start_drag(&self, items: Vec<DragData>, operations: DropOperations) -> bool {
        self.view.start_drag(&items, operations)
    }

    fn position(&self) -> Option<Point> {
        Some(content_position(&self.window))
    }

    fn set_frame(&self, frame: Rect) {
        let content = appkit_rect(MainThreadMarker::from(&*self.window), frame);
        self.window
            .setFrame_display(self.window.frameRectForContentRect(content), true);
    }

    fn update_accessibility(&self, tree: &mut dyn FnMut() -> veka_platform::accesskit::TreeUpdate) {
        self.data.access.update(tree);
    }

    fn set_visible(&self, visible: bool) {
        if visible {
            self.perform(WindowAction::Activate);
        } else {
            self.window.orderOut(None);
        }
    }

    fn screen(&self) -> Option<String> {
        screen_number(&*self.window.screen()?).map(|n| n.to_string())
    }

    fn is_visible(&self) -> bool {
        self.window.isVisible()
    }

    fn info(&self) -> WindowInfo {
        window_info(&self.window)
    }

    fn perform(&self, action: WindowAction) {
        match action {
            WindowAction::Minimize => self.window.miniaturize(None),
            WindowAction::ToggleMaximize => self.window.zoom(None),
            WindowAction::Close => self.window.performClose(None),
            WindowAction::ToggleFullscreen => self.window.toggleFullScreen(None),
            WindowAction::Activate => {
                if self.window.isMiniaturized() {
                    self.window.deminiaturize(None);
                }
                show(&self.window, self.data.activates);
            }
        }
    }
}

/// The app is handling a click or a key: it may come in front. A timer or another thread may not take the
/// keyboard from the app in use.
fn user_just_acted(app: &NSApplication) -> bool {
    app.currentEvent().is_some_and(|e| {
        let acts = matches!(
            e.r#type(),
            NSEventType::LeftMouseDown
                | NSEventType::LeftMouseUp
                | NSEventType::RightMouseDown
                | NSEventType::RightMouseUp
                | NSEventType::OtherMouseDown
                | NSEventType::OtherMouseUp
                | NSEventType::KeyDown
        );
        // `currentEvent` stays the last one between two events.
        acts && NSProcessInfo::processInfo().systemUptime() - e.timestamp() < 1.0
    })
}

/// Shows the window in front of those of its level, with the keyboard or without taking it.
fn show(window: &NSWindow, activates: bool) {
    if activates {
        window.makeKeyAndOrderFront(None);
        // Asked from a window that left another app in front (a dock): the app comes with its window. At
        // launch, the system decides (`open -g` keeps the app behind).
        let app = NSApplication::sharedApplication(MainThreadMarker::from(window));
        if LAUNCHED.with(Cell::get) && !app.isActive() {
            if user_just_acted(&app) {
                // `activate` alone may be refused while another app is in front, and the window would come
                // without the keyboard.
                #[allow(deprecated)]
                app.activateIgnoringOtherApps(true);
            } else {
                app.activate();
            }
            window.orderFrontRegardless();
        }
    } else {
        window.orderFrontRegardless();
    }
}

/// A transparent bar for `Hidden`, the traffic lights hidden too for `Custom`.
fn decorate(window: &NSWindow, chrome: Chrome) {
    let Chrome::Custom {
        transparent, shadow, ..
    } = chrome
    else {
        if chrome == Chrome::Hidden {
            window.setTitlebarAppearsTransparent(true);
            window.setTitleVisibility(NSWindowTitleVisibility::Hidden);
        }
        return;
    };
    window.setTitlebarAppearsTransparent(true);
    window.setTitleVisibility(NSWindowTitleVisibility::Hidden);
    for b in [
        NSWindowButton::CloseButton,
        NSWindowButton::MiniaturizeButton,
        NSWindowButton::ZoomButton,
    ] {
        if let Some(button) = window.standardWindowButton(b) {
            button.setHidden(true);
        }
    }
    window.setHasShadow(shadow);
    if transparent {
        window.setOpaque(false);
        window.setBackgroundColor(Some(&NSColor::clearColor()));
    }
}

struct Ctx {
    mtm: MainThreadMarker,
    windows: HashMap<WindowId, MacWindow>,
    next_id: u64,
    start: std::time::Instant,
    /// The monitor of `watch_presses`.
    presses: Option<Retained<AnyObject>>,
}

impl PlatformContext for Ctx {
    fn screens(&self) -> Vec<Screen> {
        screens()
    }

    fn watch_presses(&mut self, watch: bool) {
        if !watch {
            if let Some(monitor) = self.presses.take() {
                // SAFETY: the object `addGlobalMonitorForEventsMatchingMask` gave, removed once.
                unsafe { NSEvent::removeMonitor(&monitor) };
            }
        } else if self.presses.is_none() {
            // Only the events sent to the other apps come here. The mouse needs no permission.
            let mask = NSEventMask::LeftMouseDown | NSEventMask::RightMouseDown | NSEventMask::OtherMouseDown;
            let handler = block2::RcBlock::new(|_: std::ptr::NonNull<NSEvent>| {
                push_and_pump(PlatformEvent::PressedElsewhere);
            });
            self.presses = NSEvent::addGlobalMonitorForEventsMatchingMask_handler(mask, &handler);
        }
    }

    fn create_window(&mut self, desc: WindowDesc) -> Result<WindowId> {
        let mtm = self.mtm;
        let id = WindowId(self.next_id);
        self.next_id += 1;

        let mut style =
            NSWindowStyleMask::Titled | NSWindowStyleMask::Closable | NSWindowStyleMask::Miniaturizable;
        if desc.resizable {
            style |= NSWindowStyleMask::Resizable;
        }
        // The window stays "titled" to keep the system's edges, shadow, corners and full screen; the content
        // simply goes under the bar.
        let custom = desc.chrome != Chrome::System;
        if custom {
            style |= NSWindowStyleMask::FullSizeContentView;
        }
        let rect = NSRect::new(
            NSPoint::new(0.0, 0.0),
            NSSize::new(desc.size.width as f64, desc.size.height as f64),
        );
        // SAFETY: designated initializer of NSWindow, on the main thread.
        let window = unsafe {
            if desc.activates {
                NSWindow::initWithContentRect_styleMask_backing_defer(
                    NSWindow::alloc(mtm),
                    rect,
                    style,
                    NSBackingStoreType::Buffered,
                    false,
                )
            } else {
                // Only a panel can take clicks while another app keeps the keyboard.
                let panel = VekaPanel::new(mtm, rect, style);
                panel.setHidesOnDeactivate(false);
                Retained::into_super(Retained::into_super(panel))
            }
        };
        match desc.level {
            // Behind every ordinary window, over the icons of the desktop, where it still takes clicks.
            WindowLevel::Desktop => window.setLevel(NSNormalWindowLevel - 1),
            WindowLevel::Normal => window.setLevel(NSNormalWindowLevel),
            WindowLevel::Floating => window.setLevel(NSFloatingWindowLevel),
        }
        if !desc.in_task_switcher {
            window.setCollectionBehavior(
                NSWindowCollectionBehavior::Transient | NSWindowCollectionBehavior::IgnoresCycle,
            );
            window.setExcludedFromWindowsMenu(true);
        }
        // SAFETY: `MacWindow` retains the window; AppKit must not free it on closing.
        unsafe { window.setReleasedWhenClosed(false) };
        window.setTitle(&NSString::from_str(&desc.title));
        window.setAcceptsMouseMovedEvents(true);
        if let Some(min) = desc.min_size {
            window.setContentMinSize(NSSize::new(min.width as f64, min.height as f64));
        }
        decorate(&window, desc.chrome);
        if let Some(c) = desc.first_color {
            window.setBackgroundColor(Some(&NSColor::colorWithSRGBRed_green_blue_alpha(
                c.r.into(),
                c.g.into(),
                c.b.into(),
                1.0,
            )));
        }
        // A window owned by another one (a floating panel) stays a window of its own: never a tab of its
        // owner, which macOS does by default when « prefer tabs » is on.
        if desc.owner.is_some() {
            window.setTabbingMode(NSWindowTabbingMode::Disallowed);
        }

        let data = Rc::new(WinData {
            id,
            scale: Cell::new(window.backingScaleFactor() as f32),
            size: Cell::new(desc.size),
            regions: RefCell::new(Vec::new()),
            custom,
            info: Cell::new(window_info(&window)),
            hit_area: RefCell::new(None),
            ime_area: Cell::new(None),
            drag_operations: Cell::new(DropOperations::NONE),
            transparent: desc.chrome.is_transparent(),
            buttons: desc.window_buttons,
            activates: desc.activates,
            access: Default::default(),
            passes: Cell::new(false),
            cursor: Cell::new(Cursor::Arrow),
            page_shortcuts: RefCell::new(Vec::new()),
        });
        let view = VekaView::new(mtm, data.clone(), rect);
        // VoiceOver: before the view is shown or focused.
        let requester = view.clone();
        // SAFETY: the view is alive.
        unsafe {
            data.access.install(
                Retained::as_ptr(&view) as *mut std::ffi::c_void,
                id,
                Box::new(move || requester.request_frame()),
            );
        }
        crate::vibrancy::set_content(&window, &view, desc.backdrop);
        let delegate = WindowDelegate::new(mtm, data.clone());
        window.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        match desc.position {
            Some(p) => {
                let content = appkit_rect(mtm, Rect::new(p.x, p.y, desc.size.width, desc.size.height));
                window.setFrameOrigin(window.frameRectForContentRect(content).origin);
            }
            None => window.center(),
        }
        if desc.maximized && !window.isZoomed() {
            window.zoom(None);
        }
        // The view receives the keys.
        window.makeFirstResponder(Some(&view));
        if desc.visible {
            show(&window, desc.activates);
        }
        // Once shown: AppKit lays the title bar out again then.
        if let Some(at) = desc.window_buttons {
            place_window_buttons(&window, at);
        }

        self.windows.insert(
            id,
            MacWindow {
                data,
                window,
                view,
                _delegate: delegate,
            },
        );
        Ok(id)
    }

    fn window(&self, id: WindowId) -> &dyn PlatformWindow {
        self.windows.get(&id).expect("unknown window")
    }

    fn close_window(&mut self, id: WindowId) {
        if let Some(w) = self.windows.remove(&id) {
            w.view.invalidate_link();
            w.window.setDelegate(None);
            w.window.close();
        }
    }

    fn now(&self) -> Instant {
        Instant::from_nanos(self.start.elapsed().as_nanos() as u64)
    }

    fn appearance(&self) -> Appearance {
        APPEARANCE.with(|a| a.get())
    }

    fn locale(&self) -> Option<veka_platform::LocaleInfo> {
        Some(crate::locale::read_locale())
    }

    fn post_event(&mut self, event: PlatformEvent) {
        // The loop that gave the event being handled takes it next.
        push(event);
    }

    fn set_drop_operation(&mut self, operation: Option<DropOperation>) {
        DROP_ANSWER.with(|a| a.set(operation));
    }

    fn has_menu_bar(&self) -> bool {
        true
    }

    fn set_menu_bar(&mut self, bar: &veka_platform::menu::MenuBar) {
        set_menu_bar(self.mtm, bar);
    }

    fn set_status_item(&mut self, item: Option<&veka_platform::StatusItem>) {
        crate::status::set_status_item(self.mtm, item);
    }

    fn set_activation_policy(&mut self, policy: veka_platform::ActivationPolicy) {
        let app = NSApplication::sharedApplication(self.mtm);
        app.setActivationPolicy(match policy {
            veka_platform::ActivationPolicy::Regular => NSApplicationActivationPolicy::Regular,
            veka_platform::ActivationPolicy::Accessory => NSApplicationActivationPolicy::Accessory,
        });
    }

    fn request_notification_authorization(&mut self, _app_id: &str) -> bool {
        crate::notify::request_authorization()
    }

    fn post_notification(&mut self, _app_id: &str, notification: &veka_platform::Notification) -> bool {
        crate::notify::post(notification)
    }

    fn app_name(&self) -> Option<String> {
        Some(app_name())
    }

    fn waker(&self) -> Option<veka_platform::Waker> {
        // SAFETY: the main queue exists for the whole life of the process; `wake_on_main` does not use the
        // context.
        Some(std::sync::Arc::new(|| unsafe {
            dispatch_async_f(&raw const _dispatch_main_q, std::ptr::null_mut(), wake_on_main);
        }))
    }

    fn exit(&mut self) {
        let app = NSApplication::sharedApplication(self.mtm);
        app.stop(None);
        // `stop` acts only after the next event: an empty one is posted.
        let event = NSEvent::otherEventWithType_location_modifierFlags_timestamp_windowNumber_context_subtype_data1_data2(
            NSEventType::ApplicationDefined,
            NSPoint::new(0.0, 0.0),
            NSEventModifierFlags::empty(),
            0.0,
            0,
            None,
            0,
            0,
            0,
        );
        if let Some(event) = event {
            app.postEvent_atStart(&event, false);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Boucle

struct Runner {
    app: Box<dyn PlatformApp>,
    ctx: Ctx,
}

thread_local! {
    static RUNNER: RefCell<Option<Runner>> = const { RefCell::new(None) };
    static QUEUE: RefCell<VecDeque<PlatformEvent>> = const { RefCell::new(VecDeque::new()) };
    /// The windows of the launch are open.
    static LAUNCHED: Cell<bool> = const { Cell::new(false) };
    static APPEARANCE: Cell<Appearance> = Cell::new(Appearance::default());
    /// The screens last given to the app by an event.
    static SCREENS: RefCell<Vec<Screen>> = const { RefCell::new(Vec::new()) };
}

/// The app's light or dark mode (that of the Settings, unless the app forces it) and the system's accent
/// color.
fn read_appearance(mtm: MainThreadMarker) -> Appearance {
    let name = NSApplication::sharedApplication(mtm).effectiveAppearance().name();
    // `DarkAqua`, `VibrantDark`, `AccessibilityHighContrastDarkAqua`…
    let scheme = if name.to_string().contains("Dark") {
        ColorScheme::Dark
    } else {
        ColorScheme::Light
    };
    let accent = NSColor::controlAccentColor()
        .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
        .map(|c| {
            Color::rgb(
                c.redComponent() as f32,
                c.greenComponent() as f32,
                c.blueComponent() as f32,
            )
        });
    let workspace = NSWorkspace::sharedWorkspace();
    let reduce_motion = workspace.accessibilityDisplayShouldReduceMotion();
    let reduce_transparency = workspace.accessibilityDisplayShouldReduceTransparency();
    Appearance {
        scheme,
        accent,
        reduce_motion,
        reduce_transparency,
        increase_contrast: workspace.accessibilityDisplayShouldIncreaseContrast(),
        differentiate_without_color: workspace.accessibilityDisplayShouldDifferentiateWithoutColor(),
    }
}

/// Reads the appearance again; tells the app if it changed.
fn refresh_appearance(mtm: MainThreadMarker) {
    let now = read_appearance(mtm);
    if APPEARANCE.with(|a| a.replace(now)) != now {
        push(PlatformEvent::AppearanceChanged { appearance: now });
    }
}

/// Tells the app the screens, if they changed.
fn refresh_screens() {
    let now = screens();
    if SCREENS.with(|s| s.replace(now.clone())) != now {
        push(PlatformEvent::ScreensChanged { screens: now });
    }
}

fn drag_operations(mask: NSDragOperation) -> DropOperations {
    [
        (NSDragOperation::Copy, DropOperation::Copy),
        (NSDragOperation::Move, DropOperation::Move),
        (NSDragOperation::Generic, DropOperation::Move),
        (NSDragOperation::Link, DropOperation::Link),
    ]
    .into_iter()
    .filter(|(m, _)| mask.contains(*m))
    .map(|(_, o)| o)
    .collect()
}

fn drag_mask(operations: DropOperations) -> NSDragOperation {
    operations.iter().fold(NSDragOperation::None, |m, o| {
        m | match o {
            DropOperation::Copy => NSDragOperation::Copy,
            // `Generic`: what macOS leaves of the mask with ⌘ held, which asks for a move.
            DropOperation::Move => NSDragOperation::Move | NSDragOperation::Generic,
            DropOperation::Link => NSDragOperation::Link,
        }
    })
}

/// macOS keeps in `mask` only what the keys held ask for.
fn drop_offer(mask: NSDragOperation) -> DropOffer {
    let allowed = drag_operations(mask);
    let held = modifiers_from(NSEvent::modifierFlags_class());
    DropOffer {
        allowed,
        requested: DropOperation::requested(held),
    }
}

/// The files, or else the text, of a drag from another app.
fn drag_items(pb: &NSPasteboard) -> Vec<DragData> {
    let mut out = Vec::new();
    for item in pb.pasteboardItems().map(|a| a.to_vec()).unwrap_or_default() {
        // SAFETY: AppKit's pasteboard type, a constant string.
        let url = item.stringForType(unsafe { NSPasteboardTypeFileURL });
        if let Some(path) = url.and_then(|u| NSURL::URLWithString(&u)).and_then(|u| u.path()) {
            out.push(DragData::File(path.to_string().into()));
        }
    }
    if out.is_empty()
        && let Some(text) = pb.stringForType(unsafe { NSPasteboardTypeString })
    {
        out.push(DragData::Text(text.to_string()));
    }
    out
}

thread_local! {
    /// What the app answered to the last `DragOver` or `Dropped`.
    static DROP_ANSWER: Cell<Option<DropOperation>> = const { Cell::new(None) };
}

fn push(event: PlatformEvent) {
    QUEUE.with(|q| q.borrow_mut().push_back(event));
}

/// Gives `event` to the app now (unless it is handling another one: then right after).
pub(crate) fn push_and_pump(event: PlatformEvent) {
    push(event);
    pump();
}

/// Gives `event` to the app at the next turn of the run loop: for a caller AppKit or a library is still
/// inside, which the app must not reenter. An action of a screen reader can open a modal panel, and
/// AccessKit holds its tree borrowed while it asks for it.
///
/// A run loop timer and not the main dispatch queue: that queue runs no other block while one is running,
/// so a modal panel opened from it would stop the frames and wake ups sent through it.
pub(crate) fn push_later(event: PlatformEvent) {
    push(event);
    // SAFETY: the main run loop and the common modes always exist; the loop retains the timer, which
    // fires once, and `pump_on_timer` reads none of its arguments.
    unsafe {
        let timer = CFRunLoopTimerCreate(
            std::ptr::null(),
            CFAbsoluteTimeGetCurrent(),
            0.0,
            0,
            0,
            pump_on_timer,
            std::ptr::null_mut(),
        );
        CFRunLoopAddTimer(CFRunLoopGetMain(), timer, kCFRunLoopCommonModes);
        CFRelease(timer);
    }
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    static kCFRunLoopCommonModes: *const std::ffi::c_void;
    fn CFAbsoluteTimeGetCurrent() -> f64;
    fn CFRunLoopGetMain() -> *const std::ffi::c_void;
    fn CFRunLoopTimerCreate(
        allocator: *const std::ffi::c_void,
        fire_date: f64,
        interval: f64,
        flags: usize,
        order: isize,
        callout: extern "C" fn(*const std::ffi::c_void, *mut std::ffi::c_void),
        context: *mut std::ffi::c_void,
    ) -> *const std::ffi::c_void;
    fn CFRunLoopAddTimer(
        run_loop: *const std::ffi::c_void,
        timer: *const std::ffi::c_void,
        mode: *const std::ffi::c_void,
    );
    fn CFRelease(object: *const std::ffi::c_void);
}

extern "C" fn pump_on_timer(_: *const std::ffi::c_void, _: *mut std::ffi::c_void) {
    pump();
}

/// Gives the waiting events to the app, unless it is already handling one.
fn pump() {
    RUNNER.with(|runner| {
        let Ok(mut guard) = runner.try_borrow_mut() else {
            return;
        };
        let Some(runner) = guard.as_mut() else { return };
        while let Some(event) = QUEUE.with(|q| q.borrow_mut().pop_front()) {
            runner.app.event(&mut runner.ctx, event);
        }
    });
}

/// libdispatch (in libSystem): the main queue runs in AppKit's loop.
#[repr(C)]
struct DispatchQueue {
    _private: [u8; 0],
}

unsafe extern "C" {
    static _dispatch_main_q: DispatchQueue;
    fn dispatch_async_f(
        queue: *const DispatchQueue,
        context: *mut std::ffi::c_void,
        work: extern "C" fn(*mut std::ffi::c_void),
    );
}

unsafe extern "C" {
    static NSRunLoopCommonModes: &'static NSString;
}

extern "C" fn needs_display_on_main(view: *mut std::ffi::c_void) {
    // SAFETY: `view` comes from `Retained::into_raw` in `request_frame`.
    let view = unsafe { Retained::from_raw(view.cast::<VekaView>()) }.expect("view");
    view.setNeedsDisplay(true);
}

extern "C" fn wake_on_main(_: *mut std::ffi::c_void) {
    push(PlatformEvent::Wake);
    pump();
}

impl Platform for MacPlatform {
    fn run(self, app: Box<dyn PlatformApp>) -> Result<()> {
        let mtm = MainThreadMarker::new()
            .ok_or_else(|| PlatformError::Os("AppKit must run on the main thread".into()))?;
        let ns_app = NSApplication::sharedApplication(mtm);
        ns_app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
        let delegate = AppDelegate::new(mtm);
        ns_app.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        install_menu(mtm, &ns_app);

        let ctx = Ctx {
            mtm,
            windows: HashMap::new(),
            next_id: 1,
            start: std::time::Instant::now(),
            presses: None,
        };
        APPEARANCE.with(|a| a.set(read_appearance(mtm)));
        RUNNER.with(|r| *r.borrow_mut() = Some(Runner { app, ctx }));
        ns_app.run();

        // The end: the app first (its renderers use the views), then the windows.
        let runner = RUNNER.with(|r| r.borrow_mut().take());
        if let Some(Runner { app, mut ctx }) = runner {
            drop(app);
            let ids: Vec<WindowId> = ctx.windows.keys().copied().collect();
            for id in ids {
                ctx.close_window(id);
            }
        }
        QUEUE.with(|q| q.borrow_mut().clear());
        delegate.stop_observing();
        ns_app.setDelegate(None);
        Ok(())
    }
}

#[cfg(test)]
mod delegate_tests {
    use super::*;
    use objc2::ClassType;

    /// A notification sent to an object without its method ends in an exception, which the compiler does not see.
    #[test]
    fn the_app_delegate_answers_what_it_observes() {
        for selector in [sel!(vekaSystemSettingsChanged:), sel!(vekaScreensChanged:)] {
            assert!(
                AppDelegate::class().instance_method(selector).is_some(),
                "{selector:?}"
            );
        }
    }
}

/// The view of Veka behind the `NSView` of a window handle.
///
/// # Safety
///
/// `view` is the live view of an open window.
unsafe fn veka_view(view: *mut c_void) -> Option<Retained<VekaView>> {
    // SAFETY: guaranteed by the caller.
    let view = unsafe { Retained::retain(view.cast::<NSView>()) }?;
    view.downcast::<VekaView>().ok()
}

/// Makes room for web pages under the drawing of a window: the view that holds Veka's own, where they go
/// below it. Its coordinates are those of the window, in points.
///
/// # Safety
///
/// `view` is the live view of an open window.
pub unsafe fn pages_view(view: *mut c_void) -> Option<Retained<NSView>> {
    // SAFETY: guaranteed by the caller.
    let veka = unsafe { veka_view(view) }?;
    crate::vibrancy::pages_view(&veka)
}

/// Whether the presses and the wheel go through the view of Veka, to the web page under it.
///
/// # Safety
///
/// `view` is the live view of an open window.
pub unsafe fn let_pointer_through(view: *mut c_void, through: bool) {
    // SAFETY: guaranteed by the caller.
    if let Some(veka) = unsafe { veka_view(view) } {
        if veka.ivars().data.passes.replace(through) == through {
            return;
        }
        if !through {
            // The page left its own cursor.
            veka.refresh_cursor();
        } else if let Some(window) = veka.window() {
            window.invalidateCursorRectsForView(&veka);
        }
    }
}

/// The keys the app answers while a web page has the keyboard.
///
/// # Safety
///
/// `view` is the live view of an open window.
pub unsafe fn set_page_shortcuts(view: *mut c_void, shortcuts: Vec<(Key, Modifiers)>) {
    // SAFETY: guaranteed by the caller.
    if let Some(veka) = unsafe { veka_view(view) } {
        *veka.ivars().data.page_shortcuts.borrow_mut() = shortcuts;
    }
}
