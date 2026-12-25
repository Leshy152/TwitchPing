use std::{os::windows::ffi::OsStrExt, path::Path};
use windows_sys::{Win32::System::Registry::*, core::w};

const RUN: *const u16 = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const VALUE: *const u16 = w!("TwitchPingOBS");

fn command(helper: &Path) -> Vec<u16> {
    let mut line = std::ffi::OsString::from("\"");
    line.push(helper);
    line.push("\" --obs");
    line.encode_wide().chain([0]).collect()
}

pub fn enabled(helper: &Path) -> bool {
    let expected = command(helper);
    let mut actual = vec![0u16; expected.len()];
    let mut size = (actual.len() * 2) as u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN,
            VALUE,
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            actual.as_mut_ptr().cast(),
            &mut size,
        )
    };
    result == 0 && actual == expected
}

// Only the explicit settings toggle can change the current user's startup entry.
#[allow(dead_code)]
pub fn set(helper: &Path, on: bool) -> Result<(), String> {
    if enabled(helper) == on {
        return Ok(());
    }
    let result = if on {
        let data = command(helper);
        if !helper.is_file() || data.len() > 260 {
            return Err("Проверьте путь к TwitchPingUpdater.exe".into());
        }
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                RUN,
                VALUE,
                REG_SZ,
                data.as_ptr().cast(),
                (data.len() * 2) as u32,
            )
        }
    } else {
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, VALUE) }
    };
    if result == 0 {
        Ok(())
    } else {
        Err(format!(
            "Запуск с OBS · {}",
            std::io::Error::from_raw_os_error(result as i32)
        ))
    }
}
