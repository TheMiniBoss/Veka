//! The share sheet of Windows (`DataTransferManager`), for `ShareLink`.

use std::cell::Cell;

use windows::ApplicationModel::DataTransfer::{DataRequestedEventArgs, DataTransferManager};
use windows::Foundation::{TypedEventHandler, Uri};
use windows::Win32::UI::Shell::IDataTransferManagerInterop;
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
use windows::core::{HSTRING, Ref, Result};

thread_local! {
    /// The window and the handler of the last share, removed before the next one.
    static HANDLER: Cell<Option<(isize, i64)>> = const { Cell::new(None) };
}

/// Shows the share sheet of the active window with `texts`, web addresses `urls` and file paths `files`,
/// `title` and `message` (the sheet needs a title: « Share » without one). False when there is nothing to
/// share or the system refused.
pub fn share(
    texts: &[String],
    urls: &[String],
    files: &[String],
    title: Option<&str>,
    message: Option<&str>,
) -> bool {
    if texts.is_empty() && urls.is_empty() && files.is_empty() {
        return false;
    }
    show(texts, urls, files, title, message).is_ok()
}

fn show(
    texts: &[String],
    urls: &[String],
    files: &[String],
    title: Option<&str>,
    message: Option<&str>,
) -> Result<()> {
    // SAFETY: a plain query of the window in front.
    let hwnd = unsafe { GetForegroundWindow() };
    let interop = windows::core::factory::<DataTransferManager, IDataTransferManagerInterop>()?;
    // SAFETY: `hwnd` is a window of this process (the one in front, where the click happened).
    let manager: DataTransferManager = unsafe { interop.GetForWindow(hwnd) }?;
    if let Some((w, token)) = HANDLER.with(Cell::take)
        && w == hwnd.0 as isize
    {
        let _ = manager.RemoveDataRequested(token);
    }
    let title = title.unwrap_or("Share").to_owned();
    let message = message.map(str::to_owned);
    let mut text = texts.join("\n");
    // Windows takes one link: the others go with the text.
    let link = urls.first().cloned();
    for u in urls.iter().skip(1) {
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(u);
    }
    let files = files.to_vec();
    let handler = TypedEventHandler::new(
        move |_: Ref<DataTransferManager>, args: Ref<DataRequestedEventArgs>| {
            let Some(args) = args.as_ref() else {
                return Ok(());
            };
            let data = args.Request()?.Data()?;
            let props = data.Properties()?;
            props.SetTitle(&HSTRING::from(title.as_str()))?;
            if let Some(m) = &message {
                props.SetDescription(&HSTRING::from(m.as_str()))?;
            }
            if !text.is_empty() {
                data.SetText(&HSTRING::from(text.as_str()))?;
            }
            if let Some(l) = &link {
                data.SetWebLink(&Uri::CreateUri(&HSTRING::from(l.as_str()))?)?;
            }
            if !files.is_empty() {
                let mut items = Vec::new();
                for f in &files {
                    let file =
                        windows::Storage::StorageFile::GetFileFromPathAsync(&HSTRING::from(f.as_str()))?
                            .join()?;
                    items.push(Some(windows::core::Interface::cast::<
                        windows::Storage::IStorageItem,
                    >(&file)?));
                }
                let list: windows_collections::IIterable<windows::Storage::IStorageItem> = items.into();
                data.SetStorageItems(&list, true)?;
            }
            Ok(())
        },
    );
    let token = manager.DataRequested(&handler)?;
    HANDLER.with(|h| h.set(Some((hwnd.0 as isize, token))));
    // SAFETY: the same window.
    unsafe { interop.ShowShareUIForWindow(hwnd) }
}
