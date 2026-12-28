use std::path::Path;
use std::sync::Arc;

use island::features::calendar::Day;
use island::features::heat::Heat;
use island::features::sensors::Readings;
use island::features::weather::{Place, Sky, Weather};
use island::model::{
    Art, Battery, Call, Drive, Media, Message, Model, Note, Service, Sign, Stats, View, Volume,
};
use island::platform::gpu::Card;
use island::ui::layout;
use island::ui::motion::Motion;
use island::ui::render::Renderer;

const DPI: u32 = 192;
const NOW: f64 = 0.4;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

fn main() -> Result<()> {
    let folder = std::env::args().nth(1).unwrap_or_else(|| "docs".into());
    let folder = Path::new(&folder);
    std::fs::create_dir_all(folder)?;
    png::start()?;
    let mut model = Model::default();
    model.media = Some(Media {
        title: "Midnight Drive".into(),
        artist: "The Example Band".into(),
        playing: true,
        position: 83.0,
        duration: 214.0,
        can_seek: true,
        art: Some(Arc::new(Art {
            id: 1,
            bytes: sample_cover(),
        })),
        ..Media::default()
    });
    model.volume = Some(Volume {
        level: 0.64,
        muted: false,
    });
    model.daylight = 21.7;
    model.today = Day {
        year: 2026,
        month: 11,
        day: 20,
    };
    for text in [
        "https://github.com/Exentas97/Mochipill",
        "Meet at 6 by the station",
        "+44 20 7946 0958",
    ] {
        model.copied(Some(text.to_owned()));
    }
    model.settings.place = Some(Place {
        name: "London".to_owned(),
        ..Default::default()
    });
    model.set_weather(Some(Weather {
        celsius: 13.6,
        sky: Sky::Partly,
        day: true,
    }));
    model.stats = Stats {
        charge: None,
        uptime_minutes: 1565,
        cpu: 0.23,
        memory: 0.58,
        memory_size: 16 << 30,
        sensors: Readings {
            network: [2.4e6, 3.1e5],
            speed: Some(4.1e9),
            gpu: Some(0.37),
            card: Card {
                degrees: Some(52.0),
            },
            zone_degrees: None,
            gpu_memory: None,
            heat: Heat {
                processor: Some(51.0),
                case: Some(42.0),
            },
            drives: [("C:", 0.71, 924), ("D:", 0.34, 1915)]
                .map(|(name, used, gb)| Drive {
                    name: name.to_owned(),
                    used,
                    free: ((1.0 - used) * gb as f32) as u64 * (1 << 30),
                    total: gb << 30,
                })
                .to_vec(),
        },
    };
    let charging = Battery {
        percent: 82,
        plugged_in: true,
        minutes: None,
    };
    let low = Battery {
        percent: 15,
        plugged_in: false,
        minutes: Some(26),
    };

    for (name, view, battery) in [
        ("clock", View::Clock, None),
        ("clock-battery", View::Clock, Some(low)),
        ("media", View::Media, None),
        ("song", View::Song, None),
        ("volume", View::Volume, None),
        ("charging", View::Power, Some(charging)),
        ("low-battery", View::Power, Some(low)),
        ("spotify", View::Connected, None),
        ("youtube", View::Connected, None),
        ("netflix", View::Connected, None),
        ("discord", View::Connected, None),
        ("steam", View::Connected, None),
        ("game", View::Game, None),
        ("message", View::Message, None),
        ("call", View::Call, None),
        ("update", View::Update, None),
        ("note", View::Note, None),
        ("dashboard", View::Dashboard, None),
        ("player", View::Player, None),
        ("system", View::System, None),
        ("calendar", View::Calendar, None),
        ("tools", View::Tools, None),
        ("clipboard", View::Clipboard, None),
    ] {
        // a new one each time, so no text is still fading from the picture before
        let mut renderer = Renderer::new(DPI)?;
        model.battery = battery;
        model.stats.charge = battery.map(|b| f32::from(b.percent) / 100.0);
        match name {
            "spotify" => model.announce(Service::Spotify, NOW - 1.25),
            "youtube" => model.announce(Service::YouTube, NOW - 2.2),
            "netflix" => model.announce(Service::Netflix, NOW - 2.2),
            "discord" => model.announce(Service::Discord, NOW - 2.2),
            "steam" => model.announce(Service::Steam, NOW - 2.2),
            "call" => model.set_call(Some(Call {
                who: "Sam".to_owned(),
                about: "Incoming call".to_owned(),
            })),
            "message" => model.received(
                Message {
                    app: String::new(),
                    title: "Sam".to_owned(),
                    text: "Are we still on for tonight?".to_owned(),
                    logo: None,
                },
                NOW,
            ),
            "note" => {
                let note = Note::new(Sign::Locked, "Caps Lock on");
                model.note_width = Some(renderer.note_width(&note));
                model.tell(note, 2.0, NOW);
            }
            _ => {}
        }
        let room = model.room();
        let (width, height) = layout::size(view, room);
        let mut motion = Motion::new(view, room);
        motion.follow(&model, NOW, None);
        for _ in 0..120 {
            motion.step(1.0 / 60.0);
        }
        // pictures fade in, so the first one only starts that
        for now in [NOW - 1.0, NOW] {
            let date = "Friday, 20 November";
            renderer.draw(&motion.frame(&model, now, 0.7, "9:41 PM", date, None))?;
        }
        let file = folder.join(format!("{name}.png"));
        save(&renderer, width, layout::top(view) + height, &file)?;
        println!("{}", file.display());
    }
    Ok(())
}

fn save(renderer: &Renderer, pill_w: f32, bottom: f32, file: &Path) -> Result<()> {
    let pixels = |length: f32| (length * DPI as f32 / 96.0) as usize;
    let rows = pixels(bottom + layout::TOP);
    let (left, width) = layout::drawn(pill_w);
    let (left, width) = (pixels(left) * 4, pixels(width) * 4);
    let lines = renderer
        .pixels()
        .chunks_exact(renderer.size().0 as usize * 4);
    let part: Vec<u8> = lines
        .take(rows)
        .flat_map(|line| line[left..left + width].to_vec())
        .collect();
    png::write(width as u32 / 4, rows as u32, &part, file)
}

fn sample_cover() -> Vec<u8> {
    const SIDE: u32 = 128;
    let data = SIDE * SIDE * 3;
    let mut bmp = b"BM".to_vec();
    for value in [
        54 + data,
        0,
        54,
        40,
        SIDE,
        SIDE,
        1 | 24 << 16,
        0,
        data,
        0,
        0,
        0,
        0,
    ] {
        bmp.extend(value.to_le_bytes());
    }
    for y in 0..SIDE {
        for x in 0..SIDE {
            let blue = 120 + y;
            let green = 40 + x / 2;
            let red = 255 - y;
            bmp.extend([blue as u8, green as u8, red as u8]);
        }
    }
    bmp
}

#[cfg(windows)]
mod png {
    use std::path::Path;

    use windows::core::HSTRING;
    use windows::Win32::Foundation::GENERIC_WRITE;
    use windows::Win32::Graphics::Imaging::{
        CLSID_WICImagingFactory, GUID_ContainerFormatPng, GUID_WICPixelFormat32bppBGRA,
        GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory, WICBitmapEncoderNoCache,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
    };

    pub fn start() -> super::Result<()> {
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.ok()?;
        Ok(())
    }

    pub fn write(width: u32, rows: u32, pixels: &[u8], file: &Path) -> super::Result<()> {
        let stride = width * 4;
        let wic: IWICImagingFactory =
            unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)? };
        unsafe {
            let bitmap = wic.CreateBitmapFromMemory(
                width,
                rows,
                &GUID_WICPixelFormat32bppPBGRA,
                stride,
                pixels,
            )?;
            let stream = wic.CreateStream()?;
            stream.InitializeFromFilename(&HSTRING::from(file.as_os_str()), GENERIC_WRITE.0)?;
            let encoder = wic.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
            encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
            let mut frame = None;
            encoder.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
            let frame = frame.expect("encoder returned no frame");
            frame.Initialize(None)?;
            frame.SetSize(width, rows)?;
            let mut format = GUID_WICPixelFormat32bppBGRA;
            frame.SetPixelFormat(&mut format)?;
            frame.WriteSource(&bitmap, std::ptr::null())?;
            frame.Commit()?;
            encoder.Commit()?;
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod png {
    use std::path::Path;

    pub fn start() -> super::Result<()> {
        Ok(())
    }

    pub fn write(width: u32, rows: u32, pixels: &[u8], file: &Path) -> super::Result<()> {
        let mut picture = tiny_skia::Pixmap::new(width, rows).ok_or("an empty picture")?;
        for (to, from) in picture
            .data_mut()
            .chunks_exact_mut(4)
            .zip(pixels.chunks_exact(4))
        {
            to.copy_from_slice(&[from[2], from[1], from[0], from[3]]);
        }
        Ok(picture.save_png(file)?)
    }
}
