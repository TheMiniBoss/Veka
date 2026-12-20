//! A view as a PDF, and printing, as SwiftUI's `ImageRenderer`.

use std::cell::RefCell;
use std::ffi::c_char;

use veka_app::{ImageRenderer, PrintOptions};
use veka_foundation::Size;

use crate::{VekaElement, guard, string, take};

thread_local! {
    static PDF: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

fn keep(pdf: Vec<u8>, len: *mut usize) -> *const u8 {
    PDF.with(|p| {
        *p.borrow_mut() = pdf;
        let p = p.borrow();
        if !len.is_null() {
            // SAFETY: contract of the API (NULL or a valid pointer).
            unsafe { *len = p.len() };
        }
        p.as_ptr()
    })
}

fn proposal(v: f32) -> Option<f32> {
    (v > 0.0).then_some(v)
}

/// `element` (consumed) as a one-page vector PDF: `width` and `height` offered to it (0: its ideal size).
/// Its bytes, `*len` of them, valid until the next call; NULL on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_pdf(
    element: *mut VekaElement,
    width: f32,
    height: f32,
    len: *mut usize,
) -> *const u8 {
    guard(std::ptr::null(), || {
        // SAFETY: contract of the API.
        let e = unsafe { take(element) }?;
        let pdf = ImageRenderer::new(e)
            .proposed_size(proposal(width), proposal(height))
            .pdf();
        Ok(keep(pdf, len))
    })
}

/// `element` (consumed) on pages of `paper_width` × `paper_height` points (595 × 842: A4) with `margin`
/// points around, as many as its height needs. Same rules as `veka_pdf`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_pdf_pages(
    element: *mut VekaElement,
    paper_width: f32,
    paper_height: f32,
    margin: f32,
    len: *mut usize,
) -> *const u8 {
    guard(std::ptr::null(), || {
        // SAFETY: contract of the API.
        let e = unsafe { take(element) }?;
        if paper_width <= 0.0 || paper_height <= 0.0 {
            return Err("veka_pdf_pages: the paper needs a size".into());
        }
        let pdf = ImageRenderer::new(e).pdf_pages(Size::new(paper_width, paper_height), margin.max(0.0));
        Ok(keep(pdf, len))
    })
}

/// Prints `element` (consumed) with the print dialog of the system, on pages as `veka_pdf_pages` (0 for
/// the paper: A4). `job_name` (UTF-8, NULL: "Veka") names it in the queue. 1: printed, 0: cancelled, -1
/// with `veka_last_error`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_print(
    element: *mut VekaElement,
    job_name: *const c_char,
    paper_width: f32,
    paper_height: f32,
    margin: f32,
) -> i32 {
    guard(-1, || {
        // SAFETY: contract of the API.
        let e = unsafe { take(element) }?;
        let mut options = PrintOptions::default();
        if !job_name.is_null() {
            // SAFETY: contract of the API.
            options.job_name = unsafe { string(job_name, "veka_print") }?.to_owned();
        }
        if paper_width > 0.0 && paper_height > 0.0 {
            options.paper = Size::new(paper_width, paper_height);
        }
        options.margin = margin.max(0.0);
        Ok(veka_app::print(e, options)? as i32)
    })
}
