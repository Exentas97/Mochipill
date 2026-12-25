use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use windows::core::{Error, Result};
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE};

use crate::platform::http::Request;

const HOST: &str = "github.com";
const REPO: &str = "/Exentas97/Mochipill/releases";
const SETUP: &str = "mochipill-setup.exe";
const FIRST_CHECK: Duration = Duration::from_secs(5);
const CHECK_EVERY: Duration = Duration::from_secs(6 * 60 * 60);

type Version = [u32; 3];
type Hash = [u8; 32];

#[derive(Clone)]
struct Update {
    version: Version,
    // none for the portable exe, which cannot replace itself
    setup: Option<(PathBuf, Hash)>,
}

pub struct Updater {
    found: Arc<Mutex<Option<Update>>>,
}

impl Updater {
    pub fn start(wake: impl Fn() + Send + 'static) -> Self {
        let found = Arc::new(Mutex::new(None));
        let shared = found.clone();
        std::thread::spawn(move || {
            std::thread::sleep(FIRST_CHECK);
            let mut newest = parse_version(env!("CARGO_PKG_VERSION")).unwrap_or_default();
            loop {
                if let Ok(Some(update)) = look(newest) {
                    newest = update.version;
                    *shared.lock().unwrap() = Some(update);
                    wake();
                }
                std::thread::sleep(CHECK_EVERY);
            }
        });
        Self { found }
    }

    pub fn version(&self) -> Option<Version> {
        self.found.lock().unwrap().as_ref().map(|u| u.version)
    }

    // true if the installer is running and will close us
    pub fn install(&self) -> bool {
        let Some(update) = self.found.lock().unwrap().clone() else {
            return false;
        };
        if let Some((path, hash)) = &update.setup {
            // it may have been sitting in temp for hours
            let intact = std::fs::read(path).is_ok_and(|bytes| sha256(&bytes) == Some(*hash));
            let args = [
                "/VERYSILENT",
                "/SUPPRESSMSGBOXES",
                "/NORESTART",
                "/RELAUNCH=1",
            ];
            if intact && Command::new(path).args(args).spawn().is_ok() {
                return true;
            }
        }
        let page = format!("https://{HOST}{REPO}/latest");
        let _ = Command::new("explorer").arg(page).spawn();
        false
    }
}

fn look(current: Version) -> Result<Option<Update>> {
    let Some(version) = latest()?.filter(|v| *v > current) else {
        return Ok(None);
    };
    if !is_installed() {
        return Ok(Some(Update {
            version,
            setup: None,
        }));
    }
    let (bytes, hash) = download(version, SETUP)?;
    let path = std::env::temp_dir().join(SETUP);
    std::fs::write(&path, bytes)?;
    Ok(Some(Update {
        version,
        setup: Some((path, hash)),
    }))
}

pub fn latest() -> Result<Option<Version>> {
    let request = Request::send(HOST, &format!("{REPO}/latest"), false)?;
    Ok(request.location().as_deref().and_then(tag_version))
}

pub fn download(version: Version, file: &str) -> Result<(Vec<u8>, Hash)> {
    let [a, b, c] = version;
    let get = |name: &str| {
        Request::send(HOST, &format!("{REPO}/download/v{a}.{b}.{c}/{name}"), true)?.body()
    };
    let sums = String::from_utf8_lossy(&get("SHA256SUMS.txt")?).into_owned();
    let expected = listed_hash(&sums, file).ok_or(Error::from(E_FAIL))?;
    let bytes = get(file)?;
    if sha256(&bytes) != Some(expected) {
        return Err(E_FAIL.into());
    }
    Ok((bytes, expected))
}

fn is_installed() -> bool {
    std::env::current_exe().is_ok_and(|exe| exe.with_file_name("unins000.exe").exists())
}

fn parse_version(text: &str) -> Option<Version> {
    let mut parts = text.split('.').map(|part| part.parse().ok());
    let version = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(version)
}

fn tag_version(url: &str) -> Option<Version> {
    parse_version(url.rsplit_once("/releases/tag/v")?.1)
}

fn listed_hash(sums: &str, file: &str) -> Option<Hash> {
    let line = sums.lines().find_map(|line| {
        let (hash, name) = line.split_once(' ')?;
        (name.trim().trim_start_matches('*') == file).then_some(hash)
    })?;
    if line.len() != 64 || !line.is_ascii() {
        return None;
    }
    let mut hash = [0; 32];
    for (i, byte) in hash.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&line[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(hash)
}

fn sha256(bytes: &[u8]) -> Option<Hash> {
    let mut hash = [0; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, bytes, &mut hash) }
        .is_ok()
        .then_some(hash)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_versions() {
        let url = "https://github.com/Exentas97/Mochipill/releases/tag/v0.10.2";
        assert_eq!(tag_version(url), Some([0, 10, 2]));
        assert!(tag_version(url) > parse_version("0.9.9"));
        assert_eq!(parse_version("0.3"), None);
        assert_eq!(parse_version("0.3.0-beta"), None);
        assert_eq!(tag_version("https://github.com/login"), None);
        assert!(parse_version(env!("CARGO_PKG_VERSION")).is_some());
    }

    #[test]
    fn finds_the_right_checksum() {
        let empty = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        let sums = format!(
            "{} *mochipill.exe\n{empty} *mochipill-setup.exe\n",
            "0".repeat(64)
        );
        assert_eq!(listed_hash(&sums, SETUP), sha256(b""));
        assert_ne!(listed_hash(&sums, SETUP), sha256(b"changed"));
        assert_eq!(listed_hash(&sums, "other.exe"), None);
        assert_eq!(listed_hash("xyz mochipill-setup.exe", SETUP), None);
    }
}
