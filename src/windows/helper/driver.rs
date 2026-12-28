// pawnio is a signed driver that runs small signed modules. each module only allows
// what it was made for
use std::ffi::c_void;
use std::path::Path;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{
    CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::Power::{
    PlatformRoleMobile, PlatformRoleSlate, PowerDeterminePlatformRoleEx, POWER_PLATFORM_ROLE_V2,
};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
use windows::Win32::System::Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject};
use windows::Win32::System::IO::DeviceIoControl;

use super::share::Rights;

const LOAD: u32 = 0xA1B2_2084;
const EXECUTE: u32 = 0xA1B2_2104;
const NAME: usize = 32;
const PATIENCE_MS: u32 = 100;

// one function of a module, with as many numbers back as it promises
pub trait Calls {
    fn call(&self, name: &str, input: &[u64], output: &mut [u64]) -> Option<()>;

    fn get(&self, name: &str, input: &[u64]) -> Option<u64> {
        let mut output = [0];
        self.call(name, input, &mut output)?;
        Some(output[0])
    }

    fn tell(&self, name: &str, input: &[u64]) -> Option<()> {
        self.call(name, input, &mut [])
    }
}

pub struct Module(HANDLE);

impl Module {
    // fails too if the module is for another processor
    pub fn load(file: &Path) -> Option<Self> {
        let bytes = std::fs::read(file).ok()?;
        let handle = unsafe {
            CreateFileW(
                w!(r"\\?\GLOBALROOT\Device\PawnIO"),
                (GENERIC_READ | GENERIC_WRITE).0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_FLAGS_AND_ATTRIBUTES(0),
                None,
            )
        };
        let module = Self(handle.ok()?);
        module.control(LOAD, &bytes, &mut [])?;
        Some(module)
    }

    fn control(&self, code: u32, input: &[u8], output: &mut [u64]) -> Option<()> {
        let (from, size) = (input.as_ptr().cast::<c_void>(), input.len() as u32);
        let room = std::mem::size_of_val(output) as u32;
        let to = (room > 0).then_some(output.as_mut_ptr().cast::<c_void>());
        let mut written = 0;
        unsafe {
            DeviceIoControl(
                self.0,
                code,
                Some(from),
                size,
                to,
                room,
                Some(&mut written),
                None,
            )
        }
        .ok()?;
        (written >= room).then_some(())
    }
}

impl Calls for Module {
    fn call(&self, name: &str, input: &[u64], output: &mut [u64]) -> Option<()> {
        self.control(EXECUTE, &packed(name, input), output)
    }
}

impl Drop for Module {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

// the name with zeros behind it, then the numbers
fn packed(name: &str, input: &[u64]) -> Vec<u8> {
    let mut all = name.as_bytes()[..name.len().min(NAME - 1)].to_vec();
    all.resize(NAME, 0);
    all.extend(input.iter().flat_map(|number| number.to_le_bytes()));
    all
}

// all monitoring programs share these names, so that only one of them talks to a chip
// at a time
pub const BOARD: PCWSTR = w!("Global\\Access_ISABUS.HTP.Method");
pub const PCI: PCWSTR = w!("Global\\Access_PCI");

pub struct Turn(HANDLE);

impl Turn {
    pub fn wait(name: PCWSTR) -> Option<Self> {
        let everyone = Rights::new(w!("D:(A;;GA;;;WD)"))?;
        unsafe {
            let mutex = CreateMutexW(Some(&everyone.attributes()), false, name).ok()?;
            let turn = WaitForSingleObject(mutex, PATIENCE_MS);
            if turn == WAIT_OBJECT_0 || turn == WAIT_ABANDONED {
                return Some(Self(mutex));
            }
            let _ = CloseHandle(mutex);
            None
        }
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        unsafe {
            let _ = ReleaseMutex(self.0);
            let _ = CloseHandle(self.0);
        }
    }
}

// there is no case to measure, and their board chips are different
pub fn is_laptop() -> bool {
    let role = unsafe { PowerDeterminePlatformRoleEx(POWER_PLATFORM_ROLE_V2) };
    role == PlatformRoleMobile || role == PlatformRoleSlate
}

pub fn board_maker() -> String {
    let bios = w!("HARDWARE\\DESCRIPTION\\System\\BIOS");
    registry(bios, w!("BaseBoardManufacturer")).unwrap_or_default()
}

pub fn processor_name() -> String {
    let first = w!("HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0");
    registry(first, w!("ProcessorNameString")).unwrap_or_default()
}

fn registry(key: PCWSTR, name: PCWSTR) -> Option<String> {
    let mut text = [0u16; 256];
    let mut size = std::mem::size_of_val(&text) as u32;
    let to = text.as_mut_ptr().cast::<c_void>();
    let all = HKEY_LOCAL_MACHINE;
    unsafe {
        RegGetValueW(
            all,
            key,
            name,
            RRF_RT_REG_SZ,
            None,
            Some(to),
            Some(&mut size),
        )
    }
    .ok()
    .ok()?;
    let end = text.iter().position(|c| *c == 0)?;
    Some(String::from_utf16_lossy(&text[..end]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_is_a_name_and_numbers() {
        let bytes = packed("ioctl_read_msr", &[0x1b1, u64::MAX]);
        assert_eq!(bytes.len(), 32 + 16);
        assert_eq!(&bytes[..15], b"ioctl_read_msr\0");
        assert_eq!(bytes[32..36], [0xb1, 1, 0, 0]);
        assert_eq!(packed(&"x".repeat(80), &[])[31], 0);
    }

    #[test]
    fn this_computer_has_names() {
        assert!(!processor_name().is_empty());
        println!(
            "{} on {}, laptop {}",
            processor_name(),
            board_maker(),
            is_laptop()
        );
        let missing = registry(w!("HARDWARE\\DESCRIPTION\\System"), w!("nothing here"));
        assert_eq!(missing, None);
    }

    #[test]
    fn only_one_gets_a_turn() {
        let name = w!("Local\\Mochipill.TestTurn");
        let mine = Turn::wait(name).unwrap();
        let other =
            std::thread::spawn(move || Turn::wait(w!("Local\\Mochipill.TestTurn")).is_some());
        assert!(!other.join().unwrap());
        drop(mine);
        assert!(Turn::wait(name).is_some());
    }

    #[test]
    fn without_the_file_there_is_no_module() {
        assert!(Module::load(Path::new("nowhere.bin")).is_none());
    }
}
