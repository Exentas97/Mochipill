use std::io::{Error, Result};
use std::process::Command;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Power {
    Lock,
    Sleep,
    Restart,
}

pub fn run(power: Power) -> Result<()> {
    let (program, word) = match power {
        Power::Lock => ("loginctl", "lock-session"),
        Power::Sleep => ("systemctl", "suspend"),
        Power::Restart => ("systemctl", "reboot"),
    };
    let done = Command::new(program).arg(word).status()?;
    done.success()
        .then_some(())
        .ok_or_else(|| Error::other(format!("{program} said no")))
}

// gnome, and the name others use for the same thing
const SCREENS: [&str; 2] = ["org.gnome.ScreenSaver", "org.freedesktop.ScreenSaver"];

// calls it every time the screen gets locked
pub fn when_locked(run: impl Fn() + Send + 'static) {
    std::thread::spawn(move || loop {
        let _ = wait_for_locks(&run);
        std::thread::sleep(std::time::Duration::from_secs(10));
    });
}

fn wait_for_locks(run: &impl Fn()) -> crate::platform::draw::Result<()> {
    let bus = crate::platform::media::bus()?;
    let messages = zbus::blocking::MessageIterator::from(&bus);
    let dbus = Some("org.freedesktop.DBus");
    for screen in SCREENS {
        let rule = format!("type='signal',interface='{screen}',member='ActiveChanged'");
        bus.call_method(dbus, "/org/freedesktop/DBus", dbus, "AddMatch", &rule)?;
    }
    for message in messages {
        let message = message?;
        let member = message.header().member().map(|m| m.as_str().to_owned());
        let locked = member.as_deref() == Some("ActiveChanged");
        if locked && message.body().deserialize::<bool>().unwrap_or(false) {
            run();
        }
    }
    Ok(())
}
