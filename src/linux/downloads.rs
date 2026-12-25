use std::collections::HashMap;
use std::ffi::CString;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{channel, Receiver};

// what browsers call a file until it is all there
const PARTIAL: [&str; 5] = [
    ".crdownload",
    ".part",
    ".partial",
    ".opdownload",
    ".download",
];

// gives the files that finish downloading
pub fn watch(wake: impl Fn() + Send + 'static) -> Receiver<PathBuf> {
    let (sender, finished) = channel();
    std::thread::spawn(move || {
        let Some(folder) = folder() else { return };
        // the first name of files that are being renamed
        let mut old = HashMap::new();
        watch_names(&folder, |change| {
            if change.leaves {
                old.clear();
                old.insert(change.cookie, change.name);
            } else if old
                .remove(&change.cookie)
                .is_some_and(|old| is_finished(&old, &change.name))
            {
                let sent = sender.send(folder.join(change.name)).is_ok();
                wake();
                return sent;
            }
            true
        });
    });
    finished
}

fn is_partial(name: &str) -> bool {
    let name = name.to_lowercase();
    PARTIAL.iter().any(|end| name.ends_with(end))
}

fn is_finished(old: &str, new: &str) -> bool {
    is_partial(old) && !is_partial(new)
}

fn folder() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from);
    let list = config.unwrap_or_else(|| home.join(".config"));
    let list = std::fs::read_to_string(list.join("user-dirs.dirs"));
    let named = folder_in(&list.unwrap_or_default(), &home);
    Some(named.unwrap_or_else(|| home.join("Downloads")))
}

// a line like XDG_DOWNLOAD_DIR="$HOME/Downloads"
fn folder_in(list: &str, home: &Path) -> Option<PathBuf> {
    let start = "XDG_DOWNLOAD_DIR=";
    let line = list.lines().find_map(|l| l.trim().strip_prefix(start))?;
    let path = line.trim_matches('"');
    Some(match path.strip_prefix("$HOME") {
        Some(rest) => home.join(rest.trim_start_matches('/')),
        None => PathBuf::from(path),
    })
}

struct Change {
    // or arrives
    leaves: bool,
    // the same for both halves of one renaming
    cookie: u32,
    name: String,
}

// sleeps until a name changes, until `each` says stop
fn watch_names(folder: &Path, mut each: impl FnMut(Change) -> bool) {
    let Ok(path) = CString::new(folder.as_os_str().as_bytes()) else {
        return;
    };
    let handle = unsafe { libc::inotify_init1(libc::IN_CLOEXEC) };
    if handle < 0 {
        return;
    }
    let what = libc::IN_MOVED_FROM | libc::IN_MOVED_TO;
    let mut watching = unsafe { libc::inotify_add_watch(handle, path.as_ptr(), what) } >= 0;
    let mut buffer = [0u8; 8192];
    while watching {
        let size = unsafe { libc::read(handle, buffer.as_mut_ptr().cast(), buffer.len()) };
        if size <= 0 {
            break;
        }
        for change in changes(&buffer[..size as usize]) {
            watching &= each(change);
        }
    }
    unsafe { libc::close(handle) };
}

// each one: watch, what happened, cookie, length of the name, name
fn changes(mut buffer: &[u8]) -> Vec<Change> {
    let mut found = Vec::new();
    while buffer.len() >= 16 {
        let number = |i: usize| u32::from_ne_bytes(std::array::from_fn(|n| buffer[i * 4 + n]));
        let end = (16 + number(3) as usize).min(buffer.len());
        let name = buffer[16..end].split(|b| *b == 0).next();
        found.push(Change {
            leaves: number(1) & libc::IN_MOVED_FROM != 0,
            cookie: number(2),
            name: String::from_utf8_lossy(name.unwrap_or_default()).into_owned(),
        });
        buffer = &buffer[end..];
    }
    found
}

pub fn show_in_folder(file: &Path) {
    if crate::platform::media::show_file(file).is_ok() {
        return;
    }
    let _ = Command::new("xdg-open")
        .arg(file.parent().unwrap_or(file))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_finished_downloads_count() {
        assert!(is_finished("film.mp4.part", "film.mp4"));
        assert!(is_finished("Unconfirmed 1.crdownload", "setup.deb"));
        assert!(!is_finished("a.txt", "b.txt"));
        assert!(!is_finished("a.tmp.part", "a.part"));
    }

    #[test]
    fn finds_the_folder_in_any_language() {
        let home = Path::new("/home/me");
        let list = "# comment\nXDG_MUSIC_DIR=\"$HOME/Musik\"\nXDG_DOWNLOAD_DIR=\"$HOME/Geladen\"";
        assert_eq!(folder_in(list, home), Some("/home/me/Geladen".into()));
        let list = "XDG_DOWNLOAD_DIR=\"/data/new\"";
        assert_eq!(folder_in(list, home), Some("/data/new".into()));
        assert_eq!(folder_in("", home), None);
    }

    #[test]
    fn notices_a_file_that_gets_its_real_name() {
        let folder = std::env::temp_dir().join(format!("mochipill-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (sender, names) = channel();
        let watched = folder.clone();
        let watcher = std::thread::spawn(move || {
            watch_names(&watched, |change| {
                sender
                    .send((change.leaves, change.cookie, change.name))
                    .unwrap();
                change.leaves
            });
        });
        std::thread::sleep(std::time::Duration::from_millis(200));
        std::fs::write(folder.join("a.part"), "x").unwrap();
        std::fs::rename(folder.join("a.part"), folder.join("a.txt")).unwrap();
        watcher.join().unwrap();
        let (from, to) = (names.recv().unwrap(), names.recv().unwrap());
        assert_eq!((from.0, from.2.as_str()), (true, "a.part"));
        assert_eq!((to.0, to.2.as_str()), (false, "a.txt"));
        assert_eq!(from.1, to.1);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
