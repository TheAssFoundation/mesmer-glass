#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# Grab matrix: drags each slider row past the right (or left) edge, releases, moves back, and checks
# that the value stays at the clamped end reached during the drag. Uses tools/drag-test.sh (private nested
# stack, injected pointer, no real mouse). Pass/fail comes from the applet's slider trace, not from images.
#   grab-matrix.sh LABEL COMPOSITOR_BINARY OUTROOT
# Writes OUTROOT/LABEL/summary.tsv plus one run folder per case. Needs ~/.local/bin/mesmer-glass-applet.
set -uo pipefail
LABEL=$1; COMP=$(readlink -f "$2"); ROOT=$3
HERE=$(cd "$(dirname "$0")" && pwd)
TRACE="$HOME/.local/state/mesmer-glass/slider-trace.log"
DIR="$ROOT/$LABEL"
mkdir -p "$DIR"
[ -e "$DIR/summary.tsv" ] && { echo "refusing: $DIR/summary.tsv exists" >&2; exit 1; }
printf 'label\trow_y\tdir\tslider\tmax\tmin\tfinal\tresult\tpopup_closed\tdestroy_warn\n' > "$DIR/summary.tsv"
export DRAG_TIMEOUT=150 PRE_CLICK=640,120 XDISPLAY_NUM=91
for y in 369 407 445 483 521 559 597; do
  for d in right left; do
    [ $d = right ] && x2=1100 || x2=300
    run="$DIR/r$y-$d"
    : > "$TRACE" 2>/dev/null || true
    bash "$HERE/drag-test.sh" "$COMP" "$HOME/.local/bin/mesmer-glass-applet" "$run" 700 "$y" "$x2" "$y" 40 >/dev/null 2>&1
    # pass/fail from the applet trace of this run only
    read -r slider max min final closed < <(awk '
      NF==3 && $3 ~ /^-?[0-9.]+$/ { if (!n || $3+0>mx) mx=$3+0; if (!n || $3+0<mn) mn=$3+0; fin=$3+0; fs=$2; n++ }
      $2=="popup-closed" { c++ }
      END { printf "%s %.4f %.4f %.4f %d\n", (fs==""?"none":fs), mx, mn, fin, c+0 }' "$TRACE")
    # right drag: the value must end at the maximum reached; left drag: at the minimum reached
    if [ "$d" = right ]; then target=$max; else target=$min; fi
    res=$(awk -v f="$final" -v t="$target" 'BEGIN{ d=f-t; if (d<0) d=-d; print (d<0.0005)?"PASS":"FAIL" }')
    warn=$(sed 's/\x1b\[[0-9;]*m//g' "$run/client.log" 2>/dev/null | grep -c "Destroyed popup does not exist" || true)
    printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$LABEL" "$y" "$d" "$slider" "$max" "$min" "$final" "$res" "$closed" "$warn" >> "$DIR/summary.tsv"
    echo "$LABEL $y $d $slider max=$max min=$min final=$final $res popup_closed=$closed destroy_warn=$warn"
  done
done
echo DONE
