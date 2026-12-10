#!/bin/bash
# Localsmith Stage 0, 3.4: what breaks when a command is undone from a clone.
# Works only in its own temporary folder and one small ExFAT disk image. About 30 seconds.
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
OUT="$HERE/../results/cmdundo1"; mkdir -p "$OUT"
ROOT="$(mktemp -d /private/tmp/localsmith-ce.XXXXXX)" || exit 1
case "$ROOT" in /private/tmp/localsmith-ce.??????) ;; *) exit 1 ;; esac
cleanup() { for v in /Volumes/LS?$$; do [ -d "$v" ] && hdiutil detach -quiet -force "$v"; done; rm -rf "$ROOT"; }
trap cleanup EXIT
U="$ROOT/undo"; clang -O2 -o "$U" "$HERE/undo.c" || exit 1
PY="python3 -I"; PASS=0; FAIL=0; NOTE=0
ok() { if eval "$2"; then PASS=$((PASS+1)); echo "ok    $1"; else FAIL=$((FAIL+1)); echo "FAIL  $1"; fi; }
note() { NOTE=$((NOTE+1)); echo "note  $*"; }

# A small project, cloned, then the "command" (a function) runs, then undo.
fresh() {
  B="$ROOT/$1"; P="$B/P"; mkdir -p "$P/src" "$B/U"
  printf 'one\n' > "$P/src/a.js"; printf 'two\n' > "$P/src/b.js"; printf 'API_KEY=fake-0000\n' > "$P/.env"
  chmod 644 "$P/src/a.js"; xattr -w com.example.tag first "$P/src/a.js"
}
snap() { "$U" whole "$P" "$B/C" && "$U" scan "$P" > "$B/before.stat" && "$U" scan "$B/C" 1 > "$B/clone.hash"; }
undo_it() {
  "$U" scan "$P" > "$B/after.stat"
  $PY "$HERE/plan.py" stat "$B/before.stat" "$B/after.stat" "$B/plan" > "$B/found.txt"
  "$U" restore "$P" "$B/C" "$B/U" "$B/plan" 2> "$B/restore.txt"; RC=$?
  "$U" scan "$P" 1 > "$B/back.hash"
  $PY "$HERE/plan.py" hash "$B/clone.hash" "$B/back.hash" "$B/plan.check" > "$B/left.txt"
}
same() { grep -q 'changed 0 gone 0 new 0' "$B/left.txt"; }

echo "== Secrets"
fresh secret; snap
ok "a whole-folder clone holds .env (guardrail 8 says undo never does)" '[ -f "$B/C/.env" ]'
"$U" each "$P" "$B/C2" 2>/dev/null
ok "file-by-file clone holds it too unless the walk skips it" '[ -f "$B/C2/.env" ]'

echo "== Permissions and tags"
fresh meta; snap
chmod 755 "$P/src/a.js"; xattr -w com.example.tag second "$P/src/a.js"; xattr -w com.example.new x "$P/src/b.js"
undo_it
ok "stat compare finds the chmod and both tag changes" 'grep -q "changed 2" "$B/found.txt"'
ok "mode back to 644" '[ "$(stat -f %Lp "$P/src/a.js")" = 644 ]'
ok "tag value back to first" '[ "$(xattr -p com.example.tag "$P/src/a.js")" = first ]'
ok "added tag gone" '! xattr -p com.example.new "$P/src/b.js" >/dev/null 2>&1'
"$U" scan "$P" 1 > "$B/h1"; xattr -w com.example.tag third "$P/src/a.js"; "$U" scan "$P" 1 > "$B/h2"
$PY "$HERE/plan.py" hash "$B/h1" "$B/h2" "$B/p2" > "$B/f2"
ok "known gap: a hash compare misses a tag value change (it counts tags only)" 'grep -q "changed 0" "$B/f2"'

echo "== Dates"
fresh dates; snap; sleep 1.1; printf 'new\n' >> "$P/src/a.js"; M0=$(stat -f %m "$B/C/src/a.js"); undo_it
ok "a restored file gets its old date back (clones keep it)" '[ "$(stat -f %m "$P/src/a.js")" = "$M0" ]'
note "so make-style tools may see build outputs newer than restored sources; restoring outputs too avoids it"

echo "== Hard links"
fresh hard; ln "$P/src/a.js" "$P/src/a-again.js"; snap
ok "a clone of the folder splits a hard-linked pair into two files" '[ "$(stat -f %l "$B/C/src/a.js")" = 1 ]'
printf 'changed\n' >> "$P/src/a.js"; undo_it
ok "restore refuses a file with a second name, as files.rs does" '[ $RC -eq 3 ] && grep -q "hard link" "$B/restore.txt"'
fresh hard2; snap; ln "$P/src/b.js" "$P/src/made-link.js"; undo_it
ok "a hard link the command made is refused too (both names stay)" '[ -f "$P/src/made-link.js" ]'
note "a command that hard-links a file leaves both files un-undoable"

echo "== Symbolic links"
fresh links; ln -s a.js "$P/src/l.js"; snap
rm "$P/src/l.js"; ln -s /etc/hosts "$P/src/l.js"; rm "$P/src/b.js"; ln -s /etc/hosts "$P/src/b.js"
H0=$(shasum /etc/hosts); undo_it
ok "a link target change is found and put back" '[ "$(readlink "$P/src/l.js")" = a.js ]'
ok "a file the command swapped for a link is a file again" '[ -f "$P/src/b.js" ] && [ ! -L "$P/src/b.js" ]'
ok "the link's outside target was never written" '[ "$(shasum /etc/hosts)" = "$H0" ]'
ok "project matches the clone" 'same'

echo "== A file open in an editor"
fresh editor; snap; printf 'by command\n' > "$P/src/a.js"
$PY - "$P/src/a.js" "$B/go" <<'EOF' &
import os, sys, time
f = open(sys.argv[1], "r+")
while not os.path.exists(sys.argv[2]): time.sleep(0.01)
f.seek(0); f.write("editor saved\n"); f.flush(); f.close()
EOF
E=$!; sleep 0.3; undo_it; touch "$B/go"; wait $E
ok "the editor's later write lands in the kept copy, not the project" '[ "$(cat "$P/src/a.js")" = one ] && grep -rq "editor saved" "$B/U"'
note "the same late-save case as edits: it needs the 0.1 s re-check files.rs does, or it is lost after 24 hours"
fresh editor2; snap; printf 'by command\n' > "$P/src/a.js"; undo_it
printf 'editor replaced\n' > "$P/src/a.js.tmp"; mv "$P/src/a.js.tmp" "$P/src/a.js"
ok "an editor saving by replace after the undo just wins (nothing to detect)" '[ "$(cat "$P/src/a.js")" = "editor replaced" ]'

# Another disk: no clone, so a full copy; then the same swap. 2-FILES.md opens ExFAT projects
# read-only because the swap isn't supported there.
other() {  # other FS NAME SWAP_EXPECTED
  local fs=$1 v="LS$2$$"; hdiutil create -quiet -size 64m -fs "$fs" -volname "$v" "$ROOT/$2" && hdiutil attach -quiet -nobrowse "$ROOT/$2.dmg"
  local X="/Volumes/$v"; [ -d "$X" ] || { note "$fs image not attached: VOID"; return; }
  B="$X/b"; P="$B/P"; mkdir -p "$P/src" "$B/U"; printf 'one\n' > "$P/src/a.js"; printf 'two\n' > "$P/src/b.js"
  ok "$fs: clonefile fails" '! "$U" whole "$P" "$B/C" 2>/dev/null'
  ok "$fs: clone into this Mac's disk fails (other volume)" '! "$U" whole "$P" "$ROOT/cross$2" 2>/dev/null'
  "$U" copy "$P" "$B/C" 2>/dev/null; "$U" scan "$P" > "$B/before.stat"; "$U" scan "$B/C" 1 > "$B/clone.hash"
  printf 'changed\n' >> "$P/src/a.js"; undo_it; sed 's/^/      /' "$B/restore.txt"
  if [ "$3" = yes ]; then ok "$fs: restore from a full copy with the swap" 'same'
  else ok "$fs: swap refused, file left as the command made it (as for edits)" '[ $RC -eq 1 ] && grep -q changed "$P/src/a.js"'; fi
  hdiutil detach -quiet -force "$X"
}
echo "== Other disks"
other ExFAT X no
other HFS+ H no  # expected yes when written; macOS 27 refused it (10 Dec run)

echo "== $PASS passed, $FAIL failed, $NOTE notes"
