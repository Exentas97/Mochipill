# a music player that only pretends, for linux.sh
import dbus
import dbus.mainloop.glib
import dbus.service
from gi.repository import GLib

NAME = "org.mpris.MediaPlayer2"


class Player(dbus.service.Object):
    @dbus.service.method("org.freedesktop.DBus.Properties", "s", "a{sv}")
    def GetAll(self, _interface):
        song = {
            "mpris:trackid": dbus.ObjectPath("/track/1"),
            "mpris:length": dbus.Int64(214_000_000),
            "xesam:title": "Midnight Drive",
            "xesam:artist": dbus.Array(["The Example Band"], "s"),
        }
        return {
            "PlaybackStatus": "Playing",
            "Position": dbus.Int64(83_000_000),
            "CanSeek": True,
            "Metadata": dbus.Dictionary(song, "sv"),
        }


class Messages(dbus.service.Object):
    @dbus.service.method("org.freedesktop.Notifications", "susssasa{sv}i", "u")
    def Notify(self, _app, _old, _icon, _title, _text, _buttons, _facts, _time):
        return 1

    @dbus.service.method("org.freedesktop.Notifications", "", "as")
    def GetCapabilities(self):
        return ["body"]

    @dbus.service.method("org.freedesktop.Notifications", "", "ssss")
    def GetServerInformation(self):
        return "test", "test", "1", "1.2"


dbus.mainloop.glib.DBusGMainLoop(set_as_default=True)
bus = dbus.SessionBus()
names = [dbus.service.BusName(name, bus) for name in (NAME + ".example", "org.freedesktop.Notifications")]
player = Player(bus, "/org/mpris/MediaPlayer2")
messages = Messages(bus, "/org/freedesktop/Notifications")
GLib.MainLoop().run()
