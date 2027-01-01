//! Drag and drop with the other apps: an OLE `IDropTarget` on each window takes drags of text and files
//! (Explorer, an editor), and `DoDragDrop` carries a drag out of the window.

use std::cell::{Cell, RefCell};
use std::mem::ManuallyDrop;
use std::path::PathBuf;
use std::rc::Rc;

use veka_platform::{
    DragData, DropOffer, DropOperation, DropOperations, Modifiers, PlatformEvent, Point, WindowId,
};
use windows::Win32::Foundation::{
    DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, GlobalFree, HGLOBAL, HWND, POINTL, S_OK,
};
use windows::Win32::System::Com::{
    DVASPECT_CONTENT, FORMATETC, IDataObject, STGMEDIUM, STGMEDIUM_0, TYMED_HGLOBAL,
};
use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
use windows::Win32::System::Memory::{
    GMEM_MOVEABLE, GMEM_ZEROINIT, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows::Win32::System::Ole::{
    CF_HDROP, CF_UNICODETEXT, CLIPBOARD_FORMAT, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK,
    DROPEFFECT_MOVE, DROPEFFECT_NONE, DoDragDrop, IDropSource, IDropSource_Impl, IDropTarget,
    IDropTarget_Impl, RegisterDragDrop, ReleaseStgMedium,
};
use windows::Win32::System::SystemServices::{MK_CONTROL, MK_LBUTTON, MK_SHIFT, MODIFIERKEYS_FLAGS};
use windows::Win32::UI::Shell::{
    CFSTR_LOGICALPERFORMEDDROPEFFECT, CFSTR_PERFORMEDDROPEFFECT, DROPFILES, DragQueryFileW, HDROP,
    SHCreateDataObject,
};
use windows::core::{BOOL, HRESULT, PCWSTR, Ref, implement};

/// Alt in the key state of a drag.
const MK_ALT: u32 = 0x20;

/// A drag asked for: from which window, what, and what a drop can do with it.
type Request = (isize, Vec<DragData>, DropOperations);

thread_local! {
    /// What the app answered to the last `DragOver` or `Dropped`.
    static ANSWER: Cell<Option<DropOperation>> = const { Cell::new(None) };
    /// A drag to carry out of a window, once the event in progress is over.
    static PENDING: RefCell<Option<Request>> = const { RefCell::new(None) };
}

/// What a drop would do over the window (`None`: the app does not take the drag).
pub(crate) fn set_answer(operation: Option<DropOperation>) {
    ANSWER.with(|a| a.set(operation));
}

fn effect_of(o: DropOperation) -> DROPEFFECT {
    match o {
        DropOperation::Copy => DROPEFFECT_COPY,
        DropOperation::Move => DROPEFFECT_MOVE,
        DropOperation::Link => DROPEFFECT_LINK,
    }
}

fn effects(ops: DropOperations) -> DROPEFFECT {
    ops.iter()
        .fold(DROPEFFECT_NONE, |e, o| DROPEFFECT(e.0 | effect_of(o).0))
}

fn operations(e: DROPEFFECT) -> DropOperations {
    DropOperation::ALL
        .into_iter()
        .filter(|o| e.0 & effect_of(*o).0 != 0)
        .collect()
}

/// What the source allows (`effect`, as OLE gives it) and what the keys ask for.
fn offer(keys: MODIFIERKEYS_FLAGS, effect: *const DROPEFFECT) -> DropOffer {
    let mut m = Modifiers::NONE;
    for (bit, key) in [
        (MK_SHIFT.0, Modifiers::SHIFT),
        (MK_CONTROL.0, Modifiers::CONTROL),
        (MK_ALT, Modifiers::ALT),
    ] {
        if keys.0 & bit != 0 {
            m |= key;
        }
    }
    DropOffer {
        // SAFETY: OLE gives a valid pointer, or none.
        allowed: unsafe { effect.as_ref() }.map_or(DropOperation::Copy.into(), |e| operations(*e)),
        requested: DropOperation::requested(m),
    }
}

/// Screen pixels to points in the window.
pub(crate) type ToClient = Rc<dyn Fn(POINTL) -> Point>;

#[implement(IDropTarget)]
struct DropTarget {
    window: WindowId,
    to_client: ToClient,
    /// The items of the drag over the window.
    items: RefCell<Vec<DragData>>,
}

impl DropTarget {
    /// Gives the event to the app. Returns what it chose.
    fn send(&self, event: PlatformEvent) -> Option<DropOperation> {
        set_answer(None);
        crate::win::push(event);
        crate::win::pump();
        ANSWER.with(|a| a.get())
    }

    fn over(&self, keys: MODIFIERKEYS_FLAGS, pt: &POINTL, effect: *mut DROPEFFECT) {
        let items = self.items.borrow().clone();
        let chosen = self.send(PlatformEvent::DragOver {
            window: self.window,
            position: (self.to_client)(*pt),
            items,
            offer: offer(keys, effect),
        });
        answer(effect, chosen.map_or(DROPEFFECT_NONE, effect_of));
    }
}

fn answer(effect: *mut DROPEFFECT, value: DROPEFFECT) {
    if !effect.is_null() {
        // SAFETY: OLE gives a valid pointer for the answer.
        unsafe { *effect = value };
    }
}

impl IDropTarget_Impl for DropTarget_Impl {
    fn DragEnter(
        &self,
        data: Ref<IDataObject>,
        keys: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        *self.items.borrow_mut() = data.as_ref().map(read).unwrap_or_default();
        self.over(keys, pt, effect);
        Ok(())
    }

    fn DragOver(
        &self,
        keys: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        self.over(keys, pt, effect);
        Ok(())
    }

    fn DragLeave(&self) -> windows::core::Result<()> {
        self.items.borrow_mut().clear();
        self.send(PlatformEvent::DragLeft { window: self.window });
        Ok(())
    }

    fn Drop(
        &self,
        data: Ref<IDataObject>,
        keys: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        let items = data.as_ref().map(read).unwrap_or_default();
        let files = items.iter().any(|i| matches!(i, DragData::File(_)));
        self.items.borrow_mut().clear();
        let chosen = self.send(PlatformEvent::Dropped {
            window: self.window,
            position: (self.to_client)(*pt),
            items,
            offer: offer(keys, effect),
        });
        let done = chosen.map_or(DROPEFFECT_NONE, effect_of);
        if chosen == Some(DropOperation::Move) && files {
            // The app moved the files itself: the source must not delete them (an "optimized move").
            if let Some(data) = data.as_ref() {
                set_effect(data, CFSTR_PERFORMEDDROPEFFECT, DROPEFFECT_NONE);
                set_effect(data, CFSTR_LOGICALPERFORMEDDROPEFFECT, done);
            }
            answer(effect, DROPEFFECT_COPY);
        } else {
            answer(effect, done);
        }
        Ok(())
    }
}

/// Takes the drags of other apps on `hwnd` (needs `OleInitialize`).
pub(crate) fn register(hwnd: HWND, window: WindowId, to_client: ToClient) {
    let target: IDropTarget = DropTarget {
        window,
        to_client,
        items: RefCell::new(Vec::new()),
    }
    .into();
    // SAFETY: live window of this thread; OLE keeps a reference to the target until `RevokeDragDrop`.
    let _ = unsafe { RegisterDragDrop(hwnd, &target) };
}

fn format(cf: CLIPBOARD_FORMAT) -> FORMATETC {
    FORMATETC {
        cfFormat: cf.0,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    }
}

/// The files, or else the text, of a drag.
fn read(data: &IDataObject) -> Vec<DragData> {
    let mut out = Vec::new();
    // SAFETY: OLE data object; the media are released after reading.
    unsafe {
        if let Ok(mut m) = data.GetData(&format(CF_HDROP)) {
            let hdrop = HDROP(m.u.hGlobal.0);
            let n = DragQueryFileW(hdrop, u32::MAX, None);
            for i in 0..n {
                let len = DragQueryFileW(hdrop, i, None) as usize;
                let mut buf = vec![0u16; len + 1];
                DragQueryFileW(hdrop, i, Some(&mut buf));
                out.push(DragData::File(PathBuf::from(String::from_utf16_lossy(
                    &buf[..len],
                ))));
            }
            ReleaseStgMedium(&mut m);
        }
        if out.is_empty()
            && let Ok(mut m) = data.GetData(&format(CF_UNICODETEXT))
        {
            let mem = m.u.hGlobal;
            let units = GlobalSize(mem) / 2;
            let ptr = GlobalLock(mem) as *const u16;
            if !ptr.is_null() {
                let all = std::slice::from_raw_parts(ptr, units);
                let end = all.iter().position(|&c| c == 0).unwrap_or(units);
                out.push(DragData::Text(String::from_utf16_lossy(&all[..end])));
                let _ = GlobalUnlock(mem);
            }
            ReleaseStgMedium(&mut m);
        }
    }
    out
}

#[implement(IDropSource)]
struct DropSource;

impl IDropSource_Impl for DropSource_Impl {
    fn QueryContinueDrag(&self, escape: BOOL, keys: MODIFIERKEYS_FLAGS) -> HRESULT {
        if escape.as_bool() {
            DRAGDROP_S_CANCEL
        } else if keys.0 & MK_LBUTTON.0 == 0 {
            DRAGDROP_S_DROP
        } else {
            S_OK
        }
    }

    fn GiveFeedback(&self, _effect: DROPEFFECT) -> HRESULT {
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}

/// Carries `items` out of `hwnd` once the event in progress is over.
pub(crate) fn request(hwnd: HWND, items: Vec<DragData>, operations: DropOperations) {
    PENDING.with(|p| *p.borrow_mut() = Some((hwnd.0 as isize, items, operations)));
}

/// The clipboard format named `name`, for the effects that targets write in the data object.
fn effect_format(name: PCWSTR) -> CLIPBOARD_FORMAT {
    // SAFETY: a constant string of the system.
    CLIPBOARD_FORMAT(unsafe { RegisterClipboardFormatW(name) } as u16)
}

fn set_effect(data: &IDataObject, name: PCWSTR, effect: DROPEFFECT) {
    if let Some(mem) = global(&effect.0.to_le_bytes()) {
        set(data, effect_format(name), mem);
    }
}

fn read_effect(data: &IDataObject, name: PCWSTR) -> Option<DROPEFFECT> {
    // SAFETY: OLE data object; the medium is released after reading.
    unsafe {
        let mut m = data.GetData(&format(effect_format(name))).ok()?;
        let mem = m.u.hGlobal;
        let mut out = None;
        if GlobalSize(mem) >= 4 {
            let ptr = GlobalLock(mem) as *const u32;
            if !ptr.is_null() {
                out = Some(DROPEFFECT(ptr.read_unaligned()));
                let _ = GlobalUnlock(mem);
            }
        }
        ReleaseStgMedium(&mut m);
        out
    }
}

/// What the target did. A target that moved files itself says so in the data object only.
fn outcome(data: &IDataObject, returned: DROPEFFECT) -> Option<DropOperation> {
    [CFSTR_LOGICALPERFORMEDDROPEFFECT, CFSTR_PERFORMEDDROPEFFECT]
        .into_iter()
        .filter_map(|name| read_effect(data, name))
        .chain([returned])
        .find_map(|e| operations(e).iter().next())
}

/// `bytes` in a global memory block.
fn global(bytes: &[u8]) -> Option<HGLOBAL> {
    // SAFETY: a block of `bytes.len()` bytes, filled before unlocking.
    unsafe {
        let mem = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, bytes.len()).ok()?;
        let ptr = GlobalLock(mem) as *mut u8;
        if ptr.is_null() {
            let _ = GlobalFree(Some(mem));
            return None;
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len());
        let _ = GlobalUnlock(mem);
        Some(mem)
    }
}

fn wide(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

/// Puts `mem` in `data` as `cf` (the data object takes it).
fn set(data: &IDataObject, cf: CLIPBOARD_FORMAT, mem: HGLOBAL) {
    let medium = STGMEDIUM {
        tymed: TYMED_HGLOBAL.0 as u32,
        u: STGMEDIUM_0 { hGlobal: mem },
        pUnkForRelease: ManuallyDrop::new(None),
    };
    // SAFETY: `fRelease`: the data object owns the block from now on.
    if unsafe { data.SetData(&format(cf), &medium, true) }.is_err() {
        // SAFETY: not taken: ours to free.
        unsafe {
            let _ = GlobalFree(Some(mem));
        }
    }
}

/// Runs the drag asked for, if any, until it is dropped or cancelled (OLE's modal loop). Returns the
/// window it left, and what the drop did.
pub(crate) fn run_pending() -> Option<(HWND, Option<DropOperation>)> {
    let (hwnd, items, operations) = PENDING.with(|p| p.borrow_mut().take())?;
    Some((HWND(hwnd as *mut std::ffi::c_void), carry(&items, operations)))
}

fn carry(items: &[DragData], operations: DropOperations) -> Option<DropOperation> {
    // SAFETY: a data object of the shell, which keeps any format given with `SetData`.
    let data: IDataObject = unsafe { SHCreateDataObject(None, None, None::<&IDataObject>) }.ok()?;
    let text: Vec<&str> = items
        .iter()
        .filter_map(|i| match i {
            DragData::Text(t) => Some(t.as_str()),
            DragData::File(_) => None,
        })
        .collect();
    if !text.is_empty() {
        let mut bytes = wide(&text.join("\n"));
        bytes.extend([0, 0]);
        if let Some(mem) = global(&bytes) {
            set(&data, CF_UNICODETEXT, mem);
        }
    }
    let files: Vec<String> = items
        .iter()
        .filter_map(|i| match i {
            DragData::File(p) => Some(p.to_string_lossy().into_owned()),
            DragData::Text(_) => None,
        })
        .collect();
    if !files.is_empty() {
        // `DROPFILES`, then each path ended by a NUL, then a NUL.
        let header = DROPFILES {
            pFiles: std::mem::size_of::<DROPFILES>() as u32,
            fWide: true.into(),
            ..Default::default()
        };
        // SAFETY: plain C struct, read as bytes.
        let mut bytes = unsafe {
            std::slice::from_raw_parts(
                (&header as *const DROPFILES).cast::<u8>(),
                std::mem::size_of::<DROPFILES>(),
            )
        }
        .to_vec();
        for f in &files {
            bytes.extend(wide(f));
            bytes.extend([0, 0]);
        }
        bytes.extend([0, 0]);
        if let Some(mem) = global(&bytes) {
            set(&data, CF_HDROP, mem);
        }
    }
    let source: IDropSource = DropSource.into();
    let mut effect = DROPEFFECT_NONE;
    // SAFETY: OLE initialized on this thread; returns when the button is released or Esc pressed.
    let result = unsafe { DoDragDrop(&data, &source, effects(operations), &mut effect) };
    (result == DRAGDROP_S_DROP)
        .then(|| outcome(&data, effect))
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effects_and_operations() {
        let all = effects(DropOperations::ALL);
        assert_eq!(all.0, DROPEFFECT_COPY.0 | DROPEFFECT_MOVE.0 | DROPEFFECT_LINK.0);
        assert_eq!(operations(all), DropOperations::ALL);
        assert!(operations(DROPEFFECT_NONE).is_empty());
        let o = offer(MK_SHIFT, &DROPEFFECT(DROPEFFECT_MOVE.0 | DROPEFFECT_LINK.0));
        assert_eq!(o.requested, Some(DropOperation::Move));
        assert_eq!(o.allowed, DropOperation::Move | DropOperation::Link);
    }

    /// A target that moves files itself returns another effect and writes the move in the data object.
    #[test]
    fn a_move_done_by_the_target_is_a_move() {
        // SAFETY: OLE on this thread, and a data object of the shell.
        let data: IDataObject = unsafe {
            windows::Win32::System::Ole::OleInitialize(None).unwrap();
            SHCreateDataObject(None, None, None::<&IDataObject>).unwrap()
        };
        assert_eq!(outcome(&data, DROPEFFECT_NONE), None);
        assert_eq!(outcome(&data, DROPEFFECT_LINK), Some(DropOperation::Link));
        set_effect(&data, CFSTR_PERFORMEDDROPEFFECT, DROPEFFECT_NONE);
        set_effect(&data, CFSTR_LOGICALPERFORMEDDROPEFFECT, DROPEFFECT_MOVE);
        assert_eq!(outcome(&data, DROPEFFECT_COPY), Some(DropOperation::Move));
    }
}
