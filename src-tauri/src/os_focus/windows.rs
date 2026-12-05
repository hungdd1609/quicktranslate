use std::ffi::c_void;
use std::mem::size_of;
use std::ptr;
use std::thread;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, HWND};
use windows_sys::Win32::Security::{
    GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentThreadId, OpenProcess, OpenProcessToken,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AttachThreadInput, GetForegroundWindow, GetWindowThreadProcessId, SetForegroundWindow,
};

use crate::error::AppError;
use crate::os_focus::TargetWindowHandle;

const FOCUS_RESTORE_TIMEOUT: Duration = Duration::from_millis(150);
const FOCUS_POLL_INTERVAL: Duration = Duration::from_millis(15);

fn is_token_elevated(token: HANDLE) -> bool {
    let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
    let mut return_len: u32 = 0;
    // SAFETY: `token` is a valid open token handle and `elevation` is properly sized.
    let ok = unsafe {
        GetTokenInformation(
            token,
            TokenElevation,
            (&mut elevation as *mut TOKEN_ELEVATION).cast::<c_void>(),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut return_len,
        )
    };
    ok != 0 && elevation.TokenIsElevated != 0
}

fn is_current_process_elevated() -> bool {
    let mut token: HANDLE = ptr::null_mut();
    // SAFETY: `GetCurrentProcess` returns a pseudo-handle; `OpenProcessToken` populates `token`.
    let ok = unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) };
    if ok == 0 || token.is_null() {
        return false;
    }
    let elevated = is_token_elevated(token);
    unsafe {
        CloseHandle(token);
    }
    elevated
}

fn is_process_elevated(pid: u32) -> bool {
    // SAFETY: Opens target process with minimal `PROCESS_QUERY_LIMITED_INFORMATION` right.
    let proc_handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if proc_handle.is_null() {
        // Access denied when querying an elevated process from a standard user indicates UIPI elevation.
        return true;
    }

    let mut token: HANDLE = ptr::null_mut();
    let ok = unsafe { OpenProcessToken(proc_handle, TOKEN_QUERY, &mut token) };
    let elevated = if ok != 0 && !token.is_null() {
        let res = is_token_elevated(token);
        unsafe {
            CloseHandle(token);
        }
        res
    } else {
        true
    };

    unsafe {
        CloseHandle(proc_handle);
    }
    elevated
}

pub fn capture_target_window() -> Option<TargetWindowHandle> {
    // SAFETY: Standard Win32 `GetForegroundWindow` and `GetWindowThreadProcessId` queries.
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return None;
        }
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 || pid == std::process::id() {
            return None;
        }
        let target_elevated = is_process_elevated(pid);
        Some(TargetWindowHandle {
            hwnd: hwnd as isize,
            pid,
            target_elevated,
        })
    }
}

pub fn is_uipi_blocked(handle: &TargetWindowHandle) -> bool {
    handle.target_elevated && !is_current_process_elevated()
}

pub fn restore_target_window(handle: &TargetWindowHandle) -> Result<(), AppError> {
    let target_hwnd = handle.hwnd as HWND;
    // SAFETY: Restores foreground focus to previously captured `HWND` using `AttachThreadInput`
    // and `SetForegroundWindow`, detaching threads deterministically afterward.
    unsafe {
        let cur_thread = GetCurrentThreadId();
        let fg_hwnd = GetForegroundWindow();
        let fg_thread = if !fg_hwnd.is_null() {
            GetWindowThreadProcessId(fg_hwnd, ptr::null_mut())
        } else {
            0
        };
        let target_thread = GetWindowThreadProcessId(target_hwnd, ptr::null_mut());

        let attached_fg = fg_thread != 0 && fg_thread != cur_thread;
        if attached_fg {
            AttachThreadInput(cur_thread, fg_thread, 1);
        }
        let attached_target =
            target_thread != 0 && target_thread != cur_thread && target_thread != fg_thread;
        if attached_target {
            AttachThreadInput(cur_thread, target_thread, 1);
        }

        let _ = SetForegroundWindow(target_hwnd);

        if attached_target {
            AttachThreadInput(cur_thread, target_thread, 0);
        }
        if attached_fg {
            AttachThreadInput(cur_thread, fg_thread, 0);
        }

        let deadline = Instant::now() + FOCUS_RESTORE_TIMEOUT;
        while Instant::now() < deadline {
            if GetForegroundWindow() == target_hwnd {
                return Ok(());
            }
            thread::sleep(FOCUS_POLL_INTERVAL);
        }
    }

    tracing::warn!(
        pid = handle.pid,
        "windows_focus_restore_poll_timed_out"
    );
    Err(AppError::FocusOrPasteError(
        "Could not verify that the target window regained focus. Translation copied to clipboard — press Ctrl+V to paste."
            .into(),
    ))
}
