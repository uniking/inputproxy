#[cfg(target_os = "windows")]
mod imp {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW,
        RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE,
        REG_OPTION_NON_VOLATILE, REG_SZ,
    };

    const RUN_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    const APP_VALUE_NAME: &str = "InputProxy";

    fn to_wide_null(s: &str) -> Vec<u16> {
        OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    pub fn is_autostart_enabled() -> bool {
        let subkey = to_wide_null(RUN_SUBKEY);
        let value_name = to_wide_null(APP_VALUE_NAME);
        let mut hkey = HKEY::default();

        let open_status = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey.as_ptr()),
                0,
                KEY_QUERY_VALUE,
                &mut hkey,
            )
        };
        if open_status != ERROR_SUCCESS {
            return false;
        }

        let mut data_len: u32 = 0;
        let query_status = unsafe {
            RegQueryValueExW(
                hkey,
                PCWSTR(value_name.as_ptr()),
                None,
                None,
                None,
                Some(&mut data_len),
            )
        };
        unsafe {
            let _ = RegCloseKey(hkey);
        }

        query_status == ERROR_SUCCESS && data_len > 2
    }

    pub fn set_autostart_enabled(enabled: bool) -> Result<(), String> {
        let subkey = to_wide_null(RUN_SUBKEY);
        let value_name = to_wide_null(APP_VALUE_NAME);

        if enabled {
            let exe_path = std::env::current_exe()
                .map_err(|e| format!("无法获取当前程序路径: {}", e))?;
            let command = format!("\"{}\"", exe_path.display());
            let wide = to_wide_null(&command);
            let bytes: Vec<u8> = wide.iter().flat_map(|u| u.to_le_bytes()).collect();

            let mut hkey = HKEY::default();
            let create_status = unsafe {
                RegCreateKeyExW(
                    HKEY_CURRENT_USER,
                    PCWSTR(subkey.as_ptr()),
                    0,
                    PCWSTR::null(),
                    REG_OPTION_NON_VOLATILE,
                    KEY_SET_VALUE,
                    None,
                    &mut hkey,
                    None,
                )
            };
            if create_status != ERROR_SUCCESS {
                return Err(format!("打开自启动注册表项失败: {:?}", create_status));
            }

            let set_status = unsafe {
                RegSetValueExW(
                    hkey,
                    PCWSTR(value_name.as_ptr()),
                    0,
                    REG_SZ,
                    Some(&bytes),
                )
            };
            unsafe {
                let _ = RegCloseKey(hkey);
            }

            if set_status != ERROR_SUCCESS {
                return Err(format!("写入自启动注册表项失败: {:?}", set_status));
            }
            Ok(())
        } else {
            let mut hkey = HKEY::default();
            let open_status = unsafe {
                RegOpenKeyExW(
                    HKEY_CURRENT_USER,
                    PCWSTR(subkey.as_ptr()),
                    0,
                    KEY_SET_VALUE,
                    &mut hkey,
                )
            };
            if open_status == ERROR_FILE_NOT_FOUND {
                return Ok(());
            }
            if open_status != ERROR_SUCCESS {
                return Err(format!("打开自启动注册表项失败: {:?}", open_status));
            }

            let del_status = unsafe { RegDeleteValueW(hkey, PCWSTR(value_name.as_ptr())) };
            unsafe {
                let _ = RegCloseKey(hkey);
            }

            if del_status == ERROR_SUCCESS || del_status == ERROR_FILE_NOT_FOUND {
                Ok(())
            } else {
                Err(format!("删除自启动注册表项失败: {:?}", del_status))
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
#[allow(dead_code)]
mod imp {
    pub fn is_autostart_enabled() -> bool {
        false
    }

    pub fn set_autostart_enabled(_enabled: bool) -> Result<(), String> {
        Err("当前平台暂不支持自启动设置".to_string())
    }
}

#[cfg_attr(not(target_os = "windows"), allow(unused_imports))]
pub use imp::{is_autostart_enabled, set_autostart_enabled};
