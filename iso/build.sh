#!/bin/bash
# Builds anadome.iso. Run as root on Debian 13 (the GitHub workflow does this).
set -euo pipefail
src="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

# Our desktop, compiled on the same Debian release the ISO uses
cargo build --release --manifest-path "$src/shell/Cargo.toml"

work="$src/work"
rm -rf "$work" && mkdir -p "$work" && cd "$work"

lb config \
  --distribution trixie \
  --archive-areas "main contrib non-free-firmware" \
  --binary-images iso-hybrid \
  --iso-volume Anadome \
  --bootappend-live "boot=live components quiet splash username=anadome hostname=anadome"

cat > config/package-lists/anadome.list.chroot <<'EOF'
live-boot live-config live-config-systemd
plymouth xorg xfwm4 xfconf xfce4-settings picom feh lightdm lightdm-gtk-greeter
libgtk-3-0t64 libwebkit2gtk-4.1-0 bubblewrap xdg-dbus-proxy librsvg2-common dbus-x11
pcmanfm lxterminal mousepad ristretto audacious firefox-esr
network-manager network-manager-gnome sudo fonts-inter
firmware-iwlwifi firmware-realtek firmware-atheros firmware-misc-nonfree
EOF

inc=config/includes.chroot
theme="$inc/usr/share/plymouth/themes/anadome"
mkdir -p "$theme" "$inc/usr/share/backgrounds" "$inc/usr/share/anadome/icons" \
  "$inc/usr/share/xsessions" "$inc/usr/local/bin" "$inc/etc/anadome" \
  "$inc/etc/lightdm/lightdm.conf.d" "$inc/etc/xdg/xfce4/xfconf/xfce-perchannel-xml" \
  config/hooks/normal

cp "$src"/plymouth/anadome.{plymouth,script} "$theme/"
for name in logo bar track; do
  rsvg-convert "$src/art/$name.svg" -o "$theme/$name.png"
done
rsvg-convert -w 1920 -h 1200 "$src/art/wallpaper.svg" -o "$theme/wallpaper.png"
cp "$theme/wallpaper.png" "$inc/usr/share/backgrounds/anadome.png"

cp "$src"/icons/*.svg "$inc/usr/share/anadome/icons/"
install -m755 "$src/shell/target/release/anadome-shell" "$src/shell/target/release/anadome-files" "$src/shell/target/release/anadome-web" "$inc/usr/local/bin/"
mkdir -p "$inc/usr/share/applications" "$inc/etc/xdg"
cp "$src/files/anadome-files.desktop" "$src/files/anadome-web.desktop" "$inc/usr/share/applications/"
cp "$src/files/mimeapps.list" "$inc/etc/xdg/"
install -m755 "$src/files/anadome-session" "$inc/usr/local/bin/"
cp "$src/files/anadome.desktop" "$inc/usr/share/xsessions/"
cp "$src/files/picom.conf" "$inc/etc/anadome/"
cp "$src/files/xfwm4.xml" "$inc/etc/xdg/xfce4/xfconf/xfce-perchannel-xml/"
bash "$src/files/make-theme.sh" "$inc/usr/share/themes/Anadome/xfwm4"
printf '[Seat:*]\nuser-session=anadome\nautologin-session=anadome\n' > "$inc/etc/lightdm/lightdm.conf.d/50-anadome.conf"

cat > config/hooks/normal/0100-anadome.hook.chroot <<'EOF'
#!/bin/sh
set -e
plymouth-set-default-theme anadome
update-initramfs -u
sed -i 's/^PRETTY_NAME=.*/PRETTY_NAME="Anadome 0.1 (based on Debian 13)"/' /usr/lib/os-release
EOF
chmod +x config/hooks/normal/0100-anadome.hook.chroot

lb build
mv ./*.hybrid.iso "$src/anadome.iso"