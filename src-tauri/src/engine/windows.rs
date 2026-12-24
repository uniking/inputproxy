use super::{FocusObservation, InjectionError, InjectionOutcome, PlatformEngine};
use crate::protocol::{now_ms, InjectionStrategy};
use std::mem::size_of;
use std::path::Path;
use std::sync::Mutex;
use std::thread;
use std::time::Duration;
use windows::core::{Interface, PWSTR};
use windows::Win32::Foundation::{CloseHandle, GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationValuePattern, UIA_DocumentControlTypeId,
    UIA_EditControlTypeId, UIA_TextPatternId, UIA_ValuePatternId,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetLastInputInfo, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS,
    KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, LASTINPUTINFO, VIRTUAL_KEY, VK_CONTROL, VK_RETURN, VK_V,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetGUIThreadInfo, GetWindowTextW, GetWindowThreadProcessId,
    GUITHREADINFO, GUI_CARETBLINKING,
};

const CF_UNICODETEXT: u32 = 13;
const AUTO_SENDINPUT_MAX_CHARS: usize = 40;

pub struct WindowsEngine {
    clipboard_lock: Mutex<()>,
}

impl WindowsEngine {
    pub fn new() -> Self {
        Self {
            clipboard_lock: Mutex::new(()),
        }
    }
}

impl PlatformEngine for WindowsEngine {
    fn detect_focus(&self) -> FocusObservation {
        let now = now_ms();
        let last_active_ms = compute_last_active_ms(now);

        let hwnd = unsafe { GetForegroundWindow() };
        if hwnd.0.is_null() {
            return FocusObservation {
                input_ready: false,
                active_app: String::new(),
                window_title: String::new(),
                last_active_ms,
                detector_note: "no_foreground_window".to_string(),
            };
        }

        let window_title = read_window_title(hwnd);
        let mut pid: u32 = 0;
        let thread_id = unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
        let active_app = read_process_name(pid);

        // Ignore our own window so switching to InputProxy UI doesn't self-trigger input_ready
        if pid == std::process::id() {
            return FocusObservation {
                input_ready: false,
                active_app,
                window_title,
                last_active_ms,
                detector_note: "self_window".to_string(),
            };
        }

        let has_caret = check_win32_caret(thread_id);
        let (uia_editable, uia_note) = check_uia_focus();

        let input_ready = uia_editable || has_caret;
        let detector_note = if uia_editable {
            uia_note
        } else if has_caret {
            "win32_caret".to_string()
        } else {
            uia_note
        };

        FocusObservation {
            input_ready,
            active_app,
            window_title,
            last_active_ms,
            detector_note,
        }
    }

    fn inject_text(
        &self,
        text: &str,
        press_enter: bool,
        strategy: InjectionStrategy,
    ) -> Result<InjectionOutcome, InjectionError> {
        if text.is_empty() && !press_enter {
            return Ok(InjectionOutcome {
                method_used: "noop".to_string(),
            });
        }

        let use_send_input = match strategy {
            InjectionStrategy::SendInput => true,
            InjectionStrategy::Clipboard => false,
            InjectionStrategy::Auto => {
                text.chars().count() <= AUTO_SENDINPUT_MAX_CHARS
                    && !text.contains('\n')
                    && !text.contains('\r')
            }
        };

        if use_send_input {
            inject_via_send_input(text, press_enter)?;
            Ok(InjectionOutcome {
                method_used: "send_input".to_string(),
            })
        } else {
            let _guard = self.clipboard_lock.lock().map_err(|_| InjectionError {
                code: "LOCK_ERROR".to_string(),
                message: "Clipboard lock poisoned".to_string(),
            })?;
            inject_via_clipboard(text, press_enter)?;
            Ok(InjectionOutcome {
                method_used: "clipboard_paste".to_string(),
            })
        }
    }
}

fn compute_last_active_ms(now: u64) -> u64 {
    unsafe {
        let mut lii = LASTINPUTINFO {
            cbSize: size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        if GetLastInputInfo(&mut lii).as_bool() {
            let tick_now = GetTickCount64();
            let tick_32 = (tick_now & 0xFFFF_FFFF) as u32;
            let idle_ms = tick_32.wrapping_sub(lii.dwTime) as u64;
            return now.saturating_sub(idle_ms);
        }
    }
    now
}

fn read_window_title(hwnd: HWND) -> String {
    let mut buf = [0u16; 512];
    let len = unsafe { GetWindowTextW(hwnd, &mut buf) };
    if len > 0 {
        String::from_utf16_lossy(&buf[..len as usize])
    } else {
        String::new()
    }
}

fn read_process_name(pid: u32) -> String {
    if pid == 0 {
        return String::new();
    }
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return String::new();
        };
        let mut buf = [0u16; 512];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut size,
        )
        .is_ok();
        let _ = CloseHandle(handle);
        if ok && size > 0 {
            let full = String::from_utf16_lossy(&buf[..size as usize]);
            Path::new(&full)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or(&full)
                .to_string()
        } else {
            String::new()
        }
    }
}

fn check_win32_caret(thread_id: u32) -> bool {
    if thread_id == 0 {
        return false;
    }
    unsafe {
        let mut info = GUITHREADINFO {
            cbSize: size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        if GetGUIThreadInfo(thread_id, &mut info).is_ok() {
            return !info.hwndCaret.0.is_null()
                || (info.flags.0 & GUI_CARETBLINKING.0) != 0;
        }
    }
    false
}

fn check_uia_focus() -> (bool, String) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let uia: IUIAutomation =
            match CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) {
                Ok(v) => v,
                Err(_) => return (false, "uia_init_failed".to_string()),
            };

        let elem = match uia.GetFocusedElement() {
            Ok(e) => e,
            Err(_) => return (false, "uia_no_focus".to_string()),
        };

        let is_enabled = elem.CurrentIsEnabled().map(|b| b.as_bool()).unwrap_or(true);
        if !is_enabled {
            return (false, "uia_disabled".to_string());
        }

        let control_type = elem.CurrentControlType().ok();

        // Check ValuePattern (if present and not read-only, it's an editable input!)
        if let Ok(pattern_unk) = elem.GetCurrentPattern(UIA_ValuePatternId) {
            if let Ok(value_pattern) = pattern_unk.cast::<IUIAutomationValuePattern>() {
                let is_readonly = value_pattern
                    .CurrentIsReadOnly()
                    .map(|b| b.as_bool())
                    .unwrap_or(false);
                if !is_readonly {
                    return (true, "uia_value_writable".to_string());
                } else {
                    return (false, "uia_value_readonly".to_string());
                }
            }
        }

        if control_type == Some(UIA_EditControlTypeId) {
            return (true, "uia_edit_control".to_string());
        }

        if control_type == Some(UIA_DocumentControlTypeId) {
            let has_text_pattern = elem.GetCurrentPattern(UIA_TextPatternId).is_ok();
            let focusable = elem
                .CurrentIsKeyboardFocusable()
                .map(|b| b.as_bool())
                .unwrap_or(false);
            if has_text_pattern && focusable {
                return (true, "uia_document_editable".to_string());
            }
        }

        (false, "uia_non_editable".to_string())
    }
}

fn make_vk_input(vk: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn make_unicode_input(code_unit: u16, key_up: bool) -> INPUT {
    let flags = if key_up {
        KEYEVENTF_UNICODE | KEYEVENTF_KEYUP
    } else {
        KEYEVENTF_UNICODE
    };
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(0),
                wScan: code_unit,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn send_inputs(inputs: &[INPUT]) -> Result<(), InjectionError> {
    if inputs.is_empty() {
        return Ok(());
    }
    let sent = unsafe { SendInput(inputs, size_of::<INPUT>() as i32) };
    if sent == 0 {
        return Err(InjectionError {
            code: "UIPI_OR_BLOCKED".to_string(),
            message: "SendInput 被系统拦截（目标窗口可能是管理员权限，请尝试以管理员身份运行 InputProxy）"
                .to_string(),
        });
    }
    Ok(())
}

fn inject_via_send_input(text: &str, press_enter: bool) -> Result<(), InjectionError> {
    let mut inputs: Vec<INPUT> = Vec::with_capacity(text.len() * 2 + 2);
    for unit in text.encode_utf16() {
        inputs.push(make_unicode_input(unit, false));
        inputs.push(make_unicode_input(unit, true));
    }
    if press_enter {
        inputs.push(make_vk_input(VK_RETURN, KEYBD_EVENT_FLAGS(0)));
        inputs.push(make_vk_input(VK_RETURN, KEYEVENTF_KEYUP));
    }
    send_inputs(&inputs)
}

fn read_clipboard_unicode() -> Option<Vec<u16>> {
    unsafe {
        if OpenClipboard(HWND(std::ptr::null_mut())).is_err() {
            return None;
        }
        let result = (|| {
            let handle = GetClipboardData(CF_UNICODETEXT).ok()?;
            let hglobal = HGLOBAL(handle.0);
            let ptr = GlobalLock(hglobal) as *const u16;
            if ptr.is_null() {
                return None;
            }
            let mut len = 0usize;
            while *ptr.add(len) != 0 {
                len += 1;
            }
            let data = std::slice::from_raw_parts(ptr, len + 1).to_vec();
            let _ = GlobalUnlock(hglobal);
            Some(data)
        })();
        let _ = CloseClipboard();
        result
    }
}

fn write_clipboard_unicode(utf16_nul: &[u16]) -> Result<(), InjectionError> {
    unsafe {
        if OpenClipboard(HWND(std::ptr::null_mut())).is_err() {
            return Err(InjectionError {
                code: "CLIPBOARD_BUSY".to_string(),
                message: "无法打开剪贴板（可能正被其他程序占用）".to_string(),
            });
        }

        let res = (|| -> Result<(), InjectionError> {
            EmptyClipboard().map_err(|_| InjectionError {
                code: "CLIPBOARD_EMPTY_FAILED".to_string(),
                message: "清空剪贴板失败".to_string(),
            })?;

            let byte_len = utf16_nul.len() * size_of::<u16>();
            let hglobal = GlobalAlloc(GMEM_MOVEABLE, byte_len).map_err(|_| InjectionError {
                code: "CLIPBOARD_ALLOC_FAILED".to_string(),
                message: "分配剪贴板内存失败".to_string(),
            })?;

            let ptr = GlobalLock(hglobal) as *mut u16;
            if ptr.is_null() {
                let _ = GlobalFree(hglobal);
                return Err(InjectionError {
                    code: "CLIPBOARD_LOCK_FAILED".to_string(),
                    message: "锁定剪贴板内存失败".to_string(),
                });
            }
            std::ptr::copy_nonoverlapping(utf16_nul.as_ptr(), ptr, utf16_nul.len());
            let _ = GlobalUnlock(hglobal);

            if SetClipboardData(CF_UNICODETEXT, HANDLE(hglobal.0)).is_err() {
                let _ = GlobalFree(hglobal);
                return Err(InjectionError {
                    code: "CLIPBOARD_SET_FAILED".to_string(),
                    message: "写入剪贴板失败".to_string(),
                });
            }
            Ok(())
        })();

        let _ = CloseClipboard();
        res
    }
}

fn inject_via_clipboard(text: &str, press_enter: bool) -> Result<(), InjectionError> {
    let backup = read_clipboard_unicode();

    let mut utf16: Vec<u16> = text.encode_utf16().collect();
    utf16.push(0);
    write_clipboard_unicode(&utf16)?;

    // Give clipboard a tiny moment to settle, then send Ctrl+V
    thread::sleep(Duration::from_millis(15));
    let paste_inputs = [
        make_vk_input(VK_CONTROL, KEYBD_EVENT_FLAGS(0)),
        make_vk_input(VK_V, KEYBD_EVENT_FLAGS(0)),
        make_vk_input(VK_V, KEYEVENTF_KEYUP),
        make_vk_input(VK_CONTROL, KEYEVENTF_KEYUP),
    ];
    send_inputs(&paste_inputs)?;

    if press_enter {
        thread::sleep(Duration::from_millis(40));
        let enter_inputs = [
            make_vk_input(VK_RETURN, KEYBD_EVENT_FLAGS(0)),
            make_vk_input(VK_RETURN, KEYEVENTF_KEYUP),
        ];
        send_inputs(&enter_inputs)?;
    }

    // Restore original clipboard text after paste completes
    if let Some(prev) = backup {
        let injected = utf16;
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(220));
            if let Some(current) = read_clipboard_unicode() {
                if current == injected {
                    let _ = write_clipboard_unicode(&prev);
                }
            }
        });
    }

    Ok(())
}
