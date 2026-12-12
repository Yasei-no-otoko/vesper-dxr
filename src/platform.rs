//! Small Win32 helpers for the VESPER player.

use std::{cell::Cell, mem, ptr, sync::Once};

use windows::{
    core::{Error, Result, BOOL, HRESULT, PCWSTR, PSTR},
    Win32::{
        Foundation::{HWND, LPARAM, RECT, WPARAM},
        Graphics::Gdi::{
            EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW,
        },
        Media::Audio::{
            waveOutClose, waveOutOpen, waveOutPrepareHeader, waveOutReset, waveOutUnprepareHeader,
            waveOutWrite, HWAVEOUT, WAVEFORMATEX, WAVEHDR, WAVE_FORMAT_PCM, WAVE_MAPPER,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::{
            AdjustWindowRectEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
            PeekMessageW, PostQuitMessage, RegisterClassW, ShowWindow, TranslateMessage, MSG,
            PM_REMOVE, SW_SHOWNORMAL, WM_CLOSE, WM_DESTROY, WM_KEYDOWN, WM_QUIT, WNDCLASSW,
            WS_OVERLAPPEDWINDOW, WS_POPUP,
        },
    },
};

const SAMPLE_RATE: u32 = 44_100;
const CLASS_NAME: &[u16] = &[
    b'V' as u16,
    b'E' as u16,
    b'S' as u16,
    b'P' as u16,
    b'E' as u16,
    b'R' as u16,
    b'W' as u16,
    b'i' as u16,
    b'n' as u16,
    b'd' as u16,
    b'o' as u16,
    b'w' as u16,
    0,
];
static DPI_AWARENESS: Once = Once::new();

// -4 is DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2.
#[link(name = "user32")]
unsafe extern "system" {
    fn SetProcessDpiAwarenessContext(value: *mut core::ffi::c_void) -> BOOL;
    fn GetDpiForSystem() -> u32;
    fn AdjustWindowRectExForDpi(
        rect: *mut RECT,
        style: windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE,
        has_menu: BOOL,
        ex_style: windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE,
        dpi: u32,
    ) -> BOOL;
}

#[link(name = "shcore")]
unsafe extern "system" {
    fn GetDpiForMonitor(
        monitor: HMONITOR,
        dpi_type: i32,
        dpi_x: *mut u32,
        dpi_y: *mut u32,
    ) -> HRESULT;
}

fn enable_per_monitor_dpi_awareness() {
    DPI_AWARENESS.call_once(|| unsafe {
        let _ = SetProcessDpiAwarenessContext((-4isize) as *mut core::ffi::c_void);
    });
}

/// Expands a client-area rectangle with the best DPI-specific API available.
/// This is called after selecting per-monitor-v2 process awareness and before
/// the window is created, so the requested dimensions remain physical pixels.
unsafe fn adjust_rect_for_current_dpi(
    rect: *mut RECT,
    style: windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE,
    dpi: u32,
) -> Result<()> {
    let dpi = if dpi == 0 { GetDpiForSystem() } else { dpi };
    if dpi != 0 && AdjustWindowRectExForDpi(rect, style, BOOL(0), Default::default(), dpi).as_bool()
    {
        return Ok(());
    }

    AdjustWindowRectEx(rect, style, false, Default::default())
}

#[derive(Clone, Copy)]
struct MonitorPlacement {
    rect: RECT,
    dpi: u32,
}

struct MonitorSearch {
    display: u32,
    selected: Option<MonitorPlacement>,
}

unsafe extern "system" fn find_monitor(
    monitor: HMONITOR,
    _dc: HDC,
    _clip: *mut RECT,
    data: LPARAM,
) -> BOOL {
    let search = &mut *(data.0 as *mut MonitorSearch);
    if search.selected.is_some() {
        return BOOL(1);
    }

    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = mem::size_of::<MONITORINFOEXW>() as u32;
    if !GetMonitorInfoW(
        monitor,
        (&mut info as *mut MONITORINFOEXW).cast::<MONITORINFO>(),
    )
    .as_bool()
    {
        return BOOL(1);
    }

    let chosen = if search.display == 0 {
        info.monitorInfo.dwFlags & 1 != 0 // MONITORINFOF_PRIMARY
    } else {
        let nul = info
            .szDevice
            .iter()
            .position(|c| *c == 0)
            .unwrap_or(info.szDevice.len());
        let device = String::from_utf16_lossy(&info.szDevice[..nul]);
        device == format!("\\\\.\\DISPLAY{}", search.display)
    };
    if chosen {
        let mut dpi_x = 0;
        let mut dpi_y = 0;
        // MDT_EFFECTIVE_DPI is zero. Fall back to the system DPI if this call
        // fails on an older driver or display stack.
        let dpi_result = GetDpiForMonitor(monitor, 0, &mut dpi_x, &mut dpi_y);
        search.selected = Some(MonitorPlacement {
            rect: info.monitorInfo.rcMonitor,
            dpi: if dpi_result.0 >= 0 { dpi_x } else { 0 },
        });
    }
    BOOL(1)
}

fn monitor_placement(display: u32) -> Result<MonitorPlacement> {
    let mut search = MonitorSearch {
        display,
        selected: None,
    };
    let ok = unsafe {
        EnumDisplayMonitors(
            None,
            None,
            Some(find_monitor),
            LPARAM((&mut search as *mut MonitorSearch) as isize),
        )
    };
    if !ok.as_bool() {
        return Err(Error::from_thread());
    }
    search
        .selected
        .ok_or_else(|| Error::from(HRESULT::from_win32(1168)))
}

fn mm_result(code: u32, operation: &'static str) -> Error {
    Error::new(HRESULT::from_win32(code), operation)
}

/// Owns a single queued stereo 16-bit PCM waveOut buffer.
pub struct Music {
    device: HWAVEOUT,
    header: Box<WAVEHDR>,
    // The header points into this allocation, so retain it until unprepare.
    _samples: Vec<i16>,
    prepared: bool,
}

/// Starts playback of stereo 16-bit PCM at 44.1 kHz.
pub fn play(samples: Vec<i16>) -> Result<Music> {
    if samples.is_empty() || !samples.len().is_multiple_of(2) {
        return Err(Error::from(HRESULT(0x8007_0057u32 as i32)));
    }
    let byte_len = samples
        .len()
        .checked_mul(mem::size_of::<i16>())
        .and_then(|n| u32::try_from(n).ok())
        .ok_or_else(|| Error::from(HRESULT(0x8007_0057u32 as i32)))?;

    let format = WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM as u16,
        nChannels: 2,
        nSamplesPerSec: SAMPLE_RATE,
        nAvgBytesPerSec: SAMPLE_RATE * 4,
        nBlockAlign: 4,
        wBitsPerSample: 16,
        cbSize: 0,
    };
    let mut device = HWAVEOUT(ptr::null_mut());
    let status = unsafe {
        waveOutOpen(
            Some(&mut device),
            WAVE_MAPPER,
            &format,
            None,
            None,
            Default::default(),
        )
    };
    if status != 0 {
        return Err(mm_result(status, "waveOutOpen failed"));
    }

    let mut samples = samples;
    let mut header = Box::new(WAVEHDR {
        lpData: PSTR(samples.as_mut_ptr().cast()),
        dwBufferLength: byte_len,
        ..Default::default()
    });

    let status =
        unsafe { waveOutPrepareHeader(device, &mut *header, mem::size_of::<WAVEHDR>() as u32) };
    if status != 0 {
        unsafe { waveOutClose(device) };
        return Err(mm_result(status, "waveOutPrepareHeader failed"));
    }

    let status = unsafe { waveOutWrite(device, &mut *header, mem::size_of::<WAVEHDR>() as u32) };
    if status != 0 {
        unsafe {
            waveOutReset(device);
            waveOutUnprepareHeader(device, &mut *header, mem::size_of::<WAVEHDR>() as u32);
            waveOutClose(device);
        }
        return Err(mm_result(status, "waveOutWrite failed"));
    }

    Ok(Music {
        device,
        header,
        _samples: samples,
        prepared: true,
    })
}

impl Drop for Music {
    fn drop(&mut self) {
        unsafe {
            // waveOutReset returns queued buffers to the caller before their
            // backing allocation is released.
            waveOutReset(self.device);
            if self.prepared {
                waveOutUnprepareHeader(
                    self.device,
                    &mut *self.header,
                    mem::size_of::<WAVEHDR>() as u32,
                );
                self.prepared = false;
            }
            waveOutClose(self.device);
        }
    }
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> windows::Win32::Foundation::LRESULT {
    match message {
        WM_DESTROY => {
            PostQuitMessage(0);
            windows::Win32::Foundation::LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, message, wparam, lparam),
    }
}

/// A hidden Win32 window suitable as a Direct3D 12 swap-chain target.
pub struct Window {
    hwnd: HWND,
    fullscreen: bool,
    closed: Cell<bool>,
}

impl Window {
    /// Creates a centered hidden window on the selected display. Display 0 is
    /// the primary monitor; display 1 selects `\\.\DISPLAY1`, display 2
    /// selects `\\.\DISPLAY2`, and so on. Fullscreen covers the selected
    /// monitor's exact physical bounds. Width and height specify the exact
    /// physical client area in windowed mode.
    pub fn new(width: u32, height: u32, fullscreen: bool, display: u32) -> Result<Self> {
        enable_per_monitor_dpi_awareness();
        let monitor = monitor_placement(display)?;
        let monitor_width = monitor.rect.right - monitor.rect.left;
        let monitor_height = monitor.rect.bottom - monitor.rect.top;
        let instance = unsafe { GetModuleHandleW(None)? };
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance.into(),
            lpszClassName: PCWSTR(CLASS_NAME.as_ptr()),
            ..Default::default()
        };
        unsafe {
            // Re-registering the same class is harmless; CreateWindowExW below
            // reports any genuine registration/window creation failure.
            RegisterClassW(&class);
        }

        let (style, x, y, outer_width, outer_height) = if fullscreen {
            (
                WS_POPUP,
                monitor.rect.left,
                monitor.rect.top,
                monitor_width,
                monitor_height,
            )
        } else {
            let style = WS_OVERLAPPEDWINDOW;
            let mut rect = RECT {
                left: 0,
                top: 0,
                right: width.min(i32::MAX as u32) as i32,
                bottom: height.min(i32::MAX as u32) as i32,
            };
            unsafe { adjust_rect_for_current_dpi(&mut rect, style, monitor.dpi)? };
            let w = rect.right - rect.left;
            let h = rect.bottom - rect.top;
            (
                style,
                monitor.rect.left + (monitor_width - w) / 2,
                monitor.rect.top + (monitor_height - h) / 2,
                w,
                h,
            )
        };

        let hwnd = unsafe {
            CreateWindowExW(
                Default::default(),
                PCWSTR(CLASS_NAME.as_ptr()),
                PCWSTR(CLASS_NAME.as_ptr()),
                style,
                x,
                y,
                outer_width,
                outer_height,
                None,
                None,
                Some(instance.into()),
                None,
            )?
        };

        Ok(Self {
            hwnd,
            fullscreen,
            closed: Cell::new(false),
        })
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    pub fn show(&self) {
        let _ = unsafe { ShowWindow(self.hwnd, SW_SHOWNORMAL) };
        if self.fullscreen {
            unsafe { windows::Win32::UI::WindowsAndMessaging::ShowCursor(false) };
        }
    }

    /// Processes all pending messages without blocking; returns false after
    /// Escape or a window close request.
    pub fn pump(&self) -> bool {
        if self.closed.get() {
            return false;
        }
        let mut message = MSG::default();
        while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
            if message.message == WM_QUIT
                || (message.hwnd == self.hwnd
                    && ((message.message == WM_KEYDOWN && message.wParam.0 as u32 == 0x1b)
                        || message.message == WM_CLOSE))
            {
                self.closed.set(true);
                unsafe { PostQuitMessage(0) };
                return false;
            }
            unsafe {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
        true
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        if self.fullscreen {
            unsafe { windows::Win32::UI::WindowsAndMessaging::ShowCursor(true) };
        }
        if !self.hwnd.0.is_null() {
            unsafe { DestroyWindow(self.hwnd) }.ok();
            self.hwnd = HWND(ptr::null_mut());
        }
    }
}
