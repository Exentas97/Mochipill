//! Renders every view to a PNG, using made-up data.
//!
//!     cargo run --example previews -- docs

use std::path::Path;
use std::sync::Arc;

use island::layout;
use island::model::{Art, Battery, Media, Model, Service, Stats, View, Volume};
use island::render::{Frame, Renderer};

use windows::core::{Result, HSTRING};
use windows::Win32::Foundation::GENERIC_WRITE;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_ContainerFormatPng, GUID_WICPixelFormat32bppBGRA,
    GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory, WICBitmapEncoderNoCache,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};

const DPI: u32 = 192;
const NOW: f64 = 0.4;

fn main() -> Result<()> {
    let folder = std::env::args().nth(1).unwrap_or_else(|| "docs".into());
    let folder = Path::new(&folder);
    std::fs::create_dir_all(folder)?;
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.ok()?;
    let wic: IWICImagingFactory =
        unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)? };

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
    model.stats = Stats {
        cpu: 0.23,
        memory: 0.58,
    };
    let charging = Battery {
        percent: 82,
        plugged_in: true,
    };
    let low = Battery {
        percent: 15,
        plugged_in: false,
    };

    let mut renderer = Renderer::new(DPI)?;
    for (name, view, battery) in [
        ("clock", View::Clock, None),
        ("clock-battery", View::Clock, Some(low)),
        ("media", View::Media, None),
        ("volume", View::Volume, None),
        ("charging", View::Power, Some(charging)),
        ("low-battery", View::Power, Some(low)),
        ("spotify", View::Connected, None),
        ("youtube", View::Connected, None),
        ("dashboard", View::Dashboard, None),
        ("player", View::Player, None),
    ] {
        model.battery = battery;
        // Caught while the water is still rising.
        match name {
            "spotify" => model.announce(Service::Spotify, NOW - 0.85),
            "youtube" => model.announce(Service::YouTube, NOW - 0.85),
            _ => {}
        }
        let (width, height) = layout::size(view, battery.is_some());
        renderer.draw(&Frame {
            model: &model,
            view,
            width,
            height,
            opacity: 1.0,
            cover: layout::cover(view).unwrap_or(layout::pill(0.0, 0.0)),
            bars: layout::bars(view).unwrap_or(layout::pill(0.0, 0.0)),
            art_opacity: if layout::cover(view).is_some() {
                1.0
            } else {
                0.0
            },
            now: NOW,
            level: 0.7,
            time: "9:41 PM",
            date: "Friday, 25 December",
            pointer: None,
        })?;
        let file = folder.join(format!("{name}.png"));
        save(&wic, &renderer, height, &file)?;
        println!("{}", file.display());
    }
    Ok(())
}

/// Writes the part of the canvas that contains the island.
fn save(wic: &IWICImagingFactory, renderer: &Renderer, height: f32, file: &Path) -> Result<()> {
    let (width, _) = renderer.size();
    let rows = ((height + layout::TOP * 2.0) * DPI as f32 / 96.0) as u32;
    let stride = width as u32 * 4;
    let pixels = &renderer.pixels()[..(stride * rows) as usize];
    unsafe {
        let bitmap = wic.CreateBitmapFromMemory(
            width as u32,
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
        frame.SetSize(width as u32, rows)?;
        let mut format = GUID_WICPixelFormat32bppBGRA;
        frame.SetPixelFormat(&mut format)?;
        frame.WriteSource(&bitmap, std::ptr::null())?;
        frame.Commit()?;
        encoder.Commit()
    }
}

/// A gradient, as a 24-bit BMP file built in memory.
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
