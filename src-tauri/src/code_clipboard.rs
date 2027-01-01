use std::{
    io,
    ptr::null_mut,
    sync::atomic::{AtomicU32, Ordering},
    time::{Duration, Instant},
};

use tauri::{AppHandle, Manager, WebviewWindow};
use windows_sys::{
    Win32::{
        Foundation::{GlobalFree, HGLOBAL, HWND},
        System::{
            DataExchange::{
                CloseClipboard, EmptyClipboard, GetClipboardOwner, GetClipboardSequenceNumber,
                OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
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
            let copied_at = Instant::now();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(LIFETIME).await;
                for _ in 0..8 {
                    if clear_if_current(sequence, copied_at.elapsed()).is_ok() {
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
        && clear_if_current(copied.0.load(Ordering::Relaxed), LIFETIME).is_err()
    {
        log::warn!("Could not clear the copied code on exit.");
    }
}

pub fn copy_details(window: &WebviewWindow, details: &str) -> bool {
    let copied = window.hwnd().is_ok_and(|hwnd| {
        OpenClipboardGuard::open(hwnd.0)
            .and_then(|clipboard| write_private_text(&clipboard, details))
            .is_ok()
    });
    if !copied {
        log::warn!("Could not copy the About details.");
    }
    copied
}

fn write_code(owner: HWND, text: &str) -> io::Result<u32> {
    {
        let clipboard = OpenClipboardGuard::open(owner)?;
        write_private_text(&clipboard, text)?;
    }
    let sequence = clipboard_sequence();
    // Another application may have copied something after the clipboard closed.
    if sequence == 0 || unsafe { GetClipboardOwner() } != owner || clipboard_sequence() != sequence
    {
        return Err(io::Error::other(
            "The copied code is no longer on the clipboard.",
        ));
    }
    Ok(sequence)
}

fn write_private_text(_clipboard: &OpenClipboardGuard, text: &str) -> io::Result<()> {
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
    let words: Vec<u16> = text.encode_utf16().chain([0]).collect();
    let text = ClipboardData::new(&words)?;
    empty_clipboard()?;
    // Publish the text only after Windows has accepted all privacy formats.
    for (format, data) in flags.into_iter().chain([(u32::from(CF_UNICODETEXT), text)]) {
        if let Err(error) = data.publish(format) {
            let _ = empty_clipboard();
            return Err(error);
        }
    }
    Ok(())
}

fn should_clear(copied_sequence: u32, current_sequence: u32, elapsed: Duration) -> bool {
    copied_sequence != 0 && copied_sequence == current_sequence && elapsed >= LIFETIME
}

fn clear_if_current(sequence: u32, elapsed: Duration) -> io::Result<()> {
    if !should_clear(sequence, clipboard_sequence(), elapsed) {
        return Ok(());
    }
    // A null owner is enough to clear. This does not read other clipboard data.
    let _clipboard = OpenClipboardGuard::open(null_mut())?;
    if should_clear(sequence, clipboard_sequence(), elapsed) {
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

#[cfg(test)]
mod tests {
    use std::ptr::null;

    use windows_sys::Win32::{
        System::{
            DataExchange::{EnumClipboardFormats, GetClipboardData},
            Memory::GlobalSize,
            Ole::{CF_BITMAP, CF_ENHMETAFILE, CF_METAFILEPICT, CF_PALETTE, OleDuplicateData},
        },
        UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, HWND_MESSAGE},
    };

    use super::*;

    #[test]
    fn clears_only_an_unchanged_copy_after_sixty_seconds() {
        assert!(should_clear(27, 27, Duration::from_secs(60)));
        assert!(!should_clear(27, 28, Duration::from_secs(60)));
        assert!(!should_clear(27, 27, Duration::from_millis(59_999)));
        assert!(!should_clear(0, 0, Duration::from_secs(60)));
    }

    #[test]
    #[ignore = "Temporarily uses the Windows clipboard and restores its contents"]
    fn windows_clipboard_contains_protected_code() -> io::Result<()> {
        // A message-only owner gives Win32 a valid HWND without showing a window.
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                w!("Static"),
                null(),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                null_mut(),
                null_mut(),
                null(),
            )
        };
        if hwnd.is_null() {
            return Err(io::Error::last_os_error());
        }
        let result = check_and_restore(hwnd);
        // The clipboard guard has closed before the test window is destroyed.
        unsafe { DestroyWindow(hwnd) };
        result
    }

    fn check_and_restore(hwnd: HWND) -> io::Result<()> {
        let saved = {
            let _clipboard = OpenClipboardGuard::open(hwnd)?;
            backup_clipboard()?
        };
        let code = "418206";
        let result = write_code(hwnd, code).and_then(|sequence| {
            let _clipboard = OpenClipboardGuard::open(hwnd)?;
            if sequence != clipboard_sequence() {
                return Err(io::Error::other(
                    "The saved sequence differs after closing.",
                ));
            }
            check_code_and_formats(code)
        });
        // Restore every saved format before another process can open the clipboard.
        let _clipboard = OpenClipboardGuard::open(hwnd)?;
        empty_clipboard()?;
        let mut restore = Ok(());
        for (format, data) in saved {
            if data.publish(format).is_err() {
                restore = Err(io::Error::other("Could not restore a clipboard format."));
            }
        }
        restore.and(result)
    }

    fn backup_clipboard() -> io::Result<Vec<(u32, ClipboardData)>> {
        let mut saved = Vec::new();
        let mut format = 0;
        loop {
            // The caller keeps the clipboard open during enumeration and restore.
            format = unsafe { EnumClipboardFormats(format) };
            if format == 0 {
                let error = io::Error::last_os_error();
                return if error.raw_os_error() == Some(0) {
                    Ok(saved)
                } else {
                    Err(error)
                };
            }
            let format_id = u16::try_from(format).map_err(io::Error::other)?;
            if matches!(
                format_id,
                CF_BITMAP | CF_ENHMETAFILE | CF_METAFILEPICT | CF_PALETTE
            ) {
                return Err(io::Error::other(
                    "The test can restore only clipboard memory formats.",
                ));
            }
            // Duplicate the handle as opaque data. The test never decodes the original contents.
            let source = unsafe { GetClipboardData(format) };
            if source.is_null() || unsafe { GlobalSize(source) } == 0 {
                return Err(io::Error::other(
                    "The test cannot preserve a current clipboard format.",
                ));
            }
            let duplicate = unsafe { OleDuplicateData(source, format_id, GMEM_MOVEABLE) };
            if duplicate.is_null() {
                return Err(io::Error::other(
                    "Could not preserve the clipboard for the test.",
                ));
            }
            saved.push((format, ClipboardData(duplicate)));
        }
    }

    fn check_code_and_formats(code: &str) -> io::Result<()> {
        let expected: Vec<u16> = code.encode_utf16().chain([0]).collect();
        let code_bytes = unsafe {
            std::slice::from_raw_parts(expected.as_ptr().cast::<u8>(), size_of_val(&expected[..]))
        };
        check_format(u32::from(CF_UNICODETEXT), code_bytes)?;
        for name in PRIVACY_FORMATS {
            let format = unsafe { RegisterClipboardFormatW(name) };
            check_format(format, &0_u32.to_ne_bytes())?;
        }
        Ok(())
    }

    fn check_format(format: u32, expected: &[u8]) -> io::Result<()> {
        // Only the synthetic clip is inspected. Windows owns the returned handle.
        let data = unsafe { GetClipboardData(format) };
        if data.is_null() || unsafe { GlobalSize(data) } < expected.len() {
            return Err(io::Error::other(
                "A synthetic clipboard format is missing or too small.",
            ));
        }
        let bytes = unsafe { GlobalLock(data).cast::<u8>() };
        if bytes.is_null() {
            return Err(io::Error::last_os_error());
        }
        let matches = unsafe { std::slice::from_raw_parts(bytes, expected.len()) } == expected;
        unsafe { GlobalUnlock(data) };
        if !matches {
            return Err(io::Error::other(
                "A synthetic clipboard format contains the wrong value.",
            ));
        }
        Ok(())
    }
}
