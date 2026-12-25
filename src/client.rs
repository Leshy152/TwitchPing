use super::*;
use std::{
    io::{BufRead, BufReader, Write},
    os::windows::process::CommandExt,
    process::{ChildStdin, Command, Stdio},
};
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub use crate::download::{digest, download, tool};

// A signed app carries the standalone watcher for upgrades from versions
// which could only download TwitchPing.exe. The watcher can still be built
// and run as its own executable.
fn helper() -> Result<PathBuf, String> {
    let path = std::env::current_exe()
        .map_err(err)?
        .with_file_name("TwitchPingUpdater.exe");
    #[cfg(feature = "bundle-updater")]
    {
        let bundled: &[u8] = include_bytes!(env!("TWITCHPING_UPDATER"));
        if fs::read(&path).ok().as_deref() != Some(bundled) {
            let stage = path.with_extension(format!("{}.tmp", std::process::id()));
            fs::write(&stage, bundled).map_err(err)?;
            // The previous updater might still be returning from CreateProcess.
            for i in 0..40 {
                match fs::rename(&stage, &path) {
                    Ok(()) => break,
                    Err(e) if i == 39 => {
                        let _ = fs::remove_file(&stage);
                        return Err(format!("Не удалось установить апдейтер. {e}"));
                    }
                    _ => thread::sleep(Duration::from_millis(50)),
                }
            }
        }
    }
    if !path.is_file() {
        return Err(
            "Не найден TwitchPingUpdater.exe. Запустите установщик Twitch Ping повторно.".into(),
        );
    }
    Ok(path)
}

pub struct Monitor(ChildStdin);
impl Monitor {
    pub fn send(&mut self, command: &str) -> Result<(), String> {
        writeln!(self.0, "{command}")
            .and_then(|_| self.0.flush())
            .map_err(err)
    }
    pub fn apply(&mut self, connected: bool, hidden: bool) -> Result<(), String> {
        self.send(match (connected, hidden) {
            (true, true) => "reconnect-tray",
            (false, true) => "apply-tray",
            (true, false) => "reconnect",
            _ => "apply",
        })
    }
}
pub fn monitor(proxy: Proxy) -> Result<Monitor, String> {
    let mut child = Command::new(helper()?)
        .args(["--watch", VERSION])
        .creation_flags(0x08000000)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(err)?;
    let input = child.stdin.take().ok_or("Апдейтер не отвечает")?;
    let output = child.stdout.take().ok_or("Апдейтер не отвечает")?;
    thread::spawn(move || {
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            if line == "restore" {
                let _ = proxy.send_event(EventMsg::Tray("restore"));
                continue;
            }
            let result = serde_json::from_str::<V>(&line)
                .map_err(err)
                .and_then(|message| {
                    if let Some(reason) = message["error"].as_str() {
                        return Err(reason.to_owned());
                    }
                    match message.get("version") {
                        Some(V::String(ver)) => Ok(Some(ver.to_owned())),
                        Some(V::Null) => Ok(None),
                        _ => Err("Непонятный ответ апдейтера".into()),
                    }
                });
            if proxy.send_event(EventMsg::Update(result)).is_err() {
                break;
            }
        }
        let _ = child.wait();
        let _ = proxy.send_event(EventMsg::WatcherClosed);
    });
    Ok(Monitor(input))
}
