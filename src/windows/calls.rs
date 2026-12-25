use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use windows::core::{w, Result, VARIANT};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationInvokePattern,
    TreeScope_Descendants, UIA_ButtonControlTypeId, UIA_ControlTypePropertyId, UIA_InvokePatternId,
    UIA_TextControlTypeId, UIA_CONTROLTYPE_ID,
};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, IsWindowVisible};

use crate::model::{Call, Reply};
use crate::platform::apps;

const EVERY: Duration = Duration::from_millis(600);

const ANSWER: [&str; 8] = [
    "answer",
    "contestar",
    "annehmen",
    "r\u{e9}pondre",
    "d\u{e9}crocher",
    "atender",
    "rispondi",
    "yan\u{131}tla",
];
// invitations have these too, so they only count when the text is about a call
const ACCEPT: [&str; 6] = [
    "accept", "aceptar", "accepter", "aceitar", "accetta", "kabul et",
];
const CALL: [&str; 7] = [
    "call", "llamada", "anruf", "appel", "chamada", "chiamata", "arama",
];
const DECLINE: [&str; 9] = [
    "decline", "reject", "ignore", "rechazar", "ablehnen", "refuser", "recusar", "rifiuta",
    "reddet",
];

enum Ask {
    Listen(bool),
    Reply(Reply),
}

// calls that ring in a windows notification, answered with the buttons in it
pub struct Calls {
    ringing: Arc<Mutex<Option<Call>>>,
    ask: Sender<Ask>,
    on: bool,
}

impl Calls {
    pub fn start(wake: impl Fn() + Send + 'static) -> Self {
        let ringing = Arc::new(Mutex::new(None));
        let shared = ringing.clone();
        let (ask, asked) = channel();
        std::thread::spawn(move || {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }
            let mut on = false;
            loop {
                let ask = if on {
                    asked.recv_timeout(EVERY)
                } else {
                    asked.recv().map_err(|_| RecvTimeoutError::Disconnected)
                };
                let mut reply = None;
                match ask {
                    Ok(Ask::Listen(listen)) => on = listen,
                    Ok(Ask::Reply(chosen)) => reply = Some(chosen),
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                }
                let found = if on { look(reply) } else { None };
                let mut shared = shared.lock().unwrap();
                if *shared != found {
                    *shared = found;
                    drop(shared);
                    wake();
                }
            }
        });
        Self {
            ringing,
            ask,
            on: false,
        }
    }

    pub fn listen(&mut self, on: bool) {
        if on != self.on {
            self.on = on;
            let _ = self.ask.send(Ask::Listen(on));
        }
    }

    pub fn reply(&self, reply: Reply) {
        let _ = self.ask.send(Ask::Reply(reply));
    }

    pub fn ringing(&self) -> Option<Call> {
        self.ringing.lock().unwrap().clone()
    }
}

fn look(reply: Option<Reply>) -> Option<Call> {
    let mut last = None;
    loop {
        let class = w!("Windows.UI.Core.CoreWindow");
        let next = unsafe { FindWindowExW(None, last.unwrap_or_default(), class, None) };
        let window = next.ok().filter(|w| !w.is_invalid())?;
        last = Some(window);
        if shows_notifications(window) {
            if let Ok(Some(call)) = read(window, reply) {
                return Some(call);
            }
        }
    }
}

fn shows_notifications(window: HWND) -> bool {
    let mut cloaked = 0u32;
    unsafe {
        let size = std::mem::size_of::<u32>() as u32;
        let to = (&mut cloaked as *mut u32).cast();
        let _ = DwmGetWindowAttribute(window, DWMWA_CLOAKED, to, size);
        if cloaked != 0 || !IsWindowVisible(window).as_bool() {
            return false;
        }
    }
    let program = apps::program(window).unwrap_or_default();
    program
        .to_lowercase()
        .ends_with("\\shellexperiencehost.exe")
}

fn read(window: HWND, reply: Option<Reply>) -> Result<Option<Call>> {
    unsafe {
        let automation: IUIAutomation =
            CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
        let root = automation.ElementFromHandle(window)?;
        let texts = parts(&automation, &root, UIA_TextControlTypeId)?;
        let buttons = parts(&automation, &root, UIA_ButtonControlTypeId)?;
        let words = |all: &[(String, IUIAutomationElement)]| {
            all.iter().map(|(name, _)| name.clone()).collect::<Vec<_>>()
        };
        let texts = words(&texts);
        let Some((answer, decline)) = replies(&texts, &words(&buttons)) else {
            return Ok(None);
        };
        if let Some(reply) = reply {
            let button = match reply {
                Reply::Answer => &buttons[answer].1,
                Reply::Decline => &buttons[decline].1,
            };
            let press: IUIAutomationInvokePattern =
                button.GetCurrentPatternAs(UIA_InvokePatternId)?;
            press.Invoke()?;
            return Ok(None);
        }
        let mut texts = texts.into_iter().filter(|text| !text.trim().is_empty());
        Ok(Some(Call {
            who: texts.next().unwrap_or_default(),
            about: texts.next().unwrap_or_default(),
        }))
    }
}

unsafe fn parts(
    automation: &IUIAutomation,
    root: &IUIAutomationElement,
    kind: UIA_CONTROLTYPE_ID,
) -> Result<Vec<(String, IUIAutomationElement)>> {
    let kind = VARIANT::from(kind.0);
    let condition = automation.CreatePropertyCondition(UIA_ControlTypePropertyId, &kind)?;
    let found = root.FindAll(TreeScope_Descendants, &condition)?;
    (0..found.Length()?)
        .map(|i| {
            let element = found.GetElement(i)?;
            Ok((element.CurrentName()?.to_string(), element))
        })
        .collect()
}

// which buttons answer and decline, if this is a call at all
fn replies(texts: &[String], buttons: &[String]) -> Option<(usize, usize)> {
    let find = |words: &[&str]| {
        buttons.iter().position(|name| {
            let name = name.trim().to_lowercase();
            words.iter().any(|word| name.starts_with(word))
        })
    };
    let about_a_call = texts.iter().any(|text| {
        let text = text.to_lowercase();
        CALL.iter().any(|word| text.contains(word))
    });
    let answer = find(&ANSWER).or_else(|| find(&ACCEPT).filter(|_| about_a_call))?;
    Some((answer, find(&DECLINE)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(texts: &[&str], buttons: &[&str]) -> Option<(usize, usize)> {
        let owned = |all: &[&str]| all.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        replies(&owned(texts), &owned(buttons))
    }

    #[test]
    fn knows_the_buttons_of_a_call() {
        let plain = check(
            &["Sam", "Incoming call"],
            &["Settings", "Answer", "Decline"],
        );
        assert_eq!(plain, Some((1, 2)));
        let video = check(&["Sam", "Incoming video call"], &["Decline", "Accept"]);
        assert_eq!(video, Some((1, 0)));
        assert_eq!(check(&["Sam"], &["Annehmen", "Ablehnen"]), Some((0, 1)));
    }

    #[test]
    fn leaves_everything_else_alone() {
        let invitation = check(&["Lunch", "Tomorrow at 12"], &["Accept", "Decline"]);
        assert_eq!(invitation, None);
        assert_eq!(
            check(&["Sam", "Missed call"], &["Call back", "Dismiss"]),
            None
        );
        assert_eq!(check(&["Sam", "Incoming call"], &["Dismiss"]), None);
    }

    #[test]
    fn looking_for_calls_works() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        look(None);
    }
}
