use std::ffi::c_void;

pub use windows::core::Result;
use windows::core::{w, Error, HSTRING, PCWSTR};
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders,
    WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetOption,
    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_DISABLE_REDIRECTS, WINHTTP_FLAG_SECURE,
    WINHTTP_OPTION_DISABLE_FEATURE, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_LOCATION,
    WINHTTP_QUERY_STATUS_CODE,
};

const MAX_BYTES: usize = 64 * 1024 * 1024;

struct Handle(*mut c_void);

impl Handle {
    fn new(raw: *mut c_void) -> Result<Self> {
        if raw.is_null() {
            Err(Error::from_win32())
        } else {
            Ok(Self(raw))
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}

// fields drop in order, request first
pub struct Request {
    request: Handle,
    _connection: Handle,
    _session: Handle,
}

impl Request {
    pub fn send(host: &str, path: &str, follow: bool) -> Result<Self> {
        unsafe {
            let session = Handle::new(WinHttpOpen(
                w!("Mochipill"),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                PCWSTR::null(),
                PCWSTR::null(),
                0,
            ))?;
            let connection = Handle::new(WinHttpConnect(session.0, &HSTRING::from(host), 443, 0))?;
            let request = Handle::new(WinHttpOpenRequest(
                connection.0,
                w!("GET"),
                &HSTRING::from(path),
                PCWSTR::null(),
                PCWSTR::null(),
                std::ptr::null(),
                WINHTTP_FLAG_SECURE,
            ))?;
            if !follow {
                WinHttpSetOption(
                    Some(request.0),
                    WINHTTP_OPTION_DISABLE_FEATURE,
                    Some(&WINHTTP_DISABLE_REDIRECTS.to_ne_bytes()),
                )?;
            }
            WinHttpSendRequest(request.0, None, None, 0, 0, 0)?;
            WinHttpReceiveResponse(request.0, std::ptr::null_mut())?;
            Ok(Self {
                request,
                _connection: connection,
                _session: session,
            })
        }
    }

    pub fn location(&self) -> Option<String> {
        let mut text = [0u16; 512];
        let mut bytes = std::mem::size_of_val(&text) as u32;
        unsafe {
            WinHttpQueryHeaders(
                self.request.0,
                WINHTTP_QUERY_LOCATION,
                PCWSTR::null(),
                Some(text.as_mut_ptr().cast()),
                &mut bytes,
                std::ptr::null_mut(),
            )
        }
        .ok()?;
        Some(String::from_utf16_lossy(&text[..bytes as usize / 2]))
    }

    fn status(&self) -> Result<u32> {
        let (mut status, mut bytes) = (0u32, 4u32);
        unsafe {
            WinHttpQueryHeaders(
                self.request.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                PCWSTR::null(),
                Some(std::ptr::addr_of_mut!(status).cast()),
                &mut bytes,
                std::ptr::null_mut(),
            )?;
        }
        Ok(status)
    }

    pub fn body(&self) -> Result<Vec<u8>> {
        if self.status()? != 200 {
            return Err(E_FAIL.into());
        }
        let mut body = Vec::new();
        let mut chunk = vec![0u8; 64 * 1024];
        loop {
            let mut read = 0;
            unsafe {
                WinHttpReadData(
                    self.request.0,
                    chunk.as_mut_ptr().cast(),
                    chunk.len() as u32,
                    &mut read,
                )?;
            }
            if read == 0 {
                return Ok(body);
            }
            body.extend_from_slice(&chunk[..read as usize]);
            if body.len() > MAX_BYTES {
                return Err(E_FAIL.into());
            }
        }
    }
}
