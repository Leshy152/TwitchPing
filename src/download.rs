use super::*;
use sha2::{Digest, Sha256};
use std::{os::windows::process::CommandExt, process::Command};
pub fn tool(name: &str) -> Command {
    let mut cmd = Command::new(
        PathBuf::from(std::env::var_os("SystemRoot").unwrap())
            .join("System32")
            .join(name),
    );
    cmd.creation_flags(0x08000000);
    cmd
}
pub fn download(url: &str, max: usize) -> Result<Vec<u8>, String> {
    let result = tool("curl.exe")
        .args([
            "-q",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "-fsSL",
            "--max-redirs",
            "5",
            "--connect-timeout",
            "10",
            "--max-time",
            "120",
            "--max-filesize",
            &max.to_string(),
            url,
        ])
        .output()
        .map_err(err)?;
    if result.status.success() && result.stdout.len() <= max {
        Ok(result.stdout)
    } else {
        Err("Загрузка недоступна".into())
    }
}
pub fn digest(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
