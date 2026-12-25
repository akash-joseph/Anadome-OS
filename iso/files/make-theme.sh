#!/bin/bash
# Draws the xfwm4 window theme. Usage: make-theme.sh <output folder>
set -euo pipefail
out="$1"; mkdir -p "$out"

solid() {  # name width height colour
  local name=$1 w=$2 h=$3 c=$4 line y
  printf -v line '%*s' "$w" ''; line=${line// /.}
  { printf '/* XPM */\nstatic char *x[] = {\n"%s %s 1 1",\n". c %s",\n' "$w" "$h" "$c"
    for ((y = 0; y < h; y++)); do printf '"%s",\n' "$line"; done
    printf '};\n'; } > "$out/$name.xpm"
}

dot() {  # name colour
  local x y line
  { printf '/* XPM */\nstatic char *x[] = {\n"14 28 2 1",\n"  c None",\n". c %s",\n' "$2"
    for ((y = 0; y < 28; y++)); do
      line=''
      for ((x = 0; x < 14; x++)); do
        if (( (2*x-13)*(2*x-13) + (2*y-27)*(2*y-27) <= 170 )); then line+='.'; else line+=' '; fi
      done
      printf '"%s",\n' "$line"
    done
    printf '};\n'; } > "$out/$1.xpm"
}

for state in active inactive; do
  for i in 1 2 3 4 5; do solid "title-$i-$state" 8 28 '#F7F8FB'; done
  solid "top-left-$state" 8 28 '#F7F8FB'; solid "top-right-$state" 8 28 '#F7F8FB'
  solid "left-$state" 1 8 '#D5DCE8'; solid "right-$state" 1 8 '#D5DCE8'; solid "bottom-$state" 8 1 '#D5DCE8'
  solid "bottom-left-$state" 1 1 '#D5DCE8'; solid "bottom-right-$state" 1 1 '#D5DCE8'
done
for state in active prelight pressed; do
  dot "close-$state" '#FF5F57'; dot "hide-$state" '#FEBC2E'
  dot "maximize-$state" '#28C840'; dot "maximize-toggled-$state" '#28C840'
done
for name in close hide maximize maximize-toggled; do dot "$name-inactive" '#C3C9D4'; done

cat > "$out/themerc" <<'EOF'
active_text_color=#16232B
inactive_text_color=#8A93A0
button_offset=10
button_spacing=8
title_shadow_active=false
title_shadow_inactive=false
EOF