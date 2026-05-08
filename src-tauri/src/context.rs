//! Foreground-window context capture.
//!
//! Best-effort lookup of the active window's title and the owning process'
//! executable name. Sent to the LLM so it can disambiguate "this codebase"
//! style references in the dictation. Implementation is Windows-only;
//! non-Windows builds return an empty context (used during dev on macOS).

use crate::postprocess::PromptContext;

#[cfg(windows)]
pub fn capture() -> PromptContext {
    use windows::Win32::Foundation::{CloseHandle, MAX_PATH};
    use windows::Win32::System::ProcessStatus::GetModuleBaseNameW;
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId,
    };

    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return PromptContext::default();
        }

        // Window title.
        let len = GetWindowTextLengthW(hwnd);
        let title = if len > 0 {
            let mut buf = vec![0u16; (len as usize) + 1];
            let written = GetWindowTextW(hwnd, &mut buf);
            String::from_utf16_lossy(&buf[..written as usize])
        } else {
            String::new()
        };

        // Process executable name.
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let app_name = if pid != 0 {
            match OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ, false, pid) {
                Ok(handle) => {
                    let mut buf = vec![0u16; MAX_PATH as usize];
                    let n = GetModuleBaseNameW(handle, None, &mut buf);
                    let _ = CloseHandle(handle);
                    if n > 0 {
                        String::from_utf16_lossy(&buf[..n as usize])
                    } else {
                        String::new()
                    }
                }
                Err(_) => String::new(),
            }
        } else {
            String::new()
        };

        PromptContext {
            app_name,
            window_title: title,
        }
    }
}

#[cfg(not(windows))]
pub fn capture() -> PromptContext {
    PromptContext::default()
}
