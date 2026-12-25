#![windows_subsystem = "windows"]
use serde_json::{Value as V, json};
use std::os::windows::ffi::OsStrExt;
use std::{
    fs,
    io::{BufRead, Write},
    path::PathBuf,
    sync::mpsc,
    thread,
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError},
    System::Threading::{
        CreateEventW, EVENT_MODIFY_STATE, OpenEventW, SetEvent, WaitForSingleObject,
    },
};
mod download;
use download::{digest, download};
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn string(v: &V) -> &str {
    v.as_str().unwrap_or("")
}
mod obs_start;
mod obs_watch;
mod update;

const CHECK_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);

fn app() -> Result<PathBuf, String> {
    Ok(std::env::current_exe()
        .map_err(err)?
        .with_file_name("TwitchPing.exe"))
}
fn event_name(exe: &std::path::Path) -> Vec<u16> {
    let hash = digest(exe.to_string_lossy().to_lowercase().as_bytes());
    std::ffi::OsStr::new(&format!("Local\\TwitchPing.Update.{hash}"))
        .encode_wide()
        .chain([0])
        .collect()
}
fn launcher(exe: &std::path::Path) -> Result<(), String> {
    // Double-clicking the launcher while the app is open requests an immediate
    // check from the existing watcher instead of starting a second copy.
    unsafe {
        let event = OpenEventW(EVENT_MODIFY_STATE, 0, event_name(exe).as_ptr());
        if !event.is_null() {
            let signalled = SetEvent(event) != 0;
            CloseHandle(event);
            if signalled {
                return Ok(());
            }
        }
    }
    if !exe.is_file() {
        return Err("Не найден TwitchPing.exe. Запустите установщик Twitch Ping повторно.".into());
    }
    std::process::Command::new(exe)
        .current_dir(exe.parent().unwrap())
        .spawn()
        .map_err(err)?;
    Ok(())
}
fn report(status: Result<Option<String>, String>) -> Result<(), String> {
    let mut out = std::io::stdout().lock();
    let message = match status {
        Ok(version) => json!({"version":version}),
        Err(error) => json!({"error":error}),
    };
    writeln!(out, "{message}")
        .and_then(|_| out.flush())
        .map_err(err)
}
fn watch(exe: &std::path::Path, current: &str) -> Result<(), String> {
    let (tx, rx) = mpsc::channel::<String>();
    let event = unsafe { CreateEventW(std::ptr::null(), 0, 0, event_name(exe).as_ptr()) };
    if event.is_null() {
        return Err(err(std::io::Error::last_os_error()));
    }
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        unsafe { CloseHandle(event) };
        return Err("Апдейтер уже запущен".into());
    }
    let signal = tx.clone();
    let handle = event as usize;
    thread::spawn(move || {
        while unsafe { WaitForSingleObject(handle as _, u32::MAX) } == 0 {
            if signal.send("restore".into()).is_err() {
                break;
            }
        }
    });
    thread::spawn(move || {
        for command in std::io::stdin().lock().lines().map_while(Result::ok) {
            if tx.send(command).is_err() {
                return;
            }
        }
        let _ = tx.send("quit".into());
    });
    let mut pending = false;
    loop {
        if !pending {
            let result = update::check(exe, current);
            pending = matches!(result, Ok(Some(_)));
            report(result)?;
        }
        let command = match rx.recv_timeout(CHECK_INTERVAL) {
            Ok(v) => v,
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(_) => return Ok(()),
        };
        match command.as_str() {
            "restore" => {
                let mut out = std::io::stdout().lock();
                writeln!(out, "restore")
                    .and_then(|_| out.flush())
                    .map_err(err)?;
            }
            "apply" | "reconnect" | "apply-tray" | "reconnect-tray" if pending => {
                // Let the old GUI finish saving and release its executable first.
                thread::sleep(Duration::from_millis(500));
                let result = update::install(
                    exe,
                    command.starts_with("reconnect"),
                    command.ends_with("-tray"),
                    current,
                );
                if let Err(reason) = result {
                    let _ = std::process::Command::new(exe).spawn();
                    rfd::MessageDialog::new()
                        .set_title("Twitch Ping · ошибка обновления")
                        .set_description(reason)
                        .show();
                }
                return Ok(());
            }
            "quit" => {
                // Wait for OBS only after closing the GUI, never during upgrades.
                let helper = std::env::current_exe().map_err(err)?;
                if obs_start::enabled(&helper) {
                    std::process::Command::new(helper)
                        .arg("--obs-after-exit")
                        .spawn()
                        .map_err(err)?;
                }
                return Ok(());
            }
            _ => {}
        }
    }
}
#[test]
fn daily_interval_allows_immediate_commands() {
    assert_eq!(CHECK_INTERVAL.as_secs(), 86_400);
    let (tx, rx) = mpsc::channel();
    for cmd in ["check", "apply", "quit"] {
        tx.send(cmd).unwrap();
        assert_eq!(rx.recv_timeout(CHECK_INTERVAL).unwrap(), cmd);
    }
}
fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let [_, mode] = args.as_slice() {
        if mode == "--obs" || mode == "--obs-after-exit" {
            if let Ok(exe) = app() {
                obs_watch::wait(&exe, mode == "--obs-after-exit");
            }
            return;
        }
    }
    if let [_, mode, current] = args.as_slice() {
        if mode == "--watch" {
            if let Err(reason) = app().and_then(|p| watch(&p, current)) {
                let _ = report(Err(reason));
            }
            return;
        }
    }
    if let Err(reason) = app().and_then(|p| launcher(&p)) {
        rfd::MessageDialog::new()
            .set_title("Twitch Ping")
            .set_description(reason)
            .show();
    }
}
