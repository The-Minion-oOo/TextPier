use std::{
    io,
    ptr::null_mut,
    sync::atomic::{AtomicU32, Ordering},
    time::Duration,
};

use tauri::{AppHandle, Manager, WebviewWindow};
use windows_sys::{
    Win32::{
        Foundation::{GlobalFree, HGLOBAL, HWND},
        System::{
            DataExchange::{
                CloseClipboard, EmptyClipboard, GetClipboardSequenceNumber, OpenClipboard,
                RegisterClipboardFormatW, SetClipboardData,
            },
            Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
            Ole::CF_UNICODETEXT,
        },
    },
    w,
};

const LIFETIME: Duration = Duration::from_secs(60);
const PRIVACY_FORMATS: [*const u16; 3] = [
    w!("ExcludeClipboardContentFromMonitorProcessing"),
    w!("CanIncludeInClipboardHistory"),
    w!("CanUploadToCloudClipboard"),
];

#[derive(Default)]
pub struct CopiedCode(AtomicU32);

pub fn copy(window: &WebviewWindow, code: &str) {
    let (Some(copied), Ok(hwnd)) = (window.try_state::<CopiedCode>(), window.hwnd()) else {
        return;
    };
    match write_code(hwnd.0, code) {
        Ok(sequence) => {
            copied.0.store(sequence, Ordering::Relaxed);
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(LIFETIME).await;
                for _ in 0..8 {
                    if clear_if_current(sequence).is_ok() {
                        return;
                    }
                    tokio::time::sleep(Duration::from_millis(250)).await;
                }
                log::warn!("Could not clear the copied code from the clipboard.");
            });
        }
        Err(_) => log::warn!("Could not copy the code with clipboard privacy enabled."),
    }
}

pub fn clear_on_exit(app: &AppHandle) {
    if let Some(copied) = app.try_state::<CopiedCode>()
        && clear_if_current(copied.0.load(Ordering::Relaxed)).is_err()
    {
        log::warn!("Could not clear the copied code on exit.");
    }
}

fn write_code(owner: HWND, code: &str) -> io::Result<u32> {
    let flags = PRIVACY_FORMATS
        .into_iter()
        .map(|name| {
            // The format name is a static, null-terminated string.
            let format = unsafe { RegisterClipboardFormatW(name) };
            if format == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok((format, ClipboardData::new(&[0_u32])?))
        })
        .collect::<io::Result<Vec<_>>>()?;
    let words: Vec<u16> = code.encode_utf16().chain([0]).collect();
    let text = ClipboardData::new(&words)?;
    let _clipboard = OpenClipboardGuard::open(owner)?;
    empty_clipboard()?;
    // Publish the text only after Windows has accepted all privacy formats.
    for (format, data) in flags.into_iter().chain([(u32::from(CF_UNICODETEXT), text)]) {
        if let Err(error) = data.publish(format) {
            let _ = empty_clipboard();
            return Err(error);
        }
    }
    let sequence = clipboard_sequence();
    if sequence == 0 {
        empty_clipboard()?;
        return Err(io::Error::other("The clipboard sequence is unavailable."));
    }
    Ok(sequence)
}

fn clear_if_current(sequence: u32) -> io::Result<()> {
    if sequence == 0 || clipboard_sequence() != sequence {
        return Ok(());
    }
    // A null owner is enough to clear. This does not read other clipboard data.
    let _clipboard = OpenClipboardGuard::open(null_mut())?;
    if clipboard_sequence() == sequence {
        empty_clipboard()?;
    }
    Ok(())
}

fn clipboard_sequence() -> u32 {
    // Windows changes the sequence when clipboard contents change.
    unsafe { GetClipboardSequenceNumber() }
}

fn empty_clipboard() -> io::Result<()> {
    // Callers hold the open clipboard guard on this thread.
    if unsafe { EmptyClipboard() } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

struct OpenClipboardGuard;

impl OpenClipboardGuard {
    fn open(owner: HWND) -> io::Result<Self> {
        // This borrows the application's HWND, or opens without an owner for clearing.
        if unsafe { OpenClipboard(owner) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self)
    }
}

impl Drop for OpenClipboardGuard {
    fn drop(&mut self) {
        // Close the clipboard on the thread that opened it.
        unsafe { CloseClipboard() };
    }
}

struct ClipboardData(HGLOBAL);

impl ClipboardData {
    fn new<T: Copy>(data: &[T]) -> io::Result<Self> {
        let size = size_of_val(data);
        // Windows requires movable memory for data passed to SetClipboardData.
        let memory = unsafe { GlobalAlloc(GMEM_MOVEABLE, size) };
        if memory.is_null() {
            return Err(io::Error::last_os_error());
        }
        let owned = Self(memory);
        // The handle belongs to this guard until publication succeeds.
        let destination = unsafe { GlobalLock(owned.0) };
        if destination.is_null() {
            return Err(io::Error::last_os_error());
        }
        // The allocation has exactly enough space for the initialized input bytes.
        unsafe {
            std::ptr::copy_nonoverlapping(data.as_ptr().cast::<u8>(), destination.cast(), size);
            GlobalUnlock(owned.0);
        }
        Ok(owned)
    }

    fn publish(mut self, format: u32) -> io::Result<()> {
        // The open clipboard takes ownership on success.
        if unsafe { SetClipboardData(format, self.0) }.is_null() {
            return Err(io::Error::last_os_error());
        }
        self.0 = null_mut();
        Ok(())
    }
}

impl Drop for ClipboardData {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // The clipboard did not take ownership of this allocation.
            unsafe { GlobalFree(self.0) };
        }
    }
}
