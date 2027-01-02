//! Matériau du système derrière le contenu (`SystemBackdrop`) : une `NSVisualEffectView` sous la vue de
//! Veka, qui se dessine par-dessus sur un fond transparent.

use objc2::rc::Retained;
use objc2::runtime::{NSObject, NSObjectProtocol};
use objc2::{MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSAutoresizingMaskOptions, NSColor, NSResponder, NSView, NSVisualEffectBlendingMode,
    NSVisualEffectMaterial, NSVisualEffectState, NSVisualEffectView, NSWindow,
};
use veka_platform::SystemBackdrop;

/// Pose `view` comme contenu de `window`, au-dessus du matériau demandé s'il y en a un.
pub(crate) fn set_content(window: &NSWindow, view: &NSView, backdrop: SystemBackdrop) {
    let material = match backdrop {
        SystemBackdrop::Mica => NSVisualEffectMaterial::UnderWindowBackground,
        SystemBackdrop::MicaAlt => NSVisualEffectMaterial::Sidebar,
        SystemBackdrop::Acrylic => NSVisualEffectMaterial::HUDWindow,
        _ => {
            window.setContentView(Some(view));
            return;
        }
    };
    let effect = NSVisualEffectView::initWithFrame(NSVisualEffectView::alloc(view.mtm()), view.frame());
    effect.setMaterial(material);
    effect.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
    // Le matériau garde son aspect quand la fenêtre n'est pas au premier plan.
    effect.setState(NSVisualEffectState::Active);
    view.setAutoresizingMask(
        NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable,
    );
    effect.addSubview(view);
    window.setOpaque(false);
    window.setBackgroundColor(Some(&NSColor::clearColor()));
    window.setContentView(Some(&effect));
    // La vue de Veka reçoit le clavier.
    window.makeFirstResponder(Some(view));
}

define_class!(
    // SAFETY: NSView asks nothing of its subclasses; no `Drop`.
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "VekaPagesView"]
    struct PagesView;

    impl PagesView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }
    }

    unsafe impl NSObjectProtocol for PagesView {}
);

/// The view that holds `veka` and the web pages under it, made the first time.
pub(crate) fn pages_view(veka: &NSView) -> Option<Retained<NSView>> {
    let window = veka.window()?;
    // SAFETY: the views of a live window.
    let around = unsafe { veka.superview() }?;
    if around.downcast_ref::<PagesView>().is_some() {
        return Some(around);
    }
    let frame = veka.frame();
    let this = PagesView::alloc(veka.mtm()).set_ivars(());
    // SAFETY: the designated initializer of NSView.
    let pages: Retained<PagesView> = unsafe { msg_send![super(this), initWithFrame: frame] };
    let pages = Retained::into_super(pages);
    pages.setWantsLayer(true);
    let fill = NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable;
    let is_content = window.contentView().is_some_and(|c| std::ptr::eq(&*c, veka));
    if is_content {
        window.setContentView(Some(&pages));
    } else {
        // Over a material of the system.
        pages.setAutoresizingMask(fill);
        around.replaceSubview_with(veka, &pages);
    }
    veka.setAutoresizingMask(fill);
    pages.addSubview(veka);
    veka.setFrame(pages.bounds());
    window.makeFirstResponder(Some(veka));
    Some(pages)
}
