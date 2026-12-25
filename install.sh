#!/bin/bash
# Turns a fresh Xubuntu 24.04 into Anadome.  Usage: sudo bash install.sh
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
source "$here/anadome.conf"

[[ $EUID -eq 0 ]] || { echo "Run with: sudo bash install.sh" >&2; exit 1; }
. /etc/os-release
[[ "$VERSION_ID" == "24.04" ]] || { echo "This version needs Xubuntu 24.04 (found $VERSION_ID)." >&2; exit 1; }
command -v xfce4-session >/dev/null || { echo "Xfce not found. Install on Xubuntu." >&2; exit 1; }

echo "Installing packages..."
apt-get update
apt-get install -y arc-theme papirus-icon-theme fonts-inter plank \
  xfce4-whiskermenu-plugin xfce4-appfinder x11-xserver-utils librsvg2-common

echo "Adding artwork..."
install -Dm644 "$here/assets/wallpaper.svg" /usr/share/backgrounds/anadome/wallpaper.svg
install -Dm644 "$here/assets/logo.svg" /usr/share/icons/hicolor/scalable/apps/anadome.svg
gtk-update-icon-cache -f /usr/share/icons/hicolor >/dev/null 2>&1 || true

echo "Adding first-login setup..."
install -Dm755 "$here/desktop/first-login.sh" /usr/local/bin/anadome-first-login
cat > /etc/xdg/autostart/anadome-first-login.desktop <<EOF
[Desktop Entry]
Type=Application
Name=$OS_NAME setup
Exec=/usr/local/bin/anadome-first-login
OnlyShowIn=XFCE;
NoDisplay=true
EOF

echo "Styling the login screen..."
mkdir -p /etc/lightdm/lightdm-gtk-greeter.conf.d
cat > /etc/lightdm/lightdm-gtk-greeter.conf.d/90-anadome.conf <<EOF
[greeter]
background=/usr/share/backgrounds/anadome/wallpaper.svg
theme-name=Arc
icon-theme-name=Papirus
font-name=Inter 11
EOF

echo "Setting the system name..."
# ID stays "ubuntu" so that Ubuntu software sources keep working.
[[ -e /etc/os-release.ubuntu ]] || cp -L /etc/os-release /etc/os-release.ubuntu
sed -e "s/^NAME=.*/NAME=\"$OS_NAME\"/" \
    -e "s/^PRETTY_NAME=.*/PRETTY_NAME=\"$OS_NAME $OS_VERSION (based on Ubuntu 24.04)\"/" \
    /etc/os-release.ubuntu > /etc/os-release.new
mv /etc/os-release.new /etc/os-release

echo
echo "$OS_NAME $OS_VERSION is installed. Restart the computer to see it."
