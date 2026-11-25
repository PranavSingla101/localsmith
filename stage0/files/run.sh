#!/bin/bash
# Localsmith Stage 0, test 2: saving files. Works only in its own temporary folder and two small disk images.
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(mktemp -d /private/tmp/localsmith-s0.XXXXXX)" || exit 1
case "$ROOT" in /private/tmp/localsmith-s0.??????) ;; *) exit 1 ;; esac
W="$ROOT/swap"; PASS=0; FAIL=0; V1="localsmith-s0-a$$"; V2="LSTEST0"
cleanup() { for v in "$V1" "$V2"; do [ -d "/Volumes/$v" ] && hdiutil detach -quiet -force "/Volumes/$v"; done; rm -rf "$ROOT"; }
[ -e "/Volumes/$V2" ] && { echo "a disk named $V2 is already attached; stopping"; rm -rf "$ROOT"; exit 1; }
trap cleanup EXIT
rustc -O -o "$W" "$HERE/swap.rs" || exit 1
ok() { if eval "$2"; then PASS=$((PASS+1)); echo "ok    $1"; else FAIL=$((FAIL+1)); echo "FAIL  $1"; fi; }
fresh() { D="$ROOT/$1"; mkdir -p "$D"; printf '%b' "$2" > "$D/before"; printf '%b' "$3" > "$D/after"; cp "$D/before" "$D/cart.py"; }

echo "== Another program saves while the agent edits (about 3 minutes)"
for how in replace inplace; do
  D="$ROOT/race-$how"; mkdir -p "$D"; printf 'save 0\nend\n' > "$D/cart.py"
  "$W" agent "$D" & A=$!
  "$W" saver "$D" "$how" 10000 > "$ROOT/saver.txt"; R=$?
  wait "$A"; tail -3 "$ROOT/saver.txt"
  ok "10,000 saves ($how): none lost"          "[ $R -eq 0 ]"
  ok "no spare files left beside it"           "[ -z \"\$(find $D -maxdepth 1 -name '.localsmith*')\" ]"
done

echo "== Stopped by force at each step"
for n in 1 2 3 4 5 6 7 8 9; do
  fresh "crash$n" 'old text\nsecond\n' 'new text\nsecond\n'
  CRASH_AT=$n "$W" once "$D" >/dev/null 2>&1
  OUT="$("$W" recover "$D")"; R=$?
  ok "step $n: $OUT"                           "[ $R -eq 0 ]"
done

echo "== Nothing else about the file changes"
fresh crlf 'a\r\nb\r\n' 'a\r\nc\r\n';            "$W" once "$D" >/dev/null; ok "Windows line endings"        'cmp -s "$D/cart.py" "$D/after"'
fresh nonl 'a\nb' 'a\nc';                        "$W" once "$D" >/dev/null; ok "no last line break"          'cmp -s "$D/cart.py" "$D/after"'
fresh bom '\xef\xbb\xbfa\n' '\xef\xbb\xbfb\n';   "$W" once "$D" >/dev/null; ok "UTF-8 marker"                'cmp -s "$D/cart.py" "$D/after"'
fresh meta 'a\n' 'b\n'; chmod 640 "$D/cart.py"; xattr -w com.example.tag hello "$D/cart.py"; chmod +a "everyone allow read" "$D/cart.py" 2>/dev/null
touch -t 202001010000 "$D/cart.py"; ACL1="$(ls -le "$D/cart.py" | sed -n 2p)"
"$W" once "$D" > "$ROOT/meta.txt" 2>&1; cat "$ROOT/meta.txt"
ok "saved despite tags and access rules"       'cmp -s "$D/cart.py" "$D/after"'
ok "permissions kept"                          '[ "$(stat -f%Lp "$D/cart.py")" = 640 ]'
ok "tag kept"                                  '[ "$(xattr -p com.example.tag "$D/cart.py" 2>/dev/null)" = hello ]'
ok "access rules kept"                         '[ "$(ls -le "$D/cart.py" | sed -n 2p)" = "$ACL1" ]'
ok "the date is new"                           '[ "$(stat -f%Sm -t%Y "$D/cart.py")" != 2020 ]'
chmod -N "$D/cart.py" 2>/dev/null; chmod -R -N "$D" 2>/dev/null
fresh changed 'a\n' 'b\n'; echo mine > "$D/cart.py"; OUT="$("$W" once "$D")"
ok "changed since it was read: refused"        '[ "$OUT" = Conflict ] && [ "$(cat "$D/cart.py")" = mine ]'

echo "== An editor that had the file open"
for ms in 20 500; do
  fresh "late$ms" 'old\n' 'new\n'; "$W" holdsave "$D" "$ms" & OUT="$("$W" latetest "$D")"; wait; echo "  writes $ms ms after the swap: $OUT"
  ok "its save is put back ($ms ms)"           '[ "$(cat "$D/cart.py")" = "my late save" ]'
done

echo "== Creating"
D="$ROOT/create"; mkdir -p "$D"; for i in 1 2 3 4 5 6 7 8; do "$W" create "$D" "$i" & done > "$ROOT/won.txt"; wait
ok "eight at once: exactly one wins"           '[ "$(grep -c won "$ROOT/won.txt")" = 1 ] && [ "won $(cat "$D/new.txt")" = "$(cat "$ROOT/won.txt")" ]'

echo "== Other disks"
hdiutil create -quiet -size 12m -fs APFS  -volname "$V1" "$ROOT/a.dmg" && hdiutil attach -quiet -nobrowse "$ROOT/a.dmg"
hdiutil create -quiet -size 12m -fs ExFAT -volname "$V2" "$ROOT/b.dmg" && hdiutil attach -quiet -nobrowse "$ROOT/b.dmg"
D="/Volumes/$V1/t"; mkdir -p "$D"; printf 'old\n' > "$D/before"; printf 'new\n' > "$D/after"; cp "$D/before" "$D/cart.py"; mkdir "$D/undo"
dd if=/dev/zero of="/Volumes/$V1/fill" bs=1m 2>/dev/null; dd if=/dev/zero of="/Volumes/$V1/fill2" bs=1k 2>/dev/null
"$W" once "$D" > "$ROOT/full.txt" 2>&1; cat "$ROOT/full.txt" | tail -1
ok "full disk: file is old or new, never a mix" 'cmp -s "$D/cart.py" "$D/before" || cmp -s "$D/cart.py" "$D/after"'
if [ -d "/Volumes/$V2" ] && mkdir -p "/Volumes/$V2/t"; then
  D="/Volumes/$V2/t"; printf 'old\n' > "$D/before"; printf 'new\n' > "$D/after"; cp "$D/before" "$D/cart.py"
  "$W" once "$D" 2>&1 | tail -1
  ok "ExFAT: refused or saved, file never broken" 'cmp -s "$D/cart.py" "$D/before" || cmp -s "$D/cart.py" "$D/after"'
  ok "ExFAT: no spare file left"               '[ -z "$(find "$D" -maxdepth 1 -name ".localsmith*")" ]'
else echo "VOID  ExFAT: the disk isn't there"; FAIL=$((FAIL+1)); fi

echo "== Trash"
T="$ROOT/localsmith-test-$$.txt"; echo hi > "$T"; /usr/bin/trash "$T"; R=$?
ok "macOS trash moved it"                      '[ $R -eq 0 ] && [ ! -e "$T" ]'
echo; echo "$PASS ok, $FAIL failed"; [ "$FAIL" -eq 0 ]
