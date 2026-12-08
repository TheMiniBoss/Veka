//! Drag and drop with the other apps: an OLE `IDropTarget` on each window takes drags of text and files
//! (Explorer, an editor), and `DoDragDrop` carries a drag out of the window.

use std::cell::{Cell, RefCell};
use std::mem::ManuallyDrop;
use std::path::PathBuf;
use std::rc::Rc;

use veka_platform::{DragData, PlatformEvent, Point, WindowId};
use windows::Win32::Foundation::{
    DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, GlobalFree, HGLOBAL, HWND, POINTL, S_OK,
};
use windows::Win32::System::Com::{
    DVASPECT_CONTENT, FORMATETC, IDataObject, STGMEDIUM, STGMEDIUM_0, TYMED_HGLOBAL,
};
use windows::Win32::System::Memory::{
    GMEM_MOVEABLE, GMEM_ZEROINIT, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows::Win32::System::Ole::{
    CF_HDROP, CF_UNICODETEXT, CLIPBOARD_FORMAT, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_NONE, DoDragDrop,
    IDropSource, IDropSource_Impl, IDropTarget, IDropTarget_Impl, RegisterDragDrop, ReleaseStgMedium,
};
use windows::Win32::System::SystemServices::{MK_LBUTTON, MODIFIERKEYS_FLAGS};
use windows::Win32::UI::Shell::{DROPFILES, DragQueryFileW, HDROP, SHCreateDataObject};
use windows::core::{BOOL, HRESULT, Ref, implement};

thread_local! {
    /// What the app answered to the last `DragOver` or `Dropped`.
    static ACCEPTED: Cell<bool> = const { Cell::new(false) };
    /// A drag to carry out of a window, once the event in progress is over.
    static PENDING: RefCell<Option<(isize, Vec<DragData>)>> = const { RefCell::new(None) };
}

/// The app takes (or not) the drag over its window.
pub(crate) fn set_accepted(accepted: bool) {
    ACCEPTED.with(|a| a.set(accepted));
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
    /// Gives the event to the app, and the effect it chose.
    fn send(&self, event: PlatformEvent, effect: *mut DROPEFFECT) {
        set_accepted(false);
        crate::win::push(event);
        crate::win::pump();
        if !effect.is_null() {
            let e = if ACCEPTED.with(|a| a.get()) {
                DROPEFFECT_COPY
            } else {
                DROPEFFECT_NONE
            };
            // SAFETY: OLE gives a valid pointer for the answer.
            unsafe { *effect = e };
        }
    }

    fn over(&self, pt: &POINTL, effect: *mut DROPEFFECT) {
        let items = self.items.borrow().clone();
        self.send(
            PlatformEvent::DragOver {
                window: self.window,
                position: (self.to_client)(*pt),
                items,
            },
            effect,
        );
    }
}

impl IDropTarget_Impl for DropTarget_Impl {
    fn DragEnter(
        &self,
        data: Ref<IDataObject>,
        _keys: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        *self.items.borrow_mut() = data.as_ref().map(read).unwrap_or_default();
        self.over(pt, effect);
        Ok(())
    }

    fn DragOver(
        &self,
        _keys: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        self.over(pt, effect);
        Ok(())
    }

    fn DragLeave(&self) -> windows::core::Result<()> {
        self.items.borrow_mut().clear();
        self.send(
            PlatformEvent::DragLeft { window: self.window },
            std::ptr::null_mut(),
        );
        Ok(())
    }

    fn Drop(
        &self,
        data: Ref<IDataObject>,
        _keys: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        let items = data.as_ref().map(read).unwrap_or_default();
        self.items.borrow_mut().clear();
        self.send(
            PlatformEvent::Dropped {
                window: self.window,
                position: (self.to_client)(*pt),
                items,
            },
            effect,
        );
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
pub(crate) fn request(hwnd: HWND, items: Vec<DragData>) {
    PENDING.with(|p| *p.borrow_mut() = Some((hwnd.0 as isize, items)));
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
/// window it left.
pub(crate) fn run_pending() -> Option<HWND> {
    let (hwnd, items) = PENDING.with(|p| p.borrow_mut().take())?;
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
    let _ = unsafe { DoDragDrop(&data, &source, DROPEFFECT_COPY, &mut effect) };
    Some(HWND(hwnd as *mut std::ffi::c_void))
}
