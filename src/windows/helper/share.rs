// the few numbers that go from the service to the pill. people can only read them and
// ask for new ones
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{
    CloseHandle, LocalFree, BOOL, HANDLE, HLOCAL, INVALID_HANDLE_VALUE,
};
use windows::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows::Win32::System::Memory::{
    CreateFileMappingW, MapViewOfFile, OpenFileMappingW, UnmapViewOfFile, FILE_MAP_READ,
    FILE_MAP_WRITE, MEMORY_MAPPED_VIEW_ADDRESS, PAGE_READWRITE,
};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::{CreateEventW, OpenEventW, SetEvent, EVENT_MODIFY_STATE};

use crate::features::heat::Heat;

const MAGIC: u32 = u32::from_le_bytes(*b"Moch");
const VERSION: u32 = 1;
const PATIENCE: Duration = Duration::from_millis(700);
const TOO_OLD_MS: u32 = 15_000;

const NUMBERS: PCWSTR = w!("Global\\Mochipill.Heat");
const ASKED: PCWSTR = w!("Global\\Mochipill.Heat.Asked");

// who may use a named thing
pub struct Rights(PSECURITY_DESCRIPTOR);

impl Rights {
    pub fn new(text: PCWSTR) -> Option<Self> {
        let mut rights = PSECURITY_DESCRIPTOR::default();
        let made = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                text,
                SDDL_REVISION_1,
                &mut rights,
                None,
            )
        };
        made.ok()?;
        Some(Self(rights))
    }

    pub fn attributes(&self) -> SECURITY_ATTRIBUTES {
        SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: self.0 .0,
            bInheritHandle: BOOL(0),
        }
    }
}

impl Drop for Rights {
    fn drop(&mut self) {
        let _ = unsafe { LocalFree(HLOCAL(self.0 .0)) };
    }
}

#[repr(C)]
struct Numbers {
    magic: AtomicU32,
    version: AtomicU32,
    // goes up with every reading
    count: AtomicU32,
    at: AtomicU32,
    processor: AtomicU32,
    case: AtomicU32,
    chip: AtomicU32,
}

struct View {
    file: HANDLE,
    view: MEMORY_MAPPED_VIEW_ADDRESS,
}

impl View {
    fn numbers(&self) -> &Numbers {
        unsafe { &*self.view.Value.cast::<Numbers>() }
    }
}

impl Drop for View {
    fn drop(&mut self) {
        unsafe {
            if !self.view.Value.is_null() {
                let _ = UnmapViewOfFile(self.view);
            }
            let _ = CloseHandle(self.file);
        }
    }
}

pub struct Desk {
    view: View,
    pub asked: HANDLE,
}

impl Desk {
    pub fn open() -> Option<Self> {
        Self::named(NUMBERS, ASKED)
    }

    fn named(numbers: PCWSTR, asked: PCWSTR) -> Option<Self> {
        // the owner everything, people at this computer only look and ask
        let look = Rights::new(w!("D:P(A;;GA;;;SY)(A;;GA;;;OW)(A;;GR;;;IU)"))?;
        let ask = Rights::new(w!("D:P(A;;GA;;;SY)(A;;GA;;;OW)(A;;0x100002;;;IU)"))?;
        unsafe {
            let file = CreateFileMappingW(
                INVALID_HANDLE_VALUE,
                Some(&look.attributes()),
                PAGE_READWRITE,
                0,
                std::mem::size_of::<Numbers>() as u32,
                numbers,
            );
            let file = file.ok()?;
            let view = View {
                file,
                view: MapViewOfFile(file, FILE_MAP_WRITE, 0, 0, 0),
            };
            if view.view.Value.is_null() {
                return None;
            }
            let asked = CreateEventW(Some(&ask.attributes()), false, false, asked).ok()?;
            Some(Self { view, asked })
        }
    }

    pub fn put(&self, heat: Heat, chip: u32) {
        let all = self.view.numbers();
        let put = |to: &AtomicU32, value: u32| to.store(value, Ordering::Release);
        let bits = |degrees: Option<f32>| degrees.unwrap_or(f32::NAN).to_bits();
        put(&all.processor, bits(heat.processor));
        put(&all.case, bits(heat.case));
        put(&all.chip, chip);
        put(&all.at, now());
        put(&all.version, VERSION);
        put(&all.magic, MAGIC);
        all.count.fetch_add(1, Ordering::Release);
    }
}

impl Drop for Desk {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.asked) };
    }
}

fn now() -> u32 {
    unsafe { GetTickCount64() as u32 }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Answer {
    pub heat: Heat,
    pub chip: u32,
}

// none if the service is not installed or hangs
pub fn ask() -> Option<Answer> {
    ask_named(NUMBERS, ASKED)
}

fn ask_named(numbers: PCWSTR, asked: PCWSTR) -> Option<Answer> {
    unsafe {
        let file = OpenFileMappingW(FILE_MAP_READ.0, false, numbers).ok()?;
        let view = View {
            file,
            view: MapViewOfFile(file, FILE_MAP_READ, 0, 0, std::mem::size_of::<Numbers>()),
        };
        if view.view.Value.is_null() {
            return None;
        }
        let all = view.numbers();
        let get = |from: &AtomicU32| from.load(Ordering::Acquire);
        let before = get(&all.count);
        let bell = OpenEventW(EVENT_MODIFY_STATE, false, asked).ok()?;
        let _ = SetEvent(bell);
        let _ = CloseHandle(bell);
        let began = Instant::now();
        while get(&all.count) == before && began.elapsed() < PATIENCE {
            std::thread::sleep(Duration::from_millis(15));
        }
        let fresh = now().wrapping_sub(get(&all.at)) < TOO_OLD_MS;
        if get(&all.magic) != MAGIC || get(&all.version) != VERSION || !fresh {
            return None;
        }
        let degrees = |from| Some(f32::from_bits(get(from))).filter(|d| d.is_finite());
        Some(Answer {
            heat: Heat {
                processor: degrees(&all.processor),
                case: degrees(&all.case),
            },
            chip: get(&all.chip),
        })
    }
}

#[cfg(test)]
mod tests {
    use windows::Win32::System::Threading::WaitForSingleObject;

    use super::*;

    #[test]
    fn asked_and_answered() {
        let (numbers, asked) = (
            w!("Local\\Mochipill.TestHeat"),
            w!("Local\\Mochipill.TestAsked"),
        );
        assert_eq!(ask_named(numbers, asked), None, "nobody is there");
        let desk = Desk::named(numbers, asked).unwrap();
        assert_eq!(ask_named(numbers, asked), None, "nothing was read yet");
        let heat = Heat {
            processor: Some(51.0),
            case: None,
        };
        unsafe { WaitForSingleObject(desk.asked, 0) };
        let asks = std::thread::spawn(|| {
            ask_named(
                w!("Local\\Mochipill.TestHeat"),
                w!("Local\\Mochipill.TestAsked"),
            )
        });
        assert_eq!(
            unsafe { WaitForSingleObject(desk.asked, 5000) }.0,
            0,
            "it asks"
        );
        desk.put(heat, 0xd592);
        let answer = Answer { heat, chip: 0xd592 };
        assert_eq!(asks.join().unwrap(), Some(answer));
        // it hangs, but the last number is still good
        assert_eq!(ask_named(numbers, asked), Some(answer));
        desk.view.numbers().at.fetch_sub(20_000, Ordering::Relaxed);
        assert_eq!(ask_named(numbers, asked), None, "too old");
    }

    // github runs this one after it installed the service
    #[test]
    #[ignore]
    fn the_service_answers() {
        println!("{:?}", ask().expect("the service does not answer"));
    }
}
