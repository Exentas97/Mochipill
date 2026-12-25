use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};

use windows::core::HSTRING;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Storage::FileSystem::{
    CreateFileW, ReadDirectoryChangesW, FILE_ACTION, FILE_ACTION_RENAMED_NEW_NAME,
    FILE_ACTION_RENAMED_OLD_NAME, FILE_FLAG_BACKUP_SEMANTICS, FILE_LIST_DIRECTORY,
    FILE_NOTIFY_CHANGE_FILE_NAME, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
    OPEN_EXISTING,
};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{FOLDERID_Downloads, SHGetKnownFolderPath, KF_FLAG_DEFAULT};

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
        let mut old = String::new();
        watch_names(&folder, |action, name| {
            if action == FILE_ACTION_RENAMED_OLD_NAME {
                old = name;
            } else if action == FILE_ACTION_RENAMED_NEW_NAME && is_finished(&old, &name) {
                let sent = sender.send(folder.join(name)).is_ok();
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
    unsafe {
        let path = SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None).ok()?;
        let text = path.to_string().ok();
        CoTaskMemFree(Some(path.0.cast()));
        text.map(PathBuf::from)
    }
}

// sleeps in windows until a name changes, until `each` says stop
fn watch_names(folder: &Path, mut each: impl FnMut(FILE_ACTION, String) -> bool) {
    let handle = unsafe {
        CreateFileW(
            &HSTRING::from(folder.as_os_str()),
            FILE_LIST_DIRECTORY.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS,
            None,
        )
    };
    let Ok(handle) = handle else { return };
    let mut buffer = [0u32; 2048];
    'watching: loop {
        let mut size = 0;
        let changed = unsafe {
            ReadDirectoryChangesW(
                handle,
                buffer.as_mut_ptr().cast(),
                std::mem::size_of_val(&buffer) as u32,
                false,
                FILE_NOTIFY_CHANGE_FILE_NAME,
                Some(&mut size),
                None,
                None,
            )
        };
        if changed.is_err() {
            break;
        }
        // 0 when more changed than fits, then those are lost
        let used = &buffer[..size as usize / 4];
        for (action, name) in entries(used) {
            if !each(action, name) {
                break 'watching;
            }
        }
    }
    let _ = unsafe { CloseHandle(handle) };
}

// each entry: offset of the next one, action, length of the name in bytes, name
fn entries(buffer: &[u32]) -> Vec<(FILE_ACTION, String)> {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some([next, action, bytes]) = buffer.get(at..at + 3) {
        let units = buffer[at + 3..]
            .iter()
            .flat_map(|two| [*two as u16, (*two >> 16) as u16]);
        let name: Vec<u16> = units.take(*bytes as usize / 2).collect();
        found.push((FILE_ACTION(*action), String::from_utf16_lossy(&name)));
        if *next == 0 {
            break;
        }
        at += *next as usize / 4;
    }
    found
}

pub fn show_in_folder(file: &Path) {
    use std::os::windows::process::CommandExt;
    let select = format!("/select,\"{}\"", file.display());
    let _ = std::process::Command::new("explorer.exe")
        .raw_arg(select)
        .spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_download_is_done_when_it_gets_its_real_name() {
        assert!(is_finished("Unconfirmed 1234.crdownload", "report.pdf"));
        assert!(is_finished("report.pdf.part", "report.pdf"));
        assert!(!is_finished("1.tmp", "Unconfirmed 1234.crdownload"));
        assert!(!is_finished("old.pdf", "new.pdf"), "someone renamed it");
    }

    #[test]
    fn sees_a_rename_in_a_folder() {
        let folder = std::env::temp_dir().join(format!("mochipill-test-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (sender, seen) = channel();
        let watched = folder.clone();
        let watcher = std::thread::spawn(move || {
            watch_names(&watched, |action, name| {
                let last = action == FILE_ACTION_RENAMED_NEW_NAME;
                sender.send(name).unwrap();
                !last
            })
        });
        std::thread::sleep(std::time::Duration::from_millis(300));
        let part = folder.join("film \u{e9}.mp4.part");
        std::fs::write(&part, "x").unwrap();
        std::fs::rename(&part, folder.join("film \u{e9}.mp4")).unwrap();
        watcher.join().unwrap();
        let names: Vec<String> = seen.iter().collect();
        assert_eq!(names.last().unwrap(), "film \u{e9}.mp4");
        assert!(names.contains(&"film \u{e9}.mp4.part".to_owned()));
        std::fs::remove_dir_all(folder).unwrap();
    }
}
