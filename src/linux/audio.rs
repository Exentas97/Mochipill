use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::model::Volume;

const SPEAKER: &str = "@DEFAULT_SINK@";
const TRY_AGAIN: Duration = Duration::from_secs(5);
// listening in would light up the microphone sign, so the bars just dance
const LEVEL: f32 = 0.6;

enum Wish {
    Look,
    Set(f32),
}

pub struct Audio {
    volume: Arc<Mutex<Option<Volume>>>,
    wishes: Sender<Wish>,
}

impl Audio {
    pub fn volume(&self) -> Option<Volume> {
        *self.volume.lock().unwrap()
    }

    pub fn set_volume(&self, volume: Volume) {
        // so the next look does not bring the old level back
        *self.volume.lock().unwrap() = Some(volume);
        let _ = self.wishes.send(Wish::Set(volume.level));
    }

    pub fn peak(&self) -> f32 {
        LEVEL
    }
}

pub fn watch(wake: impl Fn() + Send + 'static) -> Audio {
    let volume = Arc::new(Mutex::new(None));
    let (wishes, wanted) = mpsc::channel();
    let shared = volume.clone();
    let look = wishes.clone();
    std::thread::spawn(move || tell_changes(&look));
    std::thread::spawn(move || {
        while let Ok(first) = wanted.recv() {
            // many come at once while someone drags
            let mut level = None;
            for wish in std::iter::once(first).chain(wanted.try_iter()) {
                if let Wish::Set(new) = wish {
                    level = Some(new);
                }
            }
            if let Some(level) = level {
                set(level);
                continue;
            }
            let new = read();
            let old = std::mem::replace(&mut *shared.lock().unwrap(), new);
            if old != new {
                wake();
            }
        }
    });
    Audio { volume, wishes }
}

// pactl works with both pipewire and pulseaudio
fn pactl(words: &[&str]) -> Command {
    let mut command = Command::new("pactl");
    command.args(words).env("LC_ALL", "C");
    command.stdin(Stdio::null()).stderr(Stdio::null());
    command
}

fn tell_changes(look: &Sender<Wish>) {
    loop {
        if look.send(Wish::Look).is_err() {
            return;
        }
        let child = pactl(&["subscribe"]).stdout(Stdio::piped()).spawn();
        if let Ok(mut child) = child {
            let lines = child.stdout.take().map(BufReader::new);
            for line in lines.into_iter().flat_map(BufRead::lines) {
                let Ok(line) = line else { break };
                let ours = line.contains("on sink #") || line.contains("on server");
                if ours && look.send(Wish::Look).is_err() {
                    let _ = child.kill();
                    return;
                }
            }
            let _ = child.kill();
            let _ = child.wait();
        }
        std::thread::sleep(TRY_AGAIN);
    }
}

fn set(level: f32) {
    let percent = format!("{:.0}%", level.clamp(0.0, 1.0) * 100.0);
    let _ = pactl(&["set-sink-volume", SPEAKER, &percent]).status();
    let _ = pactl(&["set-sink-mute", SPEAKER, "0"]).status();
}

fn read() -> Option<Volume> {
    let answer = |what| {
        let output = pactl(&[what, SPEAKER]).output().ok()?;
        let good = output.status.success();
        good.then(|| String::from_utf8_lossy(&output.stdout).into_owned())
    };
    Some(Volume {
        level: level_in(&answer("get-sink-volume")?)?,
        muted: answer("get-sink-mute")?.contains("yes"),
    })
}

fn level_in(text: &str) -> Option<f32> {
    let percent = text.split_once('%')?.0.rsplit([' ', '/']).next()?;
    Some((percent.parse::<f32>().ok()? / 100.0).min(1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_level() {
        let text = "Volume: front-left: 42000 /  64% / -11.59 dB,   front-right: 42000 /  64%";
        assert_eq!(level_in(text), Some(0.64));
        assert_eq!(level_in("Volume: mono: 98304 / 150% / 10.57 dB"), Some(1.0));
        assert_eq!(level_in("Connection failure"), None);
    }
}
