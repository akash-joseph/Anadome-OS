#!/bin/bash
# Applies the Anadome desktop once for each user, at first login.
set -u

[[ "${XDG_CURRENT_DESKTOP:-}" == *XFCE* ]] || exit 0
marker="$HOME/.config/anadome/applied"
[[ -e "$marker" && "${1:-}" != "--force" ]] && exit 0
sleep 4   # let the panel and desktop finish starting

failed=0
put() {  # channel property type value
  xfconf-query -c "$1" -p "$2" -n -t "$3" -s "$4" || failed=1
}

# Look: theme, icons, type
put xsettings /Net/ThemeName string Arc
put xsettings /Net/IconThemeName string Papirus
put xsettings /Gtk/FontName string "Inter 10"
put xfwm4 /general/theme string Arc
put xfwm4 /general/title_font string "Inter Semi-Bold 10"
put xfwm4 /general/button_layout string "CHM|"   # close, minimise, maximise on the left
put xfwm4 /general/title_alignment string center

# A clear desktop: no icons
put xfce4-desktop /desktop-icons/style int 0

# Wallpaper on every connected screen
for monitor in $(xrandr --query | awk '/ connected/{print $1}'); do
  base="/backdrop/screen0/monitor${monitor}/workspace0"
  put xfce4-desktop "$base/last-image" string /usr/share/backgrounds/anadome/wallpaper.svg
  put xfce4-desktop "$base/image-style" int 5
done

# Top bar: slim, with the Anadome mark as the menu button
put xfce4-panel /panels/panel-1/size uint 30
for plugin in $(xfconf-query -c xfce4-panel -p /plugins -l -v | awk '$2=="whiskermenu"{print $1}'); do
  put xfce4-panel "$plugin/button-icon" string anadome
done

# Search apps with Super+Space
put xfce4-keyboard-shortcuts "/commands/custom/<Super>space" string "xfce4-appfinder --collapsed"

# Dock
launchers="$HOME/.config/plank/dock1/launchers"
mkdir -p "$launchers" "$HOME/.config/autostart" "$HOME/.config/anadome"
rm -f "$launchers"/*.dockitem
order=()
for app in thunar firefox_firefox firefox xfce4-terminal org.xfce.mousepad xfce-settings-manager; do
  for dir in /usr/share/applications /var/lib/snapd/desktop/applications; do
    [[ -f "$dir/$app.desktop" ]] || continue
    printf '[PlankDockItemPreferences]\nLauncher=file://%s/%s.desktop\n' "$dir" "$app" > "$launchers/$app.dockitem"
    order+=("'$app.dockitem'")
    break
  done
done
dock=net.launchpad.plank.dock.settings:/net/launchpad/plank/docks/dock1/
gsettings set "$dock" theme 'Transparent' || failed=1
gsettings set "$dock" icon-size 44 || failed=1
gsettings set "$dock" zoom-enabled false || failed=1
gsettings set "$dock" dock-items "[$(IFS=,; echo "${order[*]}")]" || failed=1
cp /usr/share/applications/plank.desktop "$HOME/.config/autostart/" || failed=1
pgrep -x plank >/dev/null || { setsid plank >/dev/null 2>&1 & }

xfce4-panel --restart >/dev/null 2>&1 &

# Only mark as done if everything worked, so a failure is retried next login
[[ $failed -eq 0 ]] && touch "$marker"
exit $failed
