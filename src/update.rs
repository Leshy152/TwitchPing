use super::*;
use ed25519_dalek::{Signature, VerifyingKey};

#[cfg(test)]
use std::os::windows::process::CommandExt;
use std::{path::Path, process::Command};
#[cfg(test)]
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const FEED: &str = "https://github.com/Leshy152/TwitchPing/releases";
fn version(s: &str) -> Result<[u32; 3], String> {
    s.split('.')
        .map(|x| x.parse().map_err(err))
        .collect::<Result<Vec<_>, _>>()?
        .try_into()
        .map_err(|_| "Неверная версия".into())
}
fn verify(v: &V) -> Result<String, String> {
    let ver = string(&v["version"]);
    version(ver)?;
    let sha = string(&v["sha256"]);
    let size = v["size"].as_u64().unwrap_or(0);
    if !ver.bytes().all(|c| c.is_ascii_digit() || c == b'.')
        || !(65536..=67108864).contains(&size)
        || sha.len() != 64
        || !sha.bytes().all(|c| c.is_ascii_hexdigit())
    {
        return Err("Ошибка манифеста".into());
    }
    let sig: Vec<u8> = serde_json::from_value(v["signature"].clone()).map_err(err)?;
    let key = VerifyingKey::from_bytes(include_bytes!("publisher.bin")).map_err(err)?;
    key.verify_strict(
        format!("TwitchPing/windows-x64/{ver}/{size}/{sha}").as_bytes(),
        &Signature::from_slice(&sig).map_err(err)?,
    )
    .map_err(|_| "Неверная подпись патча")?;
    Ok(ver.into())
}
fn check_file(data: &[u8], v: &V) -> Result<(), String> {
    if data.len() as u64 != v["size"].as_u64().unwrap_or_default() || v["sha256"] != digest(data) {
        return Err("Проверка SHA-256 не пройдена".into());
    }
    Ok(())
}
fn releases() -> Result<V, String> {
    // Avoid stale redirect caches when a daily check follows a new release.
    let check = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let data = download(
        &format!("{FEED}/latest/download/twitchping.json?check={check}"),
        8192,
    )?;
    serde_json::from_slice(&data).map_err(err)
}
fn fetch(v: &V) -> Result<Vec<u8>, String> {
    let ver = verify(v)?;
    let data = download(
        &format!("{FEED}/download/v{ver}/TwitchPing.exe"),
        v["size"].as_u64().unwrap() as usize,
    )?;
    check_file(&data, v)?;
    Ok(data)
}
pub fn check(exe: &Path, current: &str) -> Result<Option<String>, String> {
    let v = releases()?;
    let ver = verify(&v)?;
    if version(&ver)? <= version(current)? {
        return Ok(None);
    }
    fs::write(exe.with_extension("pending"), fetch(&v)?).map_err(err)?;
    fs::write(exe.with_extension("patch.json"), v.to_string()).map_err(err)?;
    Ok(Some(ver))
}
pub fn install(exe: &Path, reconnect: bool, hidden: bool, current: &str) -> Result<(), String> {
    let v: V = serde_json::from_slice(&fs::read(exe.with_extension("patch.json")).map_err(err)?)
        .map_err(err)?;
    if version(&verify(&v)?)? <= version(current)? {
        return Err("Устаревшая версия".into());
    }
    let pending = exe.with_extension("pending");
    check_file(&fs::read(&pending).map_err(err)?, &v)?;
    let backup = exe.with_extension("bak");
    fs::copy(exe, &backup).map_err(err)?;
    for i in 0..100 {
        match fs::rename(&pending, exe) {
            Ok(()) => break,
            Err(e) if i == 99 => return Err(err(e)),
            _ => thread::sleep(Duration::from_millis(100)),
        }
    }
    let mut cmd = Command::new(exe);
    #[cfg(test)]
    cmd.arg("--smoke-test")
        .current_dir(exe.parent().unwrap())
        .creation_flags(0x08000000);
    if hidden {
        cmd.arg("--tray");
    }
    if reconnect {
        cmd.arg("--reconnect");
    }
    if let Err(e) = cmd.spawn() {
        fs::rename(&backup, exe).map_err(err)?;

        return Err(err(e));
    }
    let _ = fs::remove_file(exe.with_extension("patch.json"));
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn order() {
        assert!(version("1.10.0").unwrap() > version("1.9.99").unwrap());
        assert!(version("1.3").is_err())
    }
    #[test]
    fn reject() {
        assert!(verify(&json!({"version":"1.1.0","size":100000,"sha256":"0".repeat(64),"signature":vec![0;64]})).is_err())
    }
    #[test]
    #[ignore]
    fn published_release() {
        let v = releases().unwrap();
        assert_eq!(verify(&v).unwrap(), VERSION);
        fetch(&v).unwrap();
    }
    #[test]
    #[ignore]
    fn staged_upgrade() {
        let folder = std::env::temp_dir().join(format!("twitchping-check-{}", std::process::id()));
        fs::create_dir(&folder).unwrap();
        let exe = folder.join("TwitchPing.exe");
        fs::copy("WebView2Loader.dll", folder.join("WebView2Loader.dll")).unwrap();
        fs::write(&exe, b"old").unwrap();
        fs::copy("TwitchPing.exe", exe.with_extension("pending")).unwrap();
        fs::copy("twitchping.json", exe.with_extension("patch.json")).unwrap();
        install(&exe, false, false, "1.0.0").unwrap();
        assert_eq!(fs::read(exe.with_extension("bak")).unwrap(), b"old");
        let result = folder.join("smoke/result.json");
        for _ in 0..100 {
            if result.exists() {
                break;
            }
            thread::sleep(Duration::from_millis(200))
        }
        let report: V = serde_json::from_slice(&fs::read(result).unwrap()).unwrap();
        assert_eq!(report["chat"], 3);
        assert_eq!(report["result"]["demo"], 6);
        assert_eq!(report["result"]["frame"], 2);
        let ui = &report["result"];
        assert_eq!(ui["longChatWrap"], true);
        assert_eq!(ui["obsToggle"], true);
        assert_eq!(ui["arrivals"], 5);
        assert_eq!(ui["animated"], 5);
        assert_eq!(ui["fits"], true);
        assert_eq!(ui["order"], json!(["5", "4", "3"]));
        assert_eq!(ui["palette"], json!([65, true, "#65efdb"]));
        assert_eq!(ui["cancelAlpha"], 100);
        assert!(ui["fonts"].as_u64().unwrap() > 0);
        assert_eq!(ui["settingsOpen"], true);
        assert_eq!(ui["trayDefault"], true);
        assert_eq!(ui["update"], "Обновить");
        assert_eq!(ui["version"], format!("v{VERSION}"));
        assert_eq!(ui["bound"], true);
        assert_eq!(ui["checking"], true);
        assert_eq!(ui["fonts"], ui["all0"]);
        assert_eq!(ui["fonts"], ui["all2"]);
        assert_eq!(ui["selected0"], "Segoe UI");
        assert_eq!(ui["selected2"], "Segoe UI");
        assert_eq!(ui["overflows"], json!([]));
        assert_eq!(ui["pollOverflow"], 0);
        assert_eq!(ui["pollBackground"], "rgb(29, 31, 38)");
        for tab in 0..4 {
            assert_eq!(ui[format!("tab{tab}")], 0);
        }
    }
    #[test]
    #[ignore]
    fn signed_fixture() {
        let v: V = serde_json::from_slice(&fs::read("twitchping.json").unwrap()).unwrap();
        assert_eq!(verify(&v).unwrap(), VERSION);
        check_file(&fs::read("TwitchPing.exe").unwrap(), &v).unwrap();
        let mut bad = v.clone();
        bad["version"] = json!("9.9.9");
        assert!(verify(&bad).is_err());
        assert!(check_file(b"bad", &v).is_err())
    }
}
