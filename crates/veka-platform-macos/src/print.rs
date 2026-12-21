//! Printing a PDF with the print dialog of macOS (PDFKit's `printOperationForPrintInfo`).

use std::ffi::c_void;

use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2::{class, msg_send};
use objc2_foundation::{MainThreadMarker, NSString};

// PDFKit is loaded with the app (its classes are found by name).
#[link(name = "PDFKit", kind = "framework")]
unsafe extern "C" {}

/// `kPDFPrintPageScaleToFit`.
const SCALE_TO_FIT: isize = 1;

/// Shows the print dialog for `pdf` and prints it. `Ok(false)`: the user cancelled.
pub fn print_pdf(pdf: &[u8], job_name: &str) -> Result<bool, String> {
    MainThreadMarker::new().ok_or("printing must start on the main thread")?;
    let class = AnyClass::get(c"PDFDocument").ok_or("PDFKit is not available")?;
    // SAFETY: documented methods of NSData, PDFDocument, NSPrintInfo and NSPrintOperation, called on the
    // main thread with valid arguments; `pdf` outlives the copy NSData makes of it.
    unsafe {
        let data: Option<Retained<AnyObject>> =
            msg_send![class!(NSData), dataWithBytes: pdf.as_ptr().cast::<c_void>(), length: pdf.len()];
        let data = data.ok_or("no memory for the PDF")?;
        let doc: Allocated<AnyObject> = msg_send![class, alloc];
        let doc: Option<Retained<AnyObject>> = msg_send![doc, initWithData: &*data];
        let doc = doc.ok_or("not a valid PDF")?;
        let info: Option<Retained<AnyObject>> = msg_send![class!(NSPrintInfo), sharedPrintInfo];
        let info = info.ok_or("no print settings")?;
        let op: Option<Retained<AnyObject>> = msg_send![
            &*doc,
            printOperationForPrintInfo: &*info,
            scalingMode: SCALE_TO_FIT,
            autoRotate: Bool::YES
        ];
        let op = op.ok_or("this PDF can't be printed")?;
        let name = NSString::from_str(job_name);
        let _: () = msg_send![&*op, setJobTitle: &*name];
        let _: () = msg_send![&*op, setShowsPrintPanel: Bool::YES];
        let _: () = msg_send![&*op, setShowsProgressPanel: Bool::YES];
        let done: Bool = msg_send![&*op, runOperation];
        Ok(done.as_bool())
    }
}
