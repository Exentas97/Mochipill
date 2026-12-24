use windows::core::{w, Result, PCWSTR};
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{
    GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE,
};
use windows::Win32::System::Ole::CF_UNICODETEXT;

const LONGEST: usize = 1 << 20;

struct Opened;

impl Opened {
    fn by(window: HWND) -> Result<Self> {
        unsafe { OpenClipboard(window)? };
        Ok(Self)
    }
}

impl Drop for Opened {
    fn drop(&mut self) {
        let _ = unsafe { CloseClipboard() };
    }
}

// fails while another program has the clipboard open
pub fn read(window: HWND) -> Result<Option<String>> {
    let _opened = Opened::by(window)?;
    let has_text = unsafe { IsClipboardFormatAvailable(CF_UNICODETEXT.0.into()) }.is_ok();
    if !has_text || is_private() {
        return Ok(None);
    }
    let bytes = data(CF_UNICODETEXT.0.into()).unwrap_or_default();
    let units = bytes
        .chunks_exact(2)
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
        .take_while(|unit| *unit != 0);
    let text = String::from_utf16_lossy(&units.collect::<Vec<_>>());
    Ok((!text.trim().is_empty()).then_some(text))
}

// password managers mark what they copy with these
fn is_private() -> bool {
    let id = |name: PCWSTR| unsafe { RegisterClipboardFormatW(name) };
    let has = |name| unsafe { IsClipboardFormatAvailable(id(name)) }.is_ok();
    let not_kept = |name| has(name) && data(id(name)).is_some_and(|d| d.iter().all(|b| *b == 0));
    has(w!("ExcludeClipboardContentFromMonitorProcessing"))
        || has(w!("Clipboard Viewer Ignore"))
        || not_kept(w!("CanIncludeInClipboardHistory"))
}

fn data(format: u32) -> Option<Vec<u8>> {
    unsafe {
        let memory = HGLOBAL(GetClipboardData(format).ok()?.0);
        let size = GlobalSize(memory);
        let start = GlobalLock(memory).cast::<u8>();
        if start.is_null() || size > LONGEST {
            return None;
        }
        let bytes = std::slice::from_raw_parts(start, size).to_vec();
        let _ = GlobalUnlock(memory);
        Some(bytes)
    }
}

pub fn write(window: HWND, text: &str) -> Result<()> {
    let units: Vec<u16> = text.encode_utf16().chain([0]).collect();
    let _opened = Opened::by(window)?;
    unsafe {
        EmptyClipboard()?;
        let memory = GlobalAlloc(GMEM_MOVEABLE, units.len() * 2)?;
        let start = GlobalLock(memory).cast::<u16>();
        std::ptr::copy_nonoverlapping(units.as_ptr(), start, units.len());
        let _ = GlobalUnlock(memory);
        // windows owns the memory from here, unless this fails
        if let Err(error) = SetClipboardData(CF_UNICODETEXT.0.into(), HANDLE(memory.0)) {
            let _ = GlobalFree(memory);
            return Err(error);
        }
    }
    Ok(())
}
