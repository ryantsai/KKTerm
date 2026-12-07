//! Title-bar setup for the main window. KKTerm uses a custom React-painted title
//! bar. On Windows/Linux system decorations are removed entirely (and Win11
//! rounded corners are reinstated via DwmSetWindowAttribute). On macOS the native
//! traffic-light controls are kept via the overlay title-bar style applied at
//! window-build time, so decorations must NOT be stripped here.

pub fn apply_title_bar_mode<R: tauri::Runtime>(window: &tauri::WebviewWindow<R>) {
    #[cfg(not(target_os = "macos"))]
    if let Err(error) = window.set_decorations(false) {
        eprintln!("title-bar mode: set_decorations failed: {error}");
    }

    apply_main_window_backdrop(window);
    neutralize_drag_resize_focus(window);
    install_syscommand_normalizer(window);
}

/// Normalizes Windows `WM_SYSCOMMAND` wParam values before `tao` inspects them.
/// Windows reserves the low 4 bits of `wParam` for internal system flags, but
/// `tao 0.37.3` compares `wparam.0 == SC_RESTORE` / `SC_MINIMIZE` without
/// masking `& 0xFFF0`, which can leave `WindowFlags::MINIMIZED` stale. Clear
/// those bits only for `SC_MINIMIZE` and `SC_RESTORE` so commands that rely on
/// low-bit metadata (`SC_MOVE`, `SC_SIZE`, `SC_KEYMENU`) are untouched.
pub(crate) fn normalize_syscommand_wparam(raw: usize) -> usize {
    const SC_MINIMIZE_CMD: usize = 0xF020;
    const SC_RESTORE_CMD: usize = 0xF120;
    let masked = raw & 0xFFF0;
    if masked == SC_MINIMIZE_CMD || masked == SC_RESTORE_CMD {
        masked
    } else {
        raw
    }
}

#[cfg(target_os = "windows")]
const MAIN_WINDOW_SYSCOMMAND_SUBCLASS_ID: usize = 0x4B4B_5343;

#[cfg(target_os = "windows")]
unsafe extern "system" fn syscommand_normalizer_proc(
    hwnd: windows::Win32::Foundation::HWND,
    msg: u32,
    wparam: windows::Win32::Foundation::WPARAM,
    lparam: windows::Win32::Foundation::LPARAM,
    subclass_id: usize,
    _ref_data: usize,
) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::Foundation::WPARAM;
    use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass};
    use windows::Win32::UI::WindowsAndMessaging::{WM_NCDESTROY, WM_SYSCOMMAND};

    if msg == WM_SYSCOMMAND {
        let normalized = normalize_syscommand_wparam(wparam.0);
        if normalized != wparam.0 {
            return unsafe { DefSubclassProc(hwnd, msg, WPARAM(normalized), lparam) };
        }
    } else if msg == WM_NCDESTROY {
        unsafe {
            let _ = RemoveWindowSubclass(hwnd, Some(syscommand_normalizer_proc), subclass_id);
        }
    }

    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}

#[cfg(target_os = "windows")]
fn install_syscommand_normalizer<R: tauri::Runtime>(window: &tauri::WebviewWindow<R>) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Shell::SetWindowSubclass;

    let hwnd = match window.hwnd() {
        Ok(handle) => HWND(handle.0 as *mut _),
        Err(_) => return,
    };

    unsafe {
        let _ = SetWindowSubclass(
            hwnd,
            Some(syscommand_normalizer_proc),
            MAIN_WINDOW_SYSCOMMAND_SUBCLASS_ID,
            0,
        );
    }
}

#[cfg(not(target_os = "windows"))]
fn install_syscommand_normalizer<R: tauri::Runtime>(_window: &tauri::WebviewWindow<R>) {}

// An undecorated, resizable window makes tauri-runtime-wry attach a focusable
// child window (class/title "TAURI_DRAG_RESIZE_WINDOW") that proxies edge-resize
// hit-testing. It is created without WS_EX_NOACTIVATE, so it can hold the Win32
// keyboard focus; once it does, it becomes the frame's saved focus target and
// the OS restores focus to it — not the WebView2 content — every time the app is
// re-activated (minimize/restore, Alt+Tab). The terminal then keeps DOM focus
// yet never receives WM_KEYDOWN. A window with a native title bar has no such
// child, which is why it restores focus correctly. Mark the helper
// non-activating so it can never become the focus target; resize hit-testing
// (WM_NCHITTEST / WM_NCLBUTTONDOWN, which it forwards to the parent) is
// unaffected because that path does not require focus or activation.
#[cfg(target_os = "windows")]
fn neutralize_drag_resize_focus<R: tauri::Runtime>(window: &tauri::WebviewWindow<R>) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        GW_CHILD, GW_HWNDNEXT, GWL_EXSTYLE, GetWindow, GetWindowLongPtrW, GetWindowTextW,
        SetWindowLongPtrW, WS_EX_NOACTIVATE,
    };

    let parent = match window.hwnd() {
        Ok(handle) => HWND(handle.0 as *mut _),
        Err(_) => return,
    };

    unsafe {
        let mut child = match GetWindow(parent, GW_CHILD) {
            Ok(hwnd) => hwnd,
            Err(_) => return,
        };
        loop {
            let mut text = [0u16; 32];
            let len = GetWindowTextW(child, &mut text);
            if len > 0
                && String::from_utf16_lossy(&text[..len as usize]) == "TAURI_DRAG_RESIZE_WINDOW"
            {
                let ex_style = GetWindowLongPtrW(child, GWL_EXSTYLE);
                let next = ex_style | WS_EX_NOACTIVATE.0 as isize;
                if next != ex_style {
                    SetWindowLongPtrW(child, GWL_EXSTYLE, next);
                }
                break;
            }
            match GetWindow(child, GW_HWNDNEXT) {
                Ok(next) => child = next,
                Err(_) => break,
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn neutralize_drag_resize_focus<R: tauri::Runtime>(_window: &tauri::WebviewWindow<R>) {}

#[cfg(target_os = "windows")]
pub fn apply_main_window_backdrop<R: tauri::Runtime>(window: &tauri::WebviewWindow<R>) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Dwm::{
        DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
    };

    let hwnd = match window.hwnd() {
        Ok(handle) => HWND(handle.0 as *mut _),
        Err(error) => {
            eprintln!("window backdrop: failed to obtain HWND: {error}");
            return;
        }
    };

    let preference: i32 = DWMWCP_ROUND.0;

    unsafe {
        if let Err(error) = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &preference as *const _ as *const _,
            std::mem::size_of::<i32>() as u32,
        ) {
            eprintln!("window backdrop: rounded corners failed: {error}");
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub fn apply_main_window_backdrop<R: tauri::Runtime>(_window: &tauri::WebviewWindow<R>) {}

#[cfg(test)]
mod tests {
    use super::normalize_syscommand_wparam;

    #[test]
    fn normalize_syscommand_masks_low_bits_for_minimize_and_restore() {
        assert_eq!(normalize_syscommand_wparam(0xF020), 0xF020);
        assert_eq!(normalize_syscommand_wparam(0xF020 | 0x0002), 0xF020);
        assert_eq!(normalize_syscommand_wparam(0xF020 | 0x000F), 0xF020);
        assert_eq!(normalize_syscommand_wparam(0xF120), 0xF120);
        assert_eq!(normalize_syscommand_wparam(0xF120 | 0x0002), 0xF120);
        assert_eq!(normalize_syscommand_wparam(0xF120 | 0x000F), 0xF120);
    }

    #[test]
    fn normalize_syscommand_preserves_low_bits_for_other_commands() {
        // SC_MOVE (0xF010), SC_SIZE (0xF000), SC_KEYMENU (0xF100), SC_CLOSE (0xF060)
        assert_eq!(normalize_syscommand_wparam(0xF010 | 0x0002), 0xF012);
        assert_eq!(normalize_syscommand_wparam(0xF000 | 0x0008), 0xF008);
        assert_eq!(normalize_syscommand_wparam(0xF100 | 0x0001), 0xF101);
        assert_eq!(normalize_syscommand_wparam(0xF060), 0xF060);
    }
}
