//! Watches the default speaker: volume, mute and the live sound level.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows::core::Result;
use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioMeterInformation};
use windows::Win32::Media::Audio::{eMultimedia, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED,
};

use crate::model::Volume;

/// The default device can change (headphones plugged in), so look it up again.
const REOPEN: Duration = Duration::from_secs(2);

#[derive(Default)]
pub struct AudioState {
    volume: Mutex<Option<Volume>>,
    peak: AtomicU32,
}

impl AudioState {
    pub fn volume(&self) -> Option<Volume> {
        *self.volume.lock().unwrap()
    }

    /// Loudness right now, 0.0 to 1.0.
    pub fn peak(&self) -> f32 {
        f32::from_bits(self.peak.load(Ordering::Relaxed))
    }
}

struct Speaker {
    volume: IAudioEndpointVolume,
    meter: IAudioMeterInformation,
}

impl Speaker {
    fn open() -> Result<Self> {
        unsafe {
            let devices: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let device = devices.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
            Ok(Self {
                volume: device.Activate(CLSCTX_ALL, None)?,
                meter: device.Activate(CLSCTX_ALL, None)?,
            })
        }
    }

    fn read(&self) -> Result<(Volume, f32)> {
        unsafe {
            let volume = Volume {
                level: self.volume.GetMasterVolumeLevelScalar()?,
                muted: self.volume.GetMute()?.as_bool(),
            };
            Ok((volume, self.meter.GetPeakValue()?))
        }
    }
}

/// Starts the watcher. `wake` is called when the volume changes.
pub fn watch(wake: impl Fn() + Send + 'static) -> Arc<AudioState> {
    let state = Arc::new(AudioState::default());
    let shared = state.clone();
    std::thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let mut speaker = None;
        let mut opened = Instant::now();
        loop {
            if speaker.is_none() || opened.elapsed() >= REOPEN {
                speaker = Speaker::open().ok();
                opened = Instant::now();
            }
            let reading = speaker.as_ref().and_then(|s: &Speaker| s.read().ok());
            let peak = reading.map_or(0.0, |(_, peak)| peak);
            shared.peak.store(peak.to_bits(), Ordering::Relaxed);

            let volume = reading.map(|(volume, _)| volume);
            let changed = {
                let mut current = shared.volume.lock().unwrap();
                std::mem::replace(&mut *current, volume) != volume
            };
            if changed {
                wake();
            }
            // Fast enough for the bars while there is sound, relaxed otherwise.
            std::thread::sleep(Duration::from_millis(match (speaker.is_some(), peak) {
                (false, _) => 1000,
                (true, p) if p > 0.0 => 33,
                (true, _) => 150,
            }));
        }
    });
    state
}
