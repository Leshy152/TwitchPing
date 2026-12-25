use super::*;
use std::{
    os::windows::process::CommandExt,
    process::{Command, Stdio},
    sync::mpsc::{SyncSender, sync_channel},
};
use windows_sys::Win32::Media::Audio::*;
fn decoder(proxy: &Proxy) -> Result<PathBuf, String> {
    const URL: &str = "https://files.pythonhosted.org/packages/82/0c/a1d49f3dd2688bd750b4986f8e271ad11f8e729a896070ea25f587b44da8/imageio_ffmpeg-0.8.1-py3-none-win_amd64.whl";
    let bundled = std::env::current_exe()
        .unwrap()
        .with_file_name("ffmpeg.exe");
    if bundled.is_file() {
        return Ok(bundled);
    }
    let dir = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join("TwitchPing");
    let exe = dir.join("ffmpeg-9.0.2.exe");
    if exe.is_file() {
        return Ok(exe);
    }
    fs::create_dir_all(&dir).map_err(err)?;
    let _ = proxy.send_event(EventMsg::Error(
        "Загрузка FFmpeg для пользовательских звуков…".into(),
    ));
    let archive = dir.join("audio.whl");
    let bytes = update::download(URL, 80_000_000)?;
    if update::digest(&bytes) != "f27ca4cb85e2d4946deedbce1a81245dfd942a2bcf94b53676fb3956aa95bf1b"
    {
        return Err("Не удалось проверить пакет FFmpeg".into());
    }
    fs::write(&archive, bytes).map_err(err)?;
    let data = update::tool("tar.exe")
        .args(["-xOf"])
        .arg(&archive)
        .arg("imageio_ffmpeg/binaries/ffmpeg-win-x86_64-v9.0.2.exe")
        .output()
        .map_err(err)?;
    let _ = fs::remove_file(archive);
    if !data.status.success()
        || update::digest(&data.stdout)
            != "3256173f3f8bffd7df12227c68adf68025edb1832273a9530688a7bb1ed8edec"
    {
        return Err("Не удалось проверить FFmpeg".into());
    }
    let tmp = exe.with_extension("tmp");
    fs::write(&tmp, data.stdout).map_err(err)?;
    fs::rename(tmp, &exe).map_err(err)?;
    Ok(exe)
}
fn tone(vol: f64, length: f64) -> Vec<u8> {
    let n = (22050. * length.min(0.25)) as u32;
    let mut wav = b"RIFF".to_vec();
    wav.extend((36 + 2 * n).to_le_bytes());
    wav.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    wav.extend(22050u32.to_le_bytes());
    wav.extend(44100u32.to_le_bytes());
    wav.extend(b"\x02\0\x10\0data");
    wav.extend((n * 2).to_le_bytes());
    for i in 0..n {
        let t = i as f64 / 22050.;
        let v = 15000.
            * vol
            * (t / 0.015).min(1.)
            * (1. - 4. * t)
            * (std::f64::consts::TAU * 880. * t).sin();
        wav.extend((v as i16).to_le_bytes())
    }
    wav
}
pub type Player = SyncSender<(String, f64, Option<f64>)>;
pub fn player(proxy: Proxy) -> Player {
    let (tx, rx) = sync_channel::<(String, f64, Option<f64>)>(0);
    thread::spawn(move || {
        let mut cache = None;
        let mut wav = vec![];
        while let Ok((path, vol, duration)) = rx.recv() {
            let result = (|| -> Result<(), String> {
                let modified = fs::metadata(&path).and_then(|m| m.modified()).ok();
                let key = (path.clone(), vol, duration, modified);
                if cache.as_ref() != Some(&key) {
                    wav = if path.is_empty() {
                        tone(vol, duration.unwrap_or(0.25))
                    } else {
                        let exe = decoder(&proxy)?;
                        let path = fs::canonicalize(&path).map_err(|_| "Не найден файл звука")?;
                        let mut cmd = Command::new(exe);
                        cmd.creation_flags(0x08000000)
                            .args([
                                "-nostdin",
                                "-v",
                                "error",
                                "-protocol_whitelist",
                                "file,pipe",
                                "-i",
                            ])
                            .arg(path)
                            .args(["-map", "0:a:0", "-vn"]);
                        if let Some(d) = duration {
                            cmd.args(["-t", &d.to_string()]);
                        }
                        let tmp = std::env::temp_dir().join(format!(
                            "TwitchPing-{}-{}.wav",
                            std::process::id(),
                            std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .unwrap_or_default()
                                .as_nanos()
                        ));
                        let mut job = cmd
                            .args([
                                "-af",
                                &format!("asetpts=N/SR/TB,volume={vol}"),
                                "-ac",
                                "2",
                                "-ar",
                                "44100",
                                "-c:a",
                                "pcm_s16le",
                                "-n",
                            ])
                            .arg(&tmp)
                            .stderr(Stdio::null())
                            .spawn()
                            .map_err(|_| "Положите ffmpeg.exe рядом с программой")?;
                        let start = Instant::now();
                        let ok = loop {
                            match job.try_wait() {
                                Ok(Some(st)) => break st.success(),
                                Ok(None) if start.elapsed().as_secs() < 120 => {
                                    thread::sleep(Duration::from_millis(30))
                                }
                                _ => {
                                    let _ = job.kill();
                                    let _ = job.wait();
                                    break false;
                                }
                            }
                        };
                        if !ok {
                            let _ = fs::remove_file(tmp);
                            return Err("Не удалось декодировать звук".into());
                        }
                        // Play long files directly from disk to avoid holding hours of PCM in memory.
                        let wide: Vec<_> =
                            tmp.to_string_lossy().encode_utf16().chain([0]).collect();
                        let success = unsafe {
                            PlaySoundW(
                                wide.as_ptr(),
                                std::ptr::null_mut(),
                                SND_FILENAME | SND_NODEFAULT,
                            )
                        } != 0;
                        if fs::metadata(&tmp).is_ok_and(|m| m.len() < 16_000_000) {
                            if let Ok(data) = fs::read(&tmp) {
                                wav = data;
                                cache = Some(key)
                            }
                        }
                        let _ = fs::remove_file(tmp);
                        return if success {
                            Ok(())
                        } else {
                            Err("Не удалось воспроизвести файл".into())
                        };
                    };
                    cache = Some(key)
                }
                if unsafe {
                    PlaySoundW(
                        wav.as_ptr().cast(),
                        std::ptr::null_mut(),
                        SND_MEMORY | SND_NODEFAULT,
                    )
                } == 0
                {
                    return Err("Ошибка воспроизведения".into());
                }
                Ok(())
            })();
            if let Err(e) = result {
                let _ = proxy.send_event(EventMsg::Error(e));
            }
        }
    });
    tx
}
pub fn play(player: &Player, s: &V) {
    let _ = player.try_send((
        string(&s["sound"]).into(),
        num(&s["volume"]) / 100.,
        (s["trim_enabled"] == true).then(|| num(&s["trim_seconds"])),
    ));
}
