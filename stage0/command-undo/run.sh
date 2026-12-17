#!/bin/bash
# Localsmith Stage 0, 3.4: time and space of copying a project before a command.
# Works only in its own temporary folder and one disk image. Raw output: stage0/results/cmdundo1/.
# Usage: run.sh [SIZES]   e.g. run.sh "100 10000 100000" (the default)
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
OUT="$HERE/../results/cmdundo1"; mkdir -p "$OUT"
SIZES="${1:-100 10000 100000}"
ROOT="$(mktemp -d /private/tmp/localsmith-cu.XXXXXX)" || exit 1
case "$ROOT" in /private/tmp/localsmith-cu.??????) ;; *) exit 1 ;; esac
VOL="localsmith-cu$$"; IMG="$ROOT/space.sparseimage"
cleanup() { [ -d "/Volumes/$VOL" ] && hdiutil detach -quiet -force "/Volumes/$VOL"; rm -rf "$ROOT"; }
trap cleanup EXIT
U="$ROOT/undo"; clang -O2 -o "$U" "$HERE/undo.c" || exit 1
PY="python3 -I"

# Median seconds of RUNS runs: t RUNS FRESH OUT -- CMD... (FRESH removed before each run).
t() { $PY "$HERE/tm.py" "$1" "$2" "$3" "$ROOT/err.txt" "${@:4}"; }
# Free space in KB on a volume, after the disk settles.
free_kb() { sync; sleep 2; df -k "$1" | awk 'NR==2{print $4}'; }
log() { echo "$*" | tee -a "$OUT/run.txt"; }

log "== $(date '+%Y-%m-%d %H:%M') $(sysctl -n machdep.cpu.brand_string), macOS $(sw_vers -productVersion)"
hdiutil create -quiet -size 60g -type SPARSE -fs APFS -volname "$VOL" "$ROOT/space" || exit 1
hdiutil attach -quiet -nobrowse "$IMG" || exit 1
V="/Volumes/$VOL"

for N in $SIZES; do
  # Time: on this Mac's own disk. Warm cache: the project was just made, as after a build.
  W="$ROOT/t$N"; mkdir -p "$W"; P="$W/P"
  $PY "$HERE/gen.py" "$P" "$N"
  log "== $N files: $(find "$P" -type f | wc -l | tr -d ' ') files, $(du -sk "$P" | cut -f1) KB ($(du -sk "$P/node_modules" | cut -f1) KB in node_modules)"
  log "time whole clonefile:              $(t 3 "$W/C" - -- "$U" whole "$P" "$W/C") s"
  log "time each fclonefileat, all:       $(t 3 "$W/C" - -- "$U" each "$P" "$W/C") s"
  log "time each, ignored + .git skipped: $(t 3 "$W/C" - -- "$U" each "$P" "$W/C" node_modules,.git) s"
  log "time plain copy, all (no clone):   $(t 3 "$W/C" - -- "$U" copy "$P" "$W/C") s"
  rm -rf "$W/C"; "$U" whole "$P" "$W/C"
  log "time scan, stat only:              $(t 3 - "$W/x" -- "$U" scan "$P") s"
  log "time scan, contents hashed:        $(t 3 - "$W/x" -- "$U" scan "$P" 1) s"
  "$U" scan "$P" > "$W/before.stat"; "$U" scan "$W/C" 1 > "$W/clone.hash"
  log "command: $($PY "$HERE/sim.py" "$P" install)"
  log "time scan after + stat compare:    $(t 1 - - -- sh -c "'$U' scan '$P' > '$W/after.stat' && $PY '$HERE/plan.py' stat '$W/before.stat' '$W/after.stat' '$W/plan.stat'") s"
  log "  found by stat: $($PY "$HERE/plan.py" stat "$W/before.stat" "$W/after.stat" "$W/plan.stat")"
  log "time hash after + compare to clone: $(t 1 - - -- sh -c "'$U' scan '$P' 1 > '$W/after.hash' && $PY '$HERE/plan.py' hash '$W/clone.hash' '$W/after.hash' '$W/plan.hash'") s"
  log "  found by hash: $($PY "$HERE/plan.py" hash "$W/clone.hash" "$W/after.hash" "$W/plan.hash")"
  mkdir -p "$W/U"
  log "time restore (stat plan):          $(t 1 - - -- "$U" restore "$P" "$W/C" "$W/U" "$W/plan.stat") s"
  "$U" scan "$P" 1 > "$W/back.hash"
  log "  after restore vs clone: $($PY "$HERE/plan.py" hash "$W/clone.hash" "$W/back.hash" "$W/plan.check")"
  log "command: $($PY "$HERE/sim.py" "$P" wipe)"
  # Restored files have new inodes, so before.stat no longer fits: compare contents.
  "$U" scan "$P" 1 > "$W/wiped.hash"; $PY "$HERE/plan.py" hash "$W/clone.hash" "$W/wiped.hash" "$W/plan.wipe" >/dev/null
  rm -rf "$W/U"; mkdir -p "$W/U"
  log "time restore after rm -rf node_modules: $(t 1 - - -- "$U" restore "$P" "$W/C" "$W/U" "$W/plan.wipe") s ($(wc -l < "$W/plan.wipe" | tr -d ' ') steps)"
  "$U" scan "$P" 1 > "$W/back2.hash"
  log "  after restore vs clone: $($PY "$HERE/plan.py" hash "$W/clone.hash" "$W/back2.hash" "$W/plan.check")"
  rm -rf "$W"

  # Space: on its own APFS disk image, so nothing else moves the free-space number.
  S="$V/s$N"; mkdir -p "$S"; P="$S/P"; $PY "$HERE/gen.py" "$P" "$N"
  f0=$(free_kb "$V"); "$U" whole "$P" "$S/C1"; f1=$(free_kb "$V")
  "$U" each "$P" "$S/C2" 2>/dev/null; f2=$(free_kb "$V")
  "$U" each "$P" "$S/C3" node_modules,.git 2>/dev/null; f3=$(free_kb "$V")
  log "space whole clone: $((f0-f1)) KB; each, all: $((f1-f2)) KB; each, skipped: $((f2-f3)) KB"
  rm -rf "$S/C2" "$S/C3"; f3=$(free_kb "$V")
  $PY "$HERE/sim.py" "$P" install >/dev/null; f4=$(free_kb "$V")
  log "space used by the install command itself, clone kept: $((f3-f4)) KB"
  rm -rf "$P/node_modules"; f5=$(free_kb "$V")
  log "space freed by rm -rf node_modules with the clone kept: $((f5-f4)) KB (the clone now owns it all)"
  rm -rf "$S/C1"; f6=$(free_kb "$V")
  log "space freed by deleting the clone after that: $((f6-f5)) KB"
  rm -rf "$S"
done
log "== problems logged: $(grep -cvE ' 0 problems$| 0 refused, 0 failed' "$ROOT/err.txt")"; cp "$ROOT/err.txt" "$OUT/err.txt"
