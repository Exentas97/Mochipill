use std::f32::consts::TAU;
use std::sync::OnceLock;

const RATE: u32 = 44_100;
const LENGTH: f32 = 1.9;
// note in hertz, when it starts and how loud it is
const NOTES: [(f32, f32, f32); 2] = [(1046.5, 0.0, 0.11), (1568.0, 0.17, 0.09)];

#[cfg(windows)]
pub fn play() {
    use windows::core::PCWSTR;
    use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
    // windows reads it while it plays, so it has to stay
    static SOUND: OnceLock<Vec<u8>> = OnceLock::new();
    let sound = SOUND.get_or_init(wave);
    unsafe {
        let _ = PlaySoundW(
            PCWSTR(sound.as_ptr().cast()),
            None,
            SND_MEMORY | SND_ASYNC | SND_NODEFAULT,
        );
    }
}

#[cfg(not(windows))]
pub fn play() {
    use std::path::PathBuf;
    use std::process::{Command, Stdio};
    static FILE: OnceLock<Option<PathBuf>> = OnceLock::new();
    std::thread::spawn(|| {
        let file = FILE.get_or_init(|| {
            let folder = std::env::var_os("XDG_RUNTIME_DIR")?;
            let file = PathBuf::from(folder).join("mochipill-chime.wav");
            std::fs::write(&file, wave()).ok()?;
            Some(file)
        });
        let Some(file) = file else { return };
        for player in ["pw-play", "paplay", "aplay"] {
            let mut command = Command::new(player);
            let command = command
                .arg(file)
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            if command.status().is_ok_and(|status| status.success()) {
                return;
            }
        }
    });
}

fn wave() -> Vec<u8> {
    let count = (LENGTH * RATE as f32) as u32;
    let size = count * 2;
    let mut file = Vec::with_capacity(44 + size as usize);
    file.extend(b"RIFF");
    file.extend((36 + size).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16u32.to_le_bytes());
    // plain samples, one channel
    file.extend(1u16.to_le_bytes());
    file.extend(1u16.to_le_bytes());
    file.extend(RATE.to_le_bytes());
    file.extend((RATE * 2).to_le_bytes());
    file.extend(2u16.to_le_bytes());
    file.extend(16u16.to_le_bytes());
    file.extend(b"data");
    file.extend(size.to_le_bytes());
    for i in 0..count {
        let level = sample(i as f32 / RATE as f32);
        file.extend(((level * f32::from(i16::MAX)) as i16).to_le_bytes());
    }
    file
}

fn sample(t: f32) -> f32 {
    let notes = NOTES.iter().map(|&(pitch, start, loud)| {
        let t = t - start;
        if t < 0.0 {
            return 0.0;
        }
        // a soft start keeps it from clicking
        let shape = (t / 0.008).min(1.0) * (-t * 3.4).exp();
        let bell =
            (TAU * pitch * t).sin() + 0.22 * (TAU * pitch * 2.76 * t).sin() * (-t * 6.0).exp();
        loud * shape * bell
    });
    let end = ((LENGTH - t) / 0.2).clamp(0.0, 1.0);
    notes.sum::<f32>() * end
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chime_is_soft_and_does_not_click() {
        let file = wave();
        assert_eq!(&file[..4], b"RIFF");
        let size = u32::from_le_bytes(file[4..8].try_into().unwrap());
        assert_eq!(size as usize + 8, file.len());
        let levels: Vec<_> = file[44..]
            .chunks(2)
            .map(|b| i16::from_le_bytes([b[0], b[1]]))
            .collect();
        let loudest = levels.iter().map(|l| l.unsigned_abs()).max().unwrap();
        assert!((3_000..9_000).contains(&loudest), "{loudest}");
        assert!(levels[0] == 0 && levels[levels.len() - 1].abs() < 5);
    }
}
