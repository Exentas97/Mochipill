use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows::core::Result;
use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioMeterInformation};
use windows::Win32::Media::Audio::{eMultimedia, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED,
};

use crate::model::Volume;

const REOPEN: Duration = Duration::from_secs(2);

#[derive(Default)]
struct State {
    volume: Mutex<Option<Volume>>,
    peak: AtomicU32,
}

pub struct Audio {
    state: Arc<State>,
    levels: Sender<f32>,
}

impl Audio {
    pub fn volume(&self) -> Option<Volume> {
        *self.state.volume.lock().unwrap()
    }

    pub fn set_volume(&self, volume: Volume) {
        // so the next refresh does not bring the old level back
        *self.state.volume.lock().unwrap() = Some(volume);
        let _ = self.levels.send(volume.level);
    }

    pub fn peak(&self) -> f32 {
        f32::from_bits(self.state.peak.load(Ordering::Relaxed))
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

    fn set(&self, level: f32) {
        unsafe {
            let _ = self
                .volume
                .SetMasterVolumeLevelScalar(level, std::ptr::null());
            let _ = self.volume.SetMute(false, std::ptr::null());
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

pub fn watch(wake: impl Fn() + Send + 'static) -> Audio {
    let state = Arc::new(State::default());
    let (levels, wanted) = mpsc::channel();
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
            let wait = Duration::from_millis(match (speaker.is_some(), peak) {
                (false, _) => 1000,
                (true, p) if p > 0.0 => 33,
                (true, _) => 150,
            });
            if let Ok(level) = wanted.recv_timeout(wait) {
                let level = wanted.try_iter().last().unwrap_or(level);
                if let Some(speaker) = &speaker {
                    speaker.set(level);
                }
            }
        }
    });
    Audio { state, levels }
}
