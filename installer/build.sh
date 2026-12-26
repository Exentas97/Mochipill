#!/bin/sh
# builds the linux program and its .deb into dist
set -eu
cd "$(dirname "$0")/.."

# one file that needs no libraries, so it runs on every distribution
target=x86_64-unknown-linux-musl
cargo build --release --locked --target "$target"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
program=${CARGO_TARGET_DIR:-target}/$target/release/mochipill

root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
chmod 755 "$root"
install -Dm755 "$program" "$root/usr/bin/mochipill"
install -Dm644 installer/mochipill.png "$root/usr/share/icons/hicolor/256x256/apps/mochipill.png"
install -Dm644 installer/mochipill.desktop "$root/usr/share/applications/mochipill.desktop"
install -Dm644 installer/mochipill.desktop "$root/etc/xdg/autostart/mochipill.desktop"
install -Dm644 LICENSE "$root/usr/share/doc/mochipill/copyright"
install -Dm644 src/linux/icons-LICENSE.txt "$root/usr/share/doc/mochipill/icons-LICENSE.txt"
install -Dm644 src/fonts/OFL.txt "$root/usr/share/doc/mochipill/font-LICENSE.txt"

mkdir "$root/DEBIAN"
echo /etc/xdg/autostart/mochipill.desktop > "$root/DEBIAN/conffiles"
cat > "$root/DEBIAN/control" <<CONTROL
Package: mochipill
Version: $version
Architecture: amd64
Maintainer: Redwan Rahat (Exentas) <140072220+Exentas97@users.noreply.github.com>
Installed-Size: $(du -sk "$root" | cut -f1)
Recommends: pulseaudio-utils, zenity, wget | curl, libgtk-3-bin
Section: utils
Priority: optional
Homepage: https://github.com/Exentas97/Mochipill
Description: A soft, bouncy island for your desktop
 Shows the time, music, notifications, weather and more in a small pill at the
 top of the screen.
CONTROL

mkdir -p dist
install -m755 "$program" dist/mochipill-linux-x86_64
dpkg-deb --build --root-owner-group "$root" dist/mochipill-linux-amd64.deb
ls -l dist
