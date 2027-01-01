#!/bin/sh
# Draw a group of the component page off-screen, light above dark.
# Usage: shot.sh Swift|shadcn GROUP OUT.png [WIDTHxHEIGHT] [SCRIPT.json AT_SECONDS]
set -e
cd "$(dirname "$0")/rune"
part=$(mktemp -d)
for look in light dark; do
    FINDHOUND_DEMO=1 FINDHOUND_VIEW=kit FINDHOUND_KIT=$1 FINDHOUND_GALLERY=$2 FINDHOUND_LOOK=$look \
        target/debug/findhound-rune --snap "$part/$look.png" --scale 2 --size "${4:-900x800}" \
        ${5:+--script "$5" --at "$6"} 2>"$part/log" || { cat "$part/log"; exit 1; }
    grep -iE 'warn|duplicate|panick' "$part/log" || true
done
python3 - "$part" "$3" <<'P'
import sys
from PIL import Image
a = [Image.open(f"{sys.argv[1]}/{l}.png").convert("RGB") for l in ("light", "dark")]
both = Image.new("RGB", (a[0].width, a[0].height + a[1].height))
both.paste(a[0], (0, 0))
both.paste(a[1], (0, a[0].height))
both.save(sys.argv[2])
P
rm -r "$part"
