// the parts of x11 that both the island and the search for open apps need
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ClientMessageEvent, ConnectionExt, EventMask, GetPropertyReply, Window,
};
use x11rb::rust_connection::RustConnection;

use crate::platform::draw::Result;

x11rb::atom_manager! {
    pub Atoms: AtomsCookie {
        CLIPBOARD,
        INCR,
        STRING,
        TARGETS,
        UTF8_STRING,
        WM_CLASS,
        WM_NAME,
        MOCHIPILL_CLIP,
        _NET_ACTIVE_WINDOW,
        _NET_CLIENT_LIST,
        _NET_CLIENT_LIST_STACKING,
        _NET_WM_NAME,
        _NET_WM_STATE,
        _NET_WM_STATE_FULLSCREEN,
        _NET_WM_WINDOW_TYPE,
        _NET_WM_WINDOW_TYPE_NOTIFICATION,
        _NET_WORKAREA,
        PASSWORD: b"x-kde-passwordManagerHint",
        PLAIN: b"text/plain;charset=utf-8",
    }
}

pub struct X {
    pub conn: RustConnection,
    pub screen: usize,
    pub root: Window,
    pub atoms: Atoms,
}

pub struct Seen {
    pub window: Window,
    pub title: String,
    // two names, like "google-chrome" and "Google-chrome"
    pub class: String,
}

impl X {
    pub fn connect() -> Result<Self> {
        let (conn, screen) = x11rb::connect(None)?;
        let atoms = Atoms::new(&conn)?.reply()?;
        let root = conn.setup().roots[screen].root;
        Ok(Self {
            conn,
            screen,
            root,
            atoms,
        })
    }

    pub fn property(&self, window: Window, name: Atom) -> Result<GetPropertyReply> {
        let any = AtomEnum::ANY;
        let asked = self
            .conn
            .get_property(false, window, name, any, 0, 1 << 16)?;
        Ok(asked.reply()?)
    }

    pub fn numbers(&self, window: Window, name: Atom) -> Vec<u32> {
        let found = self.property(window, name);
        let found = found.ok().and_then(|p| Some(p.value32()?.collect()));
        found.unwrap_or_default()
    }

    // the lowest one first
    pub fn windows(&self) -> Result<Vec<Seen>> {
        let atoms = &self.atoms;
        let mut all = self.numbers(self.root, atoms._NET_CLIENT_LIST_STACKING);
        if all.is_empty() {
            all = self.numbers(self.root, atoms._NET_CLIENT_LIST);
        }
        // ask everything first, so it takes one trip and not hundreds
        let ask = |window, name| {
            let any = AtomEnum::ANY;
            self.conn.get_property(false, window, name, any, 0, 256)
        };
        let mut asked = Vec::with_capacity(all.len());
        for window in all {
            let title = ask(window, atoms._NET_WM_NAME)?;
            let old = ask(window, atoms.WM_NAME)?;
            asked.push((window, title, old, ask(window, atoms.WM_CLASS)?));
        }
        let text = |reply: GetPropertyReply| String::from_utf8_lossy(&reply.value).into_owned();
        let mut seen = Vec::with_capacity(asked.len());
        for (window, title, old, class) in asked {
            // it can be closed in the meantime
            let replies = (title.reply(), old.reply(), class.reply());
            let (Ok(title), Ok(old), Ok(class)) = replies else {
                continue;
            };
            let title = Some(text(title)).filter(|t| !t.is_empty());
            seen.push(Seen {
                window,
                title: title.unwrap_or_else(|| text(old)),
                class: text(class),
            });
        }
        Ok(seen)
    }

    pub fn active(&self) -> Option<Window> {
        let found = self.numbers(self.root, self.atoms._NET_ACTIVE_WINDOW);
        found.first().copied().filter(|window| *window != 0)
    }

    pub fn is_full_screen(&self, window: Window) -> bool {
        let states = self.numbers(window, self.atoms._NET_WM_STATE);
        states.contains(&self.atoms._NET_WM_STATE_FULLSCREEN)
    }

    pub fn bring_forward(&self, window: Window) -> Result<()> {
        // 2 means a person asked for it
        let data = [2, x11rb::CURRENT_TIME, 0, 0, 0];
        let message = ClientMessageEvent::new(32, window, self.atoms._NET_ACTIVE_WINDOW, data);
        let to = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
        self.conn.send_event(false, self.root, to, message)?;
        self.conn.flush()?;
        Ok(())
    }
}
