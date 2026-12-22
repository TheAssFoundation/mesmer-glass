#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# Slider drag test in a private, invisible nested stack (same layout as the owner's
# cosmic-hdr packaging/arch-mesmerize/nested-cursor-test.sh): kwin_wayland --virtual, Xwayland, a cosmic-comp
# under test, a client (the iced tester), and a drag injected by eidrag over libei on the private bus.
# The live session, its displays and its mouse are not touched.
#   drag-test.sh COSMIC_COMP CLIENT_CMD OUTDIR X1 Y1 X2 Y2 [STEPS]
# Writes OUTDIR/before.ppm and OUTDIR/after.ppm (whole nested output, via tools/shot) and OUTDIR/run.txt.
# The output is private: crop it and delete the full captures (they can show other windows).
set -euo pipefail
COMP=$(readlink -f "$1"); CLIENT=$2; OUT=$3; X1=$4; Y1=$5; X2=$6; Y2=$7; STEPS=${8:-40}
HERE=$(cd "$(dirname "$0")" && pwd)
SHOT=${SHOT:-$HOME/Documents/Mesmerize/upstream/cosmic-hdr/cosmic-settings/dist-local/toolkit-three/bin/shot}
XN=${XDISPLAY_NUM:-88}
[ ! -e "$OUT" ] || { echo "refusing: $OUT exists" >&2; exit 1; }
[ ! -e "/tmp/.X11-unix/X$XN" ] || { echo "refusing: X display :$XN in use" >&2; exit 1; }
mkdir -p "$OUT"
S=$(mktemp -d /dev/shm/mz-drag.XXXXXX)
trap 'rm -rf -- "$S"' EXIT
mkdir -m700 "$S/run"; mkdir -p "$S/bin" "$S/config" "$S/state" "$S/cache" "$S/home"
printf '#!/bin/sh\nexit 0\n' > "$S/bin/systemctl"; chmod +x "$S/bin/systemctl"
C=$S/config/cosmic
# optional: a copy of a panel config (PANEL_CONF=dir with com.system76.CosmicPanel.Panel/...) so cosmic-panel hosts the applet
[ -n "${PANEL_CONF:-}" ] && cp -r "$PANEL_CONF" "$C/"
for v in v1 v2; do
  mkdir -p "$C/com.system76.CosmicTheme.Mode/v1" "$C/com.system76.CosmicTheme.Dark/$v" "$C/com.system76.CosmicTheme.Light/$v"
  printf 'Some("Adwaita")' > "$C/com.system76.CosmicTheme.Dark/$v/cursor_theme"
done
echo true > "$C/com.system76.CosmicTheme.Mode/v1/is_dark"
{ echo "compositor: $COMP"; sha256sum "$COMP"; echo "client: $CLIENT"; echo "drag: $X1,$Y1 -> $X2,$Y2 steps $STEPS"; date -u +%FT%TZ; } > "$OUT/run.txt"
export S OUT COMP CLIENT SHOT XN X1 Y1 X2 Y2 STEPS HERE PRE_CLICK
env -u WAYLAND_DISPLAY -u DISPLAY XDG_RUNTIME_DIR="$S/run" timeout "${DRAG_TIMEOUT:-150}" \
  dbus-run-session -- bash -euo pipefail -c '
kwin_wayland --virtual --socket mzk --width 1920 --height 1080 > "$OUT/kwin.log" 2>&1 & k=$!
for i in $(seq 75); do [ -S "$XDG_RUNTIME_DIR/mzk" ] && break; sleep 0.2; done
WAYLAND_DISPLAY=mzk Xwayland ":$XN" -geometry 1920x1080 -noreset > "$OUT/xwayland.log" 2>&1 & x=$!
for i in $(seq 75); do [ -S "/tmp/.X11-unix/X$XN" ] && break; sleep 0.2; done
# compositor, client and pointer share a second private bus, as in the owner harness
dbus-run-session -- bash -euo pipefail -c '"'"'
env -u WAYLAND_DISPLAY -u XCURSOR_PATH -u XDG_DATA_HOME HOME="$S/home" DISPLAY=":$XN" PATH="$S/bin:$PATH" \
  XDG_CONFIG_HOME="$S/config" XDG_STATE_HOME="$S/state" XDG_CACHE_HOME="$S/cache" COSMIC_BACKEND=x11 \
  XCURSOR_THEME=Adwaita XCURSOR_SIZE=24 RUST_LOG="${RUST_LOG:-warn}" "$COMP" > "$OUT/comp.log" 2>&1 & c=$!
sock=""
for i in $(seq 100); do
  sock=$(ss -xlHp 2>/dev/null | grep "pid=$c," | grep -o "wayland-[0-9]*" | head -1 || true)
  [ -n "$sock" ] && break; sleep 0.2
done
[ -n "$sock" ] || { echo "NO SOCKET" >> "$OUT/run.txt"; kill $c; exit 1; }
echo "compositor pid $c socket $sock" >> "$OUT/run.txt"
sleep 4
env WAYLAND_DISPLAY="$sock" bash -c "$CLIENT" > "$OUT/client.log" 2>&1 & cl=$!
sleep 6
if [ -n "${PRE_CLICK:-}" ]; then
  # open the applet popup first: one click at PRE_CLICK (x,y), then wait for the popup to map
  MZ_PRIVATE_BUS=1 "$HERE/eidrag" "${PRE_CLICK%,*}" "${PRE_CLICK#*,}" "${PRE_CLICK%,*}" "${PRE_CLICK#*,}" 1 1 >> "$OUT/run.txt" 2>&1 || true
  sleep 3
fi
env WAYLAND_DISPLAY="$sock" timeout 10 "$SHOT" "$OUT/before.ppm" >> "$OUT/run.txt" 2>&1 || true
MZ_PRIVATE_BUS=1 "$HERE/eidrag" "$X1" "$Y1" "$X2" "$Y2" "$STEPS" 3 >> "$OUT/run.txt" 2>&1 & e=$!
sleep 9
env WAYLAND_DISPLAY="$sock" timeout 10 "$SHOT" "$OUT/after.ppm" >> "$OUT/run.txt" 2>&1 || true
echo "client alive at end: $(kill -0 $cl 2>/dev/null && echo yes || echo no)" >> "$OUT/run.txt"
kill -TERM $e $cl $c 2>/dev/null || true; wait 2>/dev/null || true
'"'"' || echo "inner exit $?" >> "$OUT/run.txt"
kill -TERM $x $k 2>/dev/null || true; wait 2>/dev/null || true
' > "$OUT/host.log" 2>&1 || echo "stack exit $?" >> "$OUT/run.txt"
echo "compositor panics: $(grep -a -c panicked "$OUT/comp.log" 2>/dev/null || true)" >> "$OUT/run.txt"
cat "$OUT/run.txt"
