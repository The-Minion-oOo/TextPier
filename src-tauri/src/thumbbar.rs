#[cfg(windows)]
pub use native::{Native, button_created_message, clicked, run, start};

#[cfg(any(windows, test))]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Face {
    Pause,
    Resume,
    Compact,
    Normal,
}

#[cfg(any(windows, test))]
impl Face {
    fn label(self) -> &'static str {
        match self {
            Self::Pause => "pause_hour",
            Self::Resume => "resume_notifications",
            Self::Compact => "compact",
            Self::Normal => "normal_window",
        }
    }
}

#[cfg(any(windows, test))]
fn faces(paused: bool, compact: bool) -> [Face; 2] {
    [
        if paused { Face::Resume } else { Face::Pause },
        if compact { Face::Normal } else { Face::Compact },
    ]
}

pub fn refresh(app: &tauri::AppHandle) {
    #[cfg(windows)]
    {
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || crate::tray_theme::refresh_thumbbars(&handle));
    }
    #[cfg(not(windows))]
    let _ = app;
}

#[cfg(windows)]
mod native {
    use std::{
        cell::RefCell,
        ffi::c_void,
        sync::{Once, OnceLock},
    };

    use jiff::Timestamp;
    use tauri::{AppHandle, Manager};
    use windows::{
        Win32::{
            Foundation::HWND,
            System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
            UI::{
                Shell::{
                    ITaskbarList3, THB_FLAGS, THB_ICON, THB_TOOLTIP, THBF_ENABLED, THBN_CLICKED,
                    THUMBBUTTON, TaskbarList,
                },
                WindowsAndMessaging::HICON,
            },
        },
        core::{Error, Result, w},
    };
    use windows_sys::Win32::{
        Graphics::Gdi::{
            BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateDIBSection, DIB_RGB_COLORS,
            DeleteObject, HBITMAP,
        },
        UI::{
            HiDpi::GetDpiForWindow,
            WindowsAndMessaging::{
                CreateIconIndirect, DestroyIcon, ICONINFO, RegisterWindowMessageW,
            },
        },
    };

    use super::{Face, faces};
    use crate::{
        accounts::Account,
        locale::Locale,
        placement,
        quiet::{self, Pause},
        settings::SettingsStore,
        tray,
        tray_theme::TrayTheme,
    };

    const PAUSE_BUTTON: u16 = 0x5410;
    const COMPACT_BUTTON: u16 = 0x5411;
    static FAILED: Once = Once::new();

    fn report(error: &Error) {
        let code = error.code().0;
        FAILED.call_once(|| log::warn!("Could not update the taskbar preview buttons: {code:#x}"));
    }

    pub fn button_created_message() -> u32 {
        static MESSAGE: OnceLock<u32> = OnceLock::new();
        *MESSAGE.get_or_init(|| {
            // Explorer sends this message whenever it creates a window's taskbar button.
            let message = unsafe { RegisterWindowMessageW(w!("TaskbarButtonCreated").as_ptr()) };
            if message == 0 {
                report(&Error::from_thread());
            }
            message
        })
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub enum Click {
        Pause,
        Compact,
    }

    pub fn clicked(wparam: usize) -> Option<Click> {
        if ((wparam >> 16) & 0xffff) as u32 != THBN_CLICKED {
            return None;
        }
        match wparam as u16 {
            PAUSE_BUTTON => Some(Click::Pause),
            COMPACT_BUTTON => Some(Click::Compact),
            _ => None,
        }
    }

    pub fn run(app: &AppHandle, account: Account, click: Click) {
        match click {
            Click::Pause => {
                let now = quiet::local_now();
                if let (Some(settings), Some(end)) = (
                    app.try_state::<SettingsStore>(),
                    quiet::pause_end(&now, Pause::Hour),
                ) {
                    settings.toggle_active_pause(quiet::unix_seconds(now.timestamp()), end);
                    tray::pause_changed(app);
                }
            }
            Click::Compact => {
                if let Some(window) = account.window(app)
                    && placement::toggle_compact(&window).is_err()
                {
                    FAILED.call_once(|| {
                        log::warn!("Could not change compact mode from the taskbar preview.")
                    });
                }
            }
        }
    }

    fn paused(app: &AppHandle) -> bool {
        let now = quiet::unix_seconds(Timestamp::now());
        app.try_state::<SettingsStore>().is_some_and(|settings| {
            quiet::active_pause(now, settings.quiet_preferences().paused_until).is_some()
        })
    }

    pub fn start(app: &AppHandle) {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let mut previous = paused(&app);
            let mut tick = tokio::time::interval(std::time::Duration::from_secs(1));
            tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                tick.tick().await;
                let current = paused(&app);
                if current != previous {
                    previous = current;
                    let handle = app.clone();
                    if app
                        .run_on_main_thread(move || tray::pause_changed(&handle))
                        .is_err()
                    {
                        break;
                    }
                }
            }
        });
    }

    #[derive(Clone, Copy, Eq, PartialEq)]
    struct Visual {
        faces: [Face; 2],
        theme: TrayTheme,
        size: usize,
    }

    #[derive(Default)]
    struct Applied {
        available: bool,
        present: bool,
        visual: Option<Visual>,
        icons: Option<[Icon; 2]>,
    }

    #[derive(Default)]
    pub struct Native(RefCell<Applied>);

    impl Native {
        pub fn taskbar_created(&self, app: &AppHandle, account: Account, hwnd: HWND) {
            if let Ok(mut applied) = self.0.try_borrow_mut() {
                applied.available = true;
                applied.present = false;
                applied.visual = None;
            }
            self.refresh(app, account, hwnd);
        }

        pub fn refresh(&self, app: &AppHandle, account: Account, hwnd: HWND) {
            let Ok(mut applied) = self.0.try_borrow_mut() else {
                return;
            };
            if !applied.available {
                return;
            }
            let compact = app
                .try_state::<SettingsStore>()
                .is_some_and(|settings| settings.window_preferences(account).compact);
            // Match the small taskbar icons at 100% and 125% scaling.
            let dpi = unsafe { GetDpiForWindow(hwnd.0) };
            let visual = Visual {
                faces: faces(paused(app), compact),
                theme: TrayTheme::current(),
                size: if dpi >= 120 { 20 } else { 16 },
            };
            if applied.visual == Some(visual) {
                return;
            }
            match update(hwnd, visual, applied.present) {
                Ok(icons) => {
                    applied.present = true;
                    applied.visual = Some(visual);
                    // Keep the previous handles alive until Explorer accepts the replacements.
                    drop(applied.icons.replace(icons));
                }
                Err(error) => report(&error),
            }
        }
    }

    fn update(hwnd: HWND, visual: Visual, present: bool) -> Result<[Icon; 2]> {
        let [pause, compact] = visual.faces;
        let pause_icon = Icon::new(pause, visual.theme, visual.size)?;
        let compact_icon = Icon::new(compact, visual.theme, visual.size)?;
        let buttons = [
            button(PAUSE_BUTTON, pause, &pause_icon),
            button(COMPACT_BUTTON, compact, &compact_icon),
        ];
        // The window thread owns the taskbar interface.
        unsafe {
            let taskbar: ITaskbarList3 =
                CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER)?;
            taskbar.HrInit()?;
            if present {
                taskbar.ThumbBarUpdateButtons(hwnd, &buttons)
            } else {
                // Explorer may have kept the toolbar when a hidden window was shown again.
                taskbar
                    .ThumbBarAddButtons(hwnd, &buttons)
                    .or_else(|_| taskbar.ThumbBarUpdateButtons(hwnd, &buttons))
            }?;
        }
        Ok([pause_icon, compact_icon])
    }

    fn button(id: u16, face: Face, icon: &Icon) -> THUMBBUTTON {
        let mut tip = [0; 260];
        for (slot, character) in tip[..259]
            .iter_mut()
            .zip(Locale::current().text(face.label()).encode_utf16())
        {
            *slot = character;
        }
        THUMBBUTTON {
            dwMask: THB_ICON | THB_TOOLTIP | THB_FLAGS,
            iId: u32::from(id),
            hIcon: icon.0,
            szTip: tip,
            dwFlags: THBF_ENABLED,
            ..Default::default()
        }
    }

    struct Bitmap(HBITMAP);

    impl Drop for Bitmap {
        fn drop(&mut self) {
            // The bitmaps are local to this call and are copied by CreateIconIndirect.
            unsafe {
                DeleteObject(self.0.cast());
            }
        }
    }

    struct Icon(HICON);

    impl Icon {
        fn new(face: Face, theme: TrayTheme, size: usize) -> Result<Self> {
            let (pixels, mask) = raster(face, theme, size);
            let edge = size as i32;
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: edge,
                    biHeight: -edge,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut::<c_void>();
            // The DIB has one BGRA word per pixel and accepts a top-down buffer.
            let color = unsafe {
                CreateDIBSection(
                    std::ptr::null_mut(),
                    &info,
                    DIB_RGB_COLORS,
                    &mut bits,
                    std::ptr::null_mut(),
                    0,
                )
            };
            if color.is_null() {
                return Err(Error::from_thread());
            }
            let color = Bitmap(color);
            if bits.is_null() {
                return Err(Error::from_thread());
            }
            unsafe {
                std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits.cast(), pixels.len());
            }
            let mask = unsafe { CreateBitmap(edge, edge, 1, 1, mask.as_ptr().cast()) };
            if mask.is_null() {
                return Err(Error::from_thread());
            }
            let mask = Bitmap(mask);
            let info = ICONINFO {
                fIcon: 1,
                hbmMask: mask.0,
                hbmColor: color.0,
                ..Default::default()
            };
            let icon = HICON(unsafe { CreateIconIndirect(&info) });
            if icon.0.is_null() {
                return Err(Error::from_thread());
            }
            Ok(Self(icon))
        }
    }

    impl Drop for Icon {
        fn drop(&mut self) {
            // Each handle was created above and is owned by this value.
            unsafe {
                DestroyIcon(self.0.0);
            }
        }
    }

    fn raster(face: Face, theme: TrayTheme, size: usize) -> (Vec<u32>, Vec<u8>) {
        let color = match theme {
            TrayTheme::Light => 0xff252930,
            TrayTheme::Dark => 0xfff3f4f6,
        };
        let stride = size.div_ceil(16) * 2;
        let mut pixels = vec![0; size * size];
        let mut mask = vec![0xff; stride * size];
        for (index, pixel) in pixels.iter_mut().enumerate() {
            let x = index % size;
            let y = index / size;
            if filled(face, x * 16 / size, y * 16 / size) {
                *pixel = color;
                mask[(size - 1 - y) * stride + x / 8] &= !(0x80 >> (x % 8));
            }
        }
        (pixels, mask)
    }

    fn filled(face: Face, x: usize, y: usize) -> bool {
        match face {
            Face::Pause => (3..=12).contains(&y) && ((4..=6).contains(&x) || (9..=11).contains(&x)),
            Face::Resume => (5..=12).contains(&x) && y.abs_diff(8) <= (13 - x) * 5 / 8,
            Face::Compact => window_outline(x, y, 6, 6, 13, 12),
            Face::Normal => window_outline(x, y, 2, 3, 13, 12),
        }
    }

    fn window_outline(
        x: usize,
        y: usize,
        left: usize,
        top: usize,
        right: usize,
        bottom: usize,
    ) -> bool {
        (left..=right).contains(&x)
            && (top..=bottom).contains(&y)
            && (x == left || x == right || y == top || y == bottom || y == top + 2)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn routes_only_thumbnail_button_commands() {
            let notification = (THBN_CLICKED as usize) << 16;
            assert_eq!(
                clicked(notification | usize::from(PAUSE_BUTTON)),
                Some(Click::Pause)
            );
            assert_eq!(
                clicked(notification | usize::from(COMPACT_BUTTON)),
                Some(Click::Compact)
            );
            assert_eq!(clicked(notification), None);
            assert_eq!(clicked(usize::from(PAUSE_BUTTON)), None);
        }

        #[test]
        fn icons_have_distinct_shapes_and_work_at_both_sizes() -> Result<()> {
            let all = [Face::Pause, Face::Resume, Face::Compact, Face::Normal];
            for size in [16, 20] {
                let images = all.map(|face| raster(face, TrayTheme::Light, size).0);
                for (index, (face, image)) in all.into_iter().zip(&images).enumerate() {
                    assert!(image.contains(&0));
                    assert!(image.iter().any(|pixel| *pixel != 0));
                    assert!(!images[..index].contains(image));
                    assert_ne!(raster(face, TrayTheme::Dark, size).0, *image);
                    let _ = Icon::new(face, TrayTheme::Light, size)?;
                }
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Face::*;

    #[test]
    fn labels_describe_the_next_action_for_every_state() {
        for (paused, compact, expected, labels) in [
            (false, false, [Pause, Compact], ["pause_hour", "compact"]),
            (
                false,
                true,
                [Pause, Normal],
                ["pause_hour", "normal_window"],
            ),
            (
                true,
                false,
                [Resume, Compact],
                ["resume_notifications", "compact"],
            ),
            (
                true,
                true,
                [Resume, Normal],
                ["resume_notifications", "normal_window"],
            ),
        ] {
            let shown = faces(paused, compact);
            assert_eq!(shown, expected);
            assert_eq!(shown.map(Face::label), labels);
        }
    }
}
