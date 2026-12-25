use island::features::weather::{self, Place};

use windows::core::HSTRING;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    DialogBoxIndirectParamW, EndDialog, GetDlgItemTextW, SetDlgItemTextW, SetForegroundWindow,
    BS_DEFPUSHBUTTON, DLGTEMPLATE, DS_CENTER, DS_SETFONT, ES_AUTOHSCROLL, IDCANCEL, IDOK,
    WM_COMMAND, WM_INITDIALOG, WS_BORDER, WS_CAPTION, WS_CHILD, WS_EX_TOPMOST, WS_POPUP,
    WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
};

const TEXT: u16 = 10;
const CITY: u16 = 11;
const BUTTON: u16 = 0x80;
const EDIT: u16 = 0x81;
const LABEL: u16 = 0x82;

// a dialog template, which windows wants as one block of memory
struct Template(Vec<u16>);

impl Template {
    fn new(title: &str, size: [u16; 2], items: u16) -> Self {
        let style = WS_POPUP.0 | WS_CAPTION.0 | WS_SYSMENU.0 | (DS_CENTER | DS_SETFONT) as u32;
        let mut t = Self(Vec::new());
        t.long(style);
        t.long(WS_EX_TOPMOST.0);
        t.0.extend([items, 0, 0, size[0], size[1], 0, 0]);
        t.text(title);
        t.0.push(9);
        t.text("Segoe UI");
        t
    }

    fn long(&mut self, value: u32) {
        self.0.extend([value as u16, (value >> 16) as u16]);
    }

    fn text(&mut self, text: &str) {
        self.0.extend(text.encode_utf16().chain([0]));
    }

    fn item(mut self, class: u16, id: u16, style: u32, place: [u16; 4], text: &str) -> Self {
        // each one starts on a multiple of four bytes
        if self.0.len() % 2 == 1 {
            self.0.push(0);
        }
        self.long(style | WS_CHILD.0 | WS_VISIBLE.0);
        self.long(0);
        self.0.extend(place);
        self.0.extend([id, 0xffff, class]);
        self.text(text);
        self.0.push(0);
        self
    }
}

fn city_template() -> Vec<u32> {
    let tab = WS_TABSTOP.0;
    let (ok, cancel) = (IDOK.0 as u16, IDCANCEL.0 as u16);
    let edit = tab | WS_BORDER.0 | ES_AUTOHSCROLL as u32;
    let template = Template::new("Mochipill weather", [190, 66], 4)
        .item(
            LABEL,
            TEXT,
            0,
            [10, 8, 170, 10],
            "City to show the weather for:",
        )
        .item(EDIT, CITY, edit, [10, 21, 170, 13], "")
        .item(
            BUTTON,
            ok,
            tab | BS_DEFPUSHBUTTON as u32,
            [76, 44, 50, 14],
            "OK",
        )
        .item(BUTTON, cancel, tab, [130, 44, 50, 14], "Cancel");
    // the start has to be aligned too
    let mut memory = vec![0u32; template.0.len() / 2 + 1];
    unsafe {
        let start = memory.as_mut_ptr().cast::<u16>();
        std::ptr::copy_nonoverlapping(template.0.as_ptr(), start, template.0.len());
    }
    memory
}

// waits until a city was found or the window is closed
pub fn for_city() -> Option<Place> {
    let template = city_template();
    let mut place: Option<Place> = None;
    unsafe {
        DialogBoxIndirectParamW(
            None,
            template.as_ptr().cast::<DLGTEMPLATE>(),
            None,
            Some(answer),
            LPARAM(std::ptr::addr_of_mut!(place) as isize),
        );
    }
    place
}

thread_local! {
    static FOUND: std::cell::Cell<isize> = const { std::cell::Cell::new(0) };
}

unsafe extern "system" fn answer(window: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> isize {
    match msg {
        WM_INITDIALOG => {
            FOUND.set(lparam.0);
            let _ = SetForegroundWindow(window);
            return 1;
        }
        WM_COMMAND if wparam.0 as u16 == IDCANCEL.0 as u16 => {
            let _ = EndDialog(window, 0);
        }
        WM_COMMAND if wparam.0 as u16 == IDOK.0 as u16 => {
            let mut text = [0u16; 128];
            let len = GetDlgItemTextW(window, CITY.into(), &mut text) as usize;
            let city = String::from_utf16_lossy(&text[..len]);
            if city.trim().is_empty() {
                return 1;
            }
            let problem = match weather::find(&city) {
                Ok(Some(place)) => {
                    *(FOUND.get() as *mut Option<Place>) = Some(place);
                    let _ = EndDialog(window, 1);
                    return 1;
                }
                Ok(None) => format!("Could not find {}. Try another name:", city.trim()),
                Err(_) => "No answer. Is the internet working?".to_owned(),
            };
            let _ = SetDlgItemTextW(window, TEXT.into(), &HSTRING::from(problem));
        }
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateDialogIndirectParamW, DestroyWindow, GetDlgItem,
    };

    #[test]
    fn windows_understands_the_dialog() {
        let template = city_template();
        unsafe {
            // never shown
            let start = template.as_ptr().cast::<DLGTEMPLATE>();
            let window = CreateDialogIndirectParamW(None, start, None, None, LPARAM(0)).unwrap();
            for id in [TEXT, CITY, IDOK.0 as u16, IDCANCEL.0 as u16] {
                assert!(GetDlgItem(window, id.into()).is_ok(), "no item {id}");
            }
            SetDlgItemTextW(window, CITY.into(), &HSTRING::from("Oslo")).unwrap();
            let mut text = [0u16; 16];
            assert_eq!(GetDlgItemTextW(window, CITY.into(), &mut text), 4);
            DestroyWindow(window).unwrap();
        }
    }
}
