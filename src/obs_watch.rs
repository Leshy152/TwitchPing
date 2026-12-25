use std::{path::Path, process::Command, thread, time::Duration};
use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, INVALID_HANDLE_VALUE},
    System::{
        Diagnostics::ToolHelp::*, RemoteDesktop::ProcessIdToSessionId, Threading::CreateEventW,
    },
};

fn session(pid: u32) -> Option<u32> {
    let mut id = 0;
    (unsafe { ProcessIdToSessionId(pid, &mut id) } != 0).then_some(id)
}

fn is_obs(name: &str) -> bool {
    ["obs64.exe", "obs32.exe", "obs.exe"]
        .iter()
        .any(|n| name.eq_ignore_ascii_case(n))
}

// A failed snapshot must not be mistaken for OBS having closed.
fn running(session_id: u32) -> Option<(Vec<u32>, bool)> {
    let mut obs = Vec::new();
    let mut open = false;
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut entry = PROCESSENTRY32W::default();
        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut ok = Process32FirstW(snapshot, &mut entry);
        if ok == 0 {
            CloseHandle(snapshot);
            return None;
        }
        while ok != 0 {
            let len = entry
                .szExeFile
                .iter()
                .position(|c| *c == 0)
                .unwrap_or(entry.szExeFile.len());
            if len <= 14 {
                let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
                let gui = name.eq_ignore_ascii_case("TwitchPing.exe");
                if (gui || is_obs(&name)) && session(entry.th32ProcessID) == Some(session_id) {
                    if gui {
                        open = true;
                    } else {
                        obs.push(entry.th32ProcessID);
                    }
                }
            }
            ok = Process32NextW(snapshot, &mut entry);
        }
        CloseHandle(snapshot);
    }
    Some((obs, open))
}

#[derive(PartialEq, Debug)]
enum Action {
    Stop,
    Start,
    Wait,
}

fn decide(previous: Option<&[u32]>, obs: &[u32], open: bool) -> Action {
    match previous {
        None => Action::Wait,
        Some(_) if open => Action::Stop,
        Some(old) if obs.iter().any(|pid| !old.contains(pid)) => Action::Start,
        _ => Action::Wait,
    }
}

pub fn wait(exe: &Path, after_exit: bool) {
    let (Ok(helper), Some(id)) = (std::env::current_exe(), session(std::process::id())) else {
        return;
    };
    let name = windows_sys::core::w!("Local\\TwitchPing.WaitForOBS");
    let guard = unsafe { CreateEventW(std::ptr::null(), 0, 0, name) };
    if guard.is_null() {
        return;
    }
    if unsafe { GetLastError() } != ERROR_ALREADY_EXISTS {
        // Respect explicit Exit while OBS is open. Only a new OBS process
        // may start Twitch Ping again, including a quick OBS restart.
        let mut previous = if after_exit { None } else { Some(Vec::new()) };
        while exe.is_file() && super::obs_start::enabled(&helper) {
            if let Some((obs, open)) = running(id) {
                match decide(previous.as_deref(), &obs, open) {
                    Action::Stop => break,
                    Action::Start => {
                        let _ = Command::new(exe)
                            .current_dir(exe.parent().unwrap())
                            .arg("--tray")
                            .spawn();
                        break;
                    }
                    Action::Wait => previous = Some(obs),
                }
            }
            thread::sleep(Duration::from_secs(2));
        }
    }
    unsafe {
        CloseHandle(guard);
    }
}

#[test]
fn startup_avoids_duplicates_and_respects_exit() {
    assert_eq!(decide(Some(&[]), &[], false), Action::Wait);
    assert_eq!(decide(Some(&[]), &[12], false), Action::Start);
    assert_eq!(decide(Some(&[]), &[12], true), Action::Stop);
    assert_eq!(decide(None, &[12], false), Action::Wait);
    assert_eq!(decide(Some(&[12]), &[12], false), Action::Wait);
    assert_eq!(decide(Some(&[12]), &[23], false), Action::Start);
}
#[test]
fn obs_in_current_session() {
    assert!(is_obs("OBS64.EXE") && is_obs("obs32.exe"));
    assert!(!is_obs("obs-browser-page.exe") && !is_obs("Streamlabs OBS.exe"));
    let id = session(std::process::id()).unwrap();
    assert!(running(id).is_some());
}
