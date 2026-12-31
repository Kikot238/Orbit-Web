use crate::{Event, enqueue};
use windows::{
    Win32::{
        Foundation::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
    core::{PCWSTR, Result, w},
};

pub const WAKE: u32 = WM_APP + 1;

pub fn create() -> Result<(HWND, HWND)> {
    unsafe {
        let instance = HINSTANCE(GetModuleHandleW(None)?.0);
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            lpszClassName: w!("OrbitFrame"),
            hInstance: instance,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            // MAKEINTRESOURCEW(1) identifies the embedded icon by its numeric ID.
            hIcon: LoadIconW(Some(instance), PCWSTR(std::ptr::without_provenance(1)))
                .unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassW(&class);
        let dpi = GetDpiForSystem() as i32;
        let width = (1220 * dpi / 96).min(GetSystemMetrics(SM_CXSCREEN) * 9 / 10);
        let height = (820 * dpi / 96).min(GetSystemMetrics(SM_CYSCREEN) * 86 / 100);
        let hwnd = CreateWindowExW(
            Default::default(),
            class.lpszClassName,
            w!("Orbit"),
            WS_POPUP
                | WS_THICKFRAME
                | WS_MINIMIZEBOX
                | WS_MAXIMIZEBOX
                | WS_SYSMENU
                | WS_CLIPCHILDREN,
            (GetSystemMetrics(SM_CXSCREEN) - width) / 2,
            (GetSystemMetrics(SM_CYSCREEN) - height) / 3,
            width,
            height,
            None,
            None,
            Some(instance),
            None,
        )?;
        // All web content lives inside a clipped sibling above the browser controls.
        let content = CreateWindowExW(
            Default::default(),
            w!("STATIC"),
            None,
            WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
            0,
            0,
            0,
            0,
            Some(hwnd),
            None,
            Some(instance),
            None,
        )?;
        Ok((hwnd, content))
    }
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_TIMER if wp.0 == crate::clipboard::TIMER => {
                crate::clipboard::expire(hwnd, false);
                LRESULT(0)
            }
            WM_CLOSE => {
                crate::clipboard::expire(hwnd, true);
                DefWindowProcW(hwnd, msg, wp, lp)
            }
            WM_ACTIVATEAPP if wp.0 == 0 => {
                enqueue(hwnd, Event::Lock);
                DefWindowProcW(hwnd, msg, wp, lp)
            }
            WM_TIMER if wp.0 == 1 => {
                enqueue(hwnd, Event::Maintenance);
                LRESULT(0)
            }
            WM_NCCALCSIZE if wp.0 != 0 => {
                // Retain the system resize borders while replacing the title bar with tabs.
                let rect = lp.0 as *mut RECT;
                let top = (*rect).top;
                DefWindowProcW(hwnd, msg, wp, lp);
                (*rect).top = top
                    + if IsZoomed(hwnd).as_bool() {
                        let dpi = GetDpiForWindow(hwnd);
                        GetSystemMetricsForDpi(SM_CYFRAME, dpi)
                            + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi)
                    } else {
                        1
                    };
                LRESULT(0)
            }
            WM_GETMINMAXINFO => {
                let info = &mut *(lp.0 as *mut MINMAXINFO);
                let dpi = GetDpiForWindow(hwnd) as i32;
                info.ptMinTrackSize = POINT {
                    x: 640 * dpi / 96,
                    y: 440 * dpi / 96,
                };
                LRESULT(0)
            }
            WM_DPICHANGED => {
                let r = &*(lp.0 as *const RECT);
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                LRESULT(0)
            }
            WM_SIZE | WM_MOVE => {
                enqueue(hwnd, Event::Layout);
                LRESULT(0)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}
