//! Printing with the print dialog of Windows (`PrintDlgW`): each page is drawn by the caller at the
//! printer's resolution and sent as a bitmap.

use windows::Win32::Foundation::{GlobalFree, HGLOBAL};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteDC, GetDeviceCaps, LOGPIXELSX,
    PHYSICALHEIGHT, PHYSICALOFFSETX, PHYSICALOFFSETY, PHYSICALWIDTH, SRCCOPY, StretchDIBits,
};
use windows::Win32::Storage::Xps::{AbortDoc, DOCINFOW, EndDoc, EndPage, StartDocW, StartPage};
use windows::Win32::UI::Controls::Dialogs::{
    PD_NOPAGENUMS, PD_NOSELECTION, PD_RETURNDC, PD_USEDEVMODECOPIESANDCOLLATE, PRINTDLGW, PrintDlgW,
};
use windows::core::PCWSTR;

/// Draws page `index` at `dpi` dots per inch: its width, height and RGBA pixels, or `None` to stop.
pub type RenderPage<'a> = dyn FnMut(usize, u32) -> Option<(u32, u32, Vec<u8>)> + 'a;

/// Shows the print dialog, then prints `pages` pages drawn by `render` (each stretched over the whole
/// sheet). `Ok(false)`: the user cancelled.
pub fn print_bitmaps(job_name: &str, pages: usize, render: &mut RenderPage<'_>) -> Result<bool, String> {
    let mut pd = PRINTDLGW {
        lStructSize: std::mem::size_of::<PRINTDLGW>() as u32,
        Flags: PD_RETURNDC | PD_NOSELECTION | PD_NOPAGENUMS | PD_USEDEVMODECOPIESANDCOLLATE,
        nCopies: 1,
        ..Default::default()
    };
    // SAFETY: a PRINTDLGW of the right size.
    if !unsafe { PrintDlgW(&mut pd) }.as_bool() {
        return Ok(false);
    }
    let free = |h: HGLOBAL| {
        if !h.is_invalid() {
            // SAFETY: memory the dialog gave us.
            let _ = unsafe { GlobalFree(Some(h)) };
        }
    };
    free(pd.hDevMode);
    free(pd.hDevNames);
    let dc = pd.hDC;
    if dc.is_invalid() {
        return Err("the printer gave no drawing context".into());
    }
    // SAFETY: `dc` is the printer's, valid until `DeleteDC`.
    let caps = |i| unsafe { GetDeviceCaps(Some(dc), i) };
    let dpi = caps(LOGPIXELSX).max(72) as u32;
    let (sheet_w, sheet_h) = (caps(PHYSICALWIDTH), caps(PHYSICALHEIGHT));
    let (off_x, off_y) = (caps(PHYSICALOFFSETX), caps(PHYSICALOFFSETY));
    let name: Vec<u16> = job_name.encode_utf16().chain(Some(0)).collect();
    let doc = DOCINFOW {
        cbSize: std::mem::size_of::<DOCINFOW>() as i32,
        lpszDocName: PCWSTR(name.as_ptr()),
        ..Default::default()
    };
    let result = (|| {
        // SAFETY: `dc` and `doc` are valid; `name` lives until the end.
        if unsafe { StartDocW(dc, &doc) } <= 0 {
            return Err("the printer refused the job".to_string());
        }
        for i in 0..pages {
            let Some((w, h, rgba)) = render(i, dpi) else { break };
            // Over white, in the BGR order of a DIB.
            let mut bgr = vec![0u8; (w * h * 4) as usize];
            for (d, s) in bgr.chunks_exact_mut(4).zip(rgba.chunks_exact(4)) {
                let a = s[3] as u32;
                let over = |c: u8| ((c as u32 * a + 255 * (255 - a)) / 255) as u8;
                d[0] = over(s[2]);
                d[1] = over(s[1]);
                d[2] = over(s[0]);
            }
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w as i32,
                    // Top-down rows.
                    biHeight: -(h as i32),
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            // SAFETY: a page between StartDoc and EndDoc; `bgr` holds `w × h` pixels described by `info`.
            unsafe {
                if StartPage(dc) <= 0 {
                    return Err("the printer refused a page".into());
                }
                StretchDIBits(
                    dc,
                    -off_x,
                    -off_y,
                    sheet_w,
                    sheet_h,
                    0,
                    0,
                    w as i32,
                    h as i32,
                    Some(bgr.as_ptr().cast()),
                    &info,
                    DIB_RGB_COLORS,
                    SRCCOPY,
                );
                if EndPage(dc) <= 0 {
                    return Err("the printer refused a page".into());
                }
            }
        }
        // SAFETY: the document started above.
        unsafe { EndDoc(dc) };
        Ok(true)
    })();
    if result.is_err() {
        // SAFETY: a document that may have started.
        unsafe { AbortDoc(dc) };
    }
    // SAFETY: the DC the dialog made for us.
    let _ = unsafe { DeleteDC(dc) };
    result
}
