// windows keeps the heat of the processor and the case to itself. our own service knows
// it, unless people said no in the installer. without it, another program may know.
// these only look, nothing is changed there
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Memory::{
    MapViewOfFile, OpenFileMappingW, UnmapViewOfFile, VirtualQuery, FILE_MAP_READ,
    MEMORY_BASIC_INFORMATION, MEM_COMMIT,
};

use crate::features::heat::{On, Probe};
use crate::features::json::Json;
use crate::platform::helper;

const MOST_BYTES: usize = 8 * 1024 * 1024;
// a program that hangs still leaves its last numbers behind
const TOO_OLD: u64 = 60;

type Source = fn() -> Option<Vec<Probe>>;

pub fn sources() -> impl Iterator<Item = Vec<Probe>> {
    let all: [Source; 6] = [
        own,
        || libre_hardware_monitor(&ask(8085)?),
        || hwinfo(&shared(w!("Global\\HWiNFO_SENS_SM2"))?, unix_time()),
        || core_temp(&shared(w!("CoreTempMappingObjectEx"))?),
        || aida(&shared(w!("AIDA64_SensorValues"))?),
        || afterburner(&shared(w!("MAHMSharedMemory"))?, unix_time()),
    ];
    all.into_iter().filter_map(|source| source())
}

fn own() -> Option<Vec<Probe>> {
    let heat = helper::share::ask()?.heat;
    let probe = |on, name: &str, degrees: Option<f32>| {
        Some(Probe {
            on,
            name: name.to_owned(),
            degrees: degrees?,
        })
    };
    let both = [
        probe(On::Processor, "CPU Package", heat.processor),
        probe(On::Board, "System", heat.case),
    ];
    Some(both.into_iter().flatten().collect())
}

fn unix_time() -> u64 {
    let passed = SystemTime::now().duration_since(UNIX_EPOCH);
    passed.map_or(0, |d| d.as_secs())
}

// what a web server on this computer answers
fn ask(port: u16) -> Option<String> {
    let address = SocketAddr::from(([127, 0, 0, 1], port));
    let mut stream = TcpStream::connect_timeout(&address, Duration::from_millis(200)).ok()?;
    let wait = Some(Duration::from_millis(1000));
    stream.set_read_timeout(wait).ok()?;
    stream.set_write_timeout(wait).ok()?;
    let request = format!(
        "GET /data.json HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\n\
         Accept-Encoding: identity\r\nConnection: close\r\n\r\n"
    );
    stream.write_all(request.as_bytes()).ok()?;
    let (mut answer, mut part) = (Vec::new(), vec![0; 64 * 1024]);
    let began = Instant::now();
    loop {
        let read = stream.read(&mut part).ok()?;
        if read == 0 {
            break;
        }
        answer.extend_from_slice(&part[..read]);
        if answer.len() > MOST_BYTES || began.elapsed() > Duration::from_secs(3) {
            return None;
        }
    }
    body_of(&String::from_utf8_lossy(&answer)).map(str::to_owned)
}

fn body_of(answer: &str) -> Option<&str> {
    let (head, body) = answer.split_once("\r\n\r\n")?;
    let status = head.split_whitespace().nth(1)?;
    (status == "200").then_some(body)
}

// a tree of parts, with the sensors of each one at the ends
fn libre_hardware_monitor(text: &str) -> Option<Vec<Probe>> {
    fn walk(node: &Json, on: On, found: &mut Vec<Probe>) {
        let picture = node.get("ImageURL").text();
        let on = match picture.rsplit('/').next().unwrap_or("") {
            "cpu.png" => On::Processor,
            "mainboard.png" | "chip.png" => On::Board,
            "nvidia.png" | "ati.png" | "intel.png" | "hdd.png" | "ram.png" | "nic.png"
            | "battery.png" | "power-supply.png" => On::Other,
            _ => on,
        };
        if let Some(degrees) = degrees_in(node.get("Value").text()) {
            found.push(Probe {
                on,
                name: node.get("Text").text().to_owned(),
                degrees,
            });
        }
        for child in node.get("Children").list() {
            walk(child, on, found);
        }
    }
    let mut found = Vec::new();
    walk(&Json::read(text)?, On::Other, &mut found);
    Some(found)
}

// "51,5 °C" or "124.7 °F", none for volts and the like
fn degrees_in(text: &str) -> Option<f32> {
    let (number, unit) = text.split_once('\u{b0}')?;
    let number: f32 = number.trim().replace(',', ".").parse().ok()?;
    celsius(number, unit.trim_start().starts_with('F'))
}

fn celsius(degrees: f32, fahrenheit: bool) -> Option<f32> {
    let degrees = if fahrenheit {
        (degrees - 32.0) / 1.8
    } else {
        degrees
    };
    degrees.is_finite().then_some(degrees)
}

struct Bytes<'a>(&'a [u8]);

impl Bytes<'_> {
    fn four(&self, at: usize) -> Option<[u8; 4]> {
        self.0.get(at..at.checked_add(4)?)?.try_into().ok()
    }

    fn eight(&self, at: usize) -> Option<[u8; 8]> {
        self.0.get(at..at.checked_add(8)?)?.try_into().ok()
    }

    fn count(&self, at: usize) -> Option<usize> {
        Some(u32::from_le_bytes(self.four(at)?) as usize)
    }

    fn float(&self, at: usize) -> Option<f32> {
        Some(f32::from_le_bytes(self.four(at)?))
    }

    // up to the first zero, one byte for each letter
    fn text(&self, at: usize, most: usize) -> Option<String> {
        let bytes = self.0.get(at..at.checked_add(most)?)?;
        let letters = bytes.iter().take_while(|b| **b != 0);
        Some(letters.map(|b| char::from(*b)).collect())
    }

    // where row `i` of a table begins, none past the end
    fn row(&self, start: usize, size: usize, i: usize) -> Option<usize> {
        let at = start.checked_add(size.checked_mul(i)?)?;
        (size > 0 && at.checked_add(size)? <= self.0.len()).then_some(at)
    }
}

fn hwinfo(memory: &[u8], now: u64) -> Option<Vec<Probe>> {
    const HEAT: usize = 1;
    let memory = Bytes(memory);
    let polled = u64::from_le_bytes(memory.eight(12)?);
    if memory.text(0, 4)? != "HWiS" || now.abs_diff(polled) > TOO_OLD {
        return None;
    }
    let table = |at| {
        let [start, size, rows] = [at, at + 4, at + 8].map(|at| memory.count(at));
        Some((start?, size?, rows?))
    };
    let (parts, part_size, _) = table(20)?;
    let (readings, size, rows) = table(32)?;
    let probe = |at: usize| {
        let part = memory.row(parts, part_size, memory.count(at + 4)?)?;
        let fahrenheit = memory.text(at + 268, 16)?.contains('F');
        let value = f64::from_le_bytes(memory.eight(at + 284)?);
        Some(Probe {
            on: hwinfo_part(&memory.text(part + 8, 128)?),
            name: memory.text(at + 12, 128)?,
            degrees: celsius(value as f32, fahrenheit)?,
        })
    };
    let rows = (0..rows).map_while(|i| memory.row(readings, size, i));
    let heat = rows.filter(|at| memory.count(*at) == Some(HEAT));
    Some(heat.filter_map(probe).collect())
}

fn hwinfo_part(name: &str) -> On {
    const OTHERS: [&str; 7] = ["GPU", "S.M.A.R.T", "Drive", "DIMM", "Memory", "Net", "Batt"];
    match name {
        name if name.starts_with("CPU [") => On::Processor,
        name if OTHERS.iter().any(|other| name.starts_with(other)) => On::Other,
        _ => On::Board,
    }
}

fn core_temp(memory: &[u8]) -> Option<Vec<Probe>> {
    let memory = Bytes(memory);
    let (cores, processors) = (memory.count(1536)?, memory.count(1540)?.max(1));
    let [fahrenheit, below_limit] = memory.0.get(2684..2686)? else {
        return None;
    };
    let probe = |i: usize| {
        let mut degrees = memory.float(1544 + i * 4)?;
        if *below_limit != 0 {
            degrees = memory.count(1024 + i / cores * 4)? as f32 - degrees;
        }
        Some(Probe {
            on: On::Processor,
            name: format!("Core {i}"),
            degrees: celsius(degrees, *fahrenheit != 0)?,
        })
    };
    let all = cores.checked_mul(processors)?.min(256);
    (0..all).map(probe).collect()
}

// <temp><id>TCPU</id><label>CPU</label><value>47</value></temp>
fn aida(memory: &[u8]) -> Option<Vec<Probe>> {
    let text = Bytes(memory).text(0, memory.len())?;
    let probe = |entry: &str| {
        let part = |name: &str| {
            let (_, rest) = entry.split_once(&format!("<{name}>"))?;
            Some(rest.split_once("</")?.0)
        };
        let on = match part("id")? {
            id if id.starts_with("TCPU") || id.starts_with("TCC") => On::Processor,
            id if ["TGPU", "THDD", "TSSD", "TDIMM"]
                .iter()
                .any(|other| id.starts_with(other)) =>
            {
                On::Other
            }
            _ => On::Board,
        };
        Some(Probe {
            on,
            name: part("label")?.to_owned(),
            degrees: part("value")?.trim().replace(',', ".").parse().ok()?,
        })
    };
    let entries = text.split("<temp>").skip(1);
    Some(entries.filter_map(probe).collect())
}

fn afterburner(memory: &[u8], now: u64) -> Option<Vec<Probe>> {
    let memory = Bytes(memory);
    let polled = memory.count(20)? as u64;
    if memory.text(0, 4)? != "MHAM" || now.abs_diff(polled) > TOO_OLD {
        return None;
    }
    let [start, rows, size] = [8, 12, 16].map(|at| memory.count(at));
    let probe = |at: usize| {
        let name = memory.text(at, 260)?;
        let unit = memory.text(at + 260, 260)?;
        let warm = name.starts_with("CPU") && name.ends_with("temperature");
        let degrees = memory.float(at + 1300)?;
        warm.then_some(Probe {
            on: On::Processor,
            name,
            degrees: celsius(degrees, unit.ends_with('F'))?,
        })
    };
    let rows = (0..rows?).map_while(|i| memory.row(start?, size?, i));
    Some(rows.filter_map(probe).collect())
}

// a copy of what another program shares under this name
fn shared(name: PCWSTR) -> Option<Vec<u8>> {
    unsafe {
        let file = OpenFileMappingW(FILE_MAP_READ.0, false, name).ok()?;
        let view = MapViewOfFile(file, FILE_MAP_READ, 0, 0, 0);
        let mut copy = None;
        if !view.Value.is_null() {
            let mut info = MEMORY_BASIC_INFORMATION::default();
            let size = std::mem::size_of_val(&info);
            let known = VirtualQuery(Some(view.Value), &mut info, size) == size;
            if known && info.State == MEM_COMMIT {
                let mut bytes = vec![0u8; info.RegionSize.min(MOST_BYTES)];
                let from = view.Value.cast::<u8>();
                std::ptr::copy_nonoverlapping(from, bytes.as_mut_ptr(), bytes.len());
                copy = Some(bytes);
            }
            let _ = UnmapViewOfFile(view);
        }
        let _ = CloseHandle(file);
        copy
    }
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;

    use super::*;
    use crate::features::heat::{find, Heat};

    fn put(memory: &mut [u8], at: usize, bytes: &[u8]) {
        memory[at..at + bytes.len()].copy_from_slice(bytes);
    }

    fn numbers(memory: &mut [u8], at: usize, all: &[u32]) {
        for (i, number) in all.iter().enumerate() {
            put(memory, at + i * 4, &number.to_le_bytes());
        }
    }

    fn heat(processor: f32, case: Option<f32>) -> Heat {
        Heat {
            processor: Some(processor),
            case,
        }
    }

    const TREE: &str = r#"{"id":0,"Text":"Sensor","Value":"Value","ImageURL":"","Children":[
        {"Text":"PC","Value":"","ImageURL":"images_icon/computer.png","Children":[
        {"Text":"PRO H610M-E","Value":"","ImageURL":"images_icon/mainboard.png","Children":[
         {"Text":"Nuvoton NCT6687D","Value":"","ImageURL":"images_icon/chip.png","Children":[
          {"Text":"Voltages","Value":"","ImageURL":"images_icon/voltage.png","Children":[
           {"Text":"System","Value":"12,000 V","ImageURL":"images/transparent.png","Children":[]}]},
          {"Text":"Temperatures","Value":"","ImageURL":"images_icon/temperature.png","Children":[
           {"Text":"CPU","Value":"47,0 \u00B0C","RawValue":47,"Children":[]},
           {"Text":"System","Value":"42,5 °C","RawValue":42.5,"Children":[]}]}]}]},
        {"Text":"Intel Core i3-12100","Value":"","ImageURL":"images_icon/cpu.png","Children":[
         {"Text":"Temperatures","Value":"","ImageURL":"images_icon/temperature.png","Children":[
          {"Text":"CPU Package","Value":"51,0 °C","Children":[]},
          {"Text":"CPU Core #1","Value":"-","Children":[]}]}]},
        {"Text":"RTX 5060","Value":"","ImageURL":"images_icon/nvidia.png","Children":[
         {"Text":"System","Value":"99,0 °C","Children":[]}]}]}]}"#;

    #[test]
    fn libre_hardware_monitor_is_understood() {
        let read = |text: &str| find(libre_hardware_monitor(text));
        assert_eq!(read(TREE), heat(51.0, Some(42.5)));
        let american = TREE.replace("51,0 °C", "123.8 °F");
        assert!((read(&american).processor.unwrap() - 51.0).abs() < 0.01);
        assert_eq!(libre_hardware_monitor("<html>a printer</html>"), None);
    }

    #[test]
    fn a_web_server_is_asked_politely_and_never_waited_for() {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        let answers = std::thread::spawn(move || {
            let mut asked = String::new();
            for answer in [
                "HTTP/1.1 200 OK\r\nA: b\r\n\r\n{}",
                "HTTP/1.1 401 No\r\n\r\n{}",
            ] {
                let (mut stream, _) = server.accept().unwrap();
                let mut part = [0; 1024];
                let read = stream.read(&mut part).unwrap();
                asked = String::from_utf8_lossy(&part[..read]).into_owned();
                stream.write_all(answer.as_bytes()).unwrap();
            }
            // this one is left without an answer
            let quiet = server.accept();
            std::thread::sleep(Duration::from_millis(1500));
            drop(quiet);
            asked
        });
        assert_eq!(ask(port).as_deref(), Some("{}"));
        assert_eq!(ask(port), None);
        let began = Instant::now();
        assert_eq!(ask(port), None);
        assert!(began.elapsed() < Duration::from_millis(1450));
        assert!(answers.join().unwrap().starts_with("GET /data.json"));
    }

    fn hwinfo_sample() -> Vec<u8> {
        let mut memory = vec![0; 4096];
        put(&mut memory, 0, b"HWiS");
        put(&mut memory, 12, &1000u64.to_le_bytes());
        let (parts, readings) = (48, 48 + 2 * 264);
        numbers(&mut memory, 20, &[parts, 264, 2, readings, 316, 3]);
        for (i, name) in ["CPU [#0]: Intel Core i3-12100: DTS", "MSI PRO (Nuvoton)"]
            .iter()
            .enumerate()
        {
            put(&mut memory, 48 + i * 264 + 8, name.as_bytes());
        }
        let rows = [
            (1, 0, "CPU Package", 51.0),
            (3, 1, "System", 900.0),
            (1, 1, "System", 42.5),
        ];
        for (i, (kind, part, name, value)) in rows.into_iter().enumerate() {
            let at = readings as usize + i * 316;
            numbers(&mut memory, at, &[kind, part]);
            put(&mut memory, at + 12, name.as_bytes());
            put(&mut memory, at + 268, b"\xb0C");
            put(&mut memory, at + 284, &f64::to_le_bytes(value));
        }
        memory
    }

    #[test]
    fn hwinfo_is_understood() {
        let memory = hwinfo_sample();
        assert_eq!(find(hwinfo(&memory, 1010)), heat(51.0, Some(42.5)));
        assert_eq!(hwinfo(&memory, 5000), None, "it stopped long ago");
    }

    #[test]
    fn core_temp_is_understood() {
        let mut memory = vec![0; 4096];
        numbers(&mut memory, 1024, &[100]);
        numbers(&mut memory, 1536, &[2, 1]);
        put(&mut memory, 1544, &48f32.to_le_bytes());
        put(&mut memory, 1548, &52f32.to_le_bytes());
        assert_eq!(find(core_temp(&memory)), heat(52.0, None));
        memory[2685] = 1;
        assert_eq!(find(core_temp(&memory)), heat(52.0, None), "100 - 48");
        numbers(&mut memory, 1536, &[0, 0]);
        assert_eq!(core_temp(&memory), Some(Vec::new()));
    }

    #[test]
    fn aida_is_understood() {
        let text = "<sys><id>SCPUCLK</id><label>CPU Clock</label><value>4090</value></sys>\
            <temp><id>TMOBO</id><label>Motherboard</label><value>38</value></temp>\
            <temp><id>TCPUPKG</id><label>CPU Package</label><value>51</value></temp>\
            <temp><id>TGPU1DIO</id><label>GPU Diode</label><value>70</value></temp>\0<temp>";
        assert_eq!(find(aida(text.as_bytes())), heat(51.0, Some(38.0)));
    }

    #[test]
    fn afterburner_is_understood() {
        let mut memory = vec![0; 32 + 2 * 1324];
        put(&mut memory, 0, b"MHAM");
        numbers(&mut memory, 8, &[32, 2, 1324, 1000]);
        for (i, (name, value)) in [("GPU temperature", 70f32), ("CPU temperature", 51.0)]
            .into_iter()
            .enumerate()
        {
            put(&mut memory, 32 + i * 1324, name.as_bytes());
            put(&mut memory, 32 + i * 1324 + 1300, &value.to_le_bytes());
        }
        assert_eq!(find(afterburner(&memory, 1000)), heat(51.0, None));
    }

    // whatever another program leaves there, it must never bring us down
    #[test]
    fn broken_memory_is_harmless() {
        let whole = hwinfo_sample();
        for len in (0..whole.len()).step_by(7) {
            hwinfo(&whole[..len], 1000);
            core_temp(&whole[..len]);
            afterburner(&whole[..len], 1000);
            aida(&whole[..len]);
        }
        for at in (0..60).step_by(4) {
            let mut wild = whole.clone();
            wild[at..at + 4].fill(0xff);
            hwinfo(&wild, 1000);
            wild[..4].copy_from_slice(b"MHAM");
            afterburner(&wild, 1000);
        }
        core_temp(&vec![0xff; 4096]);
    }

    #[test]
    fn asking_this_computer_is_quick() {
        let began = Instant::now();
        println!("{:?}", find(sources()));
        assert!(began.elapsed() < Duration::from_secs(4));
    }
}
