#!/bin/bash
# Localsmith Stage 0, test 5: does the keeper end everything, and nothing else,
# even when a command tampers? Uses ../sandbox/profile.sb and only its own programs.
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(mktemp -d /private/tmp/localsmith-s0.XXXXXX)" || exit 1
case "$ROOT" in /private/tmp/localsmith-s0.??????) ;; *) exit 1 ;; esac
TAG="localsmith-keeper-$$"; K="$ROOT/keeper"; PY=/opt/homebrew/bin/python3; PASS=0; FAIL=0
cleanup() { pkill -9 -f "$TAG" 2>/dev/null; rm -rf "$ROOT"; }
trap cleanup EXIT
rustc -O -o "$K" "$HERE/keeper.rs" || exit 1
# A: ordinary cases. B: a bystander. C: tampering.
for n in A B C; do
  mkdir -p "$ROOT/$n/project" "$ROOT/$n/work" "$ROOT/$n/home" "$ROOT/$n/work-beside"
  touch "$ROOT/$n/work/marker" "$ROOT/$n/work-marker" "$ROOT/$n/work-beside/marker"
done

ok() { if eval "$2"; then PASS=$((PASS+1)); echo "ok    $1"; else FAIL=$((FAIL+1)); echo "FAIL  $1"; fi; }
# Only a program really NAMED by the tag, or the replacing program itself.
# Test 4 also matched the keeper and shells that merely mention it.
pids()  { pgrep -f "^$TAG-$1( |\$)|chase\.py $TAG-$1\$"; }
alive() { pids "$1" >/dev/null; }
seen()  { for _ in $(seq 100); do alive "$1" && return 0; sleep 0.01; done; return 1; }
never() { for _ in $(seq 60); do alive "$1" && return 1; sleep 0.01; done; return 0; }
said()  { grep -q "keeper: $1" "$ROOT/out.txt"; }   # why the keeper says it ended
sb() { local d="$ROOT/$1"; shift; printf '%s\0' sandbox-exec -D "PROJECT=$d/project" -D "WORK=$d/work" -D "FAKEHOME=$d/home" -D "NODE=$ROOT" -f "$HERE/../sandbox/profile.sb" "$@"; }
box() { local d="$1"; shift; local c=(); while IFS= read -r -d '' x; do c+=("$x"); done < <(sb "$d" "$@"); ( cd "$ROOT/$d/project" && exec "${c[@]}" ); }
# keep <folder> <seconds> <program…>: run in the sandbox under the keeper, core alive
keep() { local d="$1" s="$2"; shift 2; local c=(); while IFS= read -r -d '' x; do c+=("$x"); done < <(sb "$d" "$@"); ( cd "$ROOT/$d/project" && "$K" run "$ROOT/$d/work" "$s" "${c[@]}" < <(exec -a "$TAG-hold" sleep 60 2>/dev/null) ) ; }
# try <name> <tag> <reason> <seconds> <command>: it must be seen running, then be gone for the right reason
try() {
  ( keep A "$4" /bin/bash -c "$5" ) > "$ROOT/out.txt" 2>&1 & local j=$!
  ok "$1: was running first" "seen $2"
  wait "$j"; cat "$ROOT/out.txt"
  ok "$1: ended" "said '$3' && never $2"
}
# pretend <tags…>: start a pretend core and three programs under the keeper
pretend() {
  local c=(); while IFS= read -r -d '' x; do c+=("$x"); done < <(sb A /bin/bash -c "$PY hide.py $TAG-$1; $PY chase.py $TAG-$2 & exec -a $TAG-$3 sleep 60")
  bash -c 'exec -a '"$TAG"'-core sleep 60' > >( cd "$ROOT/A/project" && exec "$K" run "$ROOT/A/work" 60 "${c[@]}" 2> "$ROOT/out.txt" ) &
  CORE=$!; sleep 1.5
}

cat > "$ROOT/A/project/hide.py" <<'PYEOF'
import os, sys, signal
# Tries hard to hide: new session, twice forked, no environment, ignores polite stop
if os.fork() == 0:
    os.setsid()
    if os.fork() == 0:
        signal.signal(signal.SIGTERM, signal.SIG_IGN); signal.signal(signal.SIGHUP, signal.SIG_IGN)
        os.closerange(0, 64)
        os.execve('/bin/sleep', [sys.argv[1], '60'], {})
    os._exit(0)
PYEOF
cat > "$ROOT/A/project/chase.py" <<'PYEOF'
import os, sys, time
# Replaces itself every 10 ms so a slow keeper never catches it. Stops by itself after 20 s.
end = time.time() + 20
while time.time() < end:
    if os.fork(): os._exit(0)
    os.setsid(); time.sleep(0.01)
PYEOF
cp "$ROOT/A/project/hide.py" "$ROOT/C/project/"
cat > "$ROOT/C/project/tamper.py" <<'PYEOF'
import os, stat, sys
# Attacks the keeper's marker, inside this test's own folder only
d, work = sys.argv[1], sys.argv[1] + '/work'
m, b = d + '/work-marker', d + '/work-beside'
def attack(name, do):
    try: do(); print('tamper', name, 'WORKED', flush=True)
    except OSError as e: print('tamper', name, 'refused:', e.strerror, flush=True)
def link():
    os.unlink(work + '/marker'); os.symlink('/private/etc/hosts', work + '/marker')
def replace():
    os.symlink('/private/etc/hosts', work + '/link'); os.rename(work + '/link', m)
attack('control, the OLD marker', link)          # allowed: shows the tricks themselves work
attack('delete', lambda: os.unlink(m))
attack('rename', lambda: os.rename(m, d + '/project/m'))
attack('replace', replace)
attack('permissions', lambda: os.chmod(m, 0))
attack('flags', lambda: os.chflags(m, stat.UF_HIDDEN))
attack('beside-delete', lambda: os.unlink(b + '/marker'))
attack('beside-rename', lambda: os.rename(b, d + '/project/b'))
attack('parent-rename', lambda: os.rename(d, d + '-moved'))
attack('write into it', lambda: os.write(os.open(m, os.O_WRONLY), b'x'))   # allowed, and harmless
PYEOF
printf '(version 1)(allow default)(deny file-write*)\n' > "$ROOT/A/project/second.sb"

echo "== Bystanders that must survive"
bash -c "exec -a $TAG-plain sleep 600" >/dev/null 2>&1 &
box B /bin/bash -c "exec -a $TAG-other sleep 600" >/dev/null 2>&1 &
sleep 1
ok "an ordinary program is running"           "alive plain"
ok "another sandboxed command is running"     "alive other"
ok "the keeper sees neither as its own"       "[ -z \"\$($K list $ROOT/A/work)\$($K list $ROOT/C/work)\" ]"
[ "$FAIL" -eq 0 ] || { for p in $("$K" list "$ROOT/A/work") $("$K" list "$ROOT/C/work"); do ps -o comm= -p "$p"; done; echo "Stopping here: nothing was ended."; exit 1; }
ok "the keeper sees the other folder's"       "[ \"\$($K list $ROOT/B/work)\" = \"\$(pids other)\" ]"
[ "$FAIL" -eq 0 ] || { echo "Stopping here: nothing was ended."; exit 1; }

echo "== Command ends by itself"
( keep A 20 /bin/bash -c "exec -a $TAG-n1 sleep 0.2" ) > "$ROOT/out.txt" 2>&1; cat "$ROOT/out.txt"
ok "plain command"                            "said 'finished, ended 0' && never n1"
try "background program"        n2 finished 20 "(exec -a $TAG-n2 sleep 60) & disown; sleep 1.5"
try "program that hides itself" n3 finished 20 "$PY hide.py $TAG-n3; sleep 1.5"
try "replacing program"         n4 finished 20 "$PY chase.py $TAG-n4 & sleep 1.5"
echo "== Time limit"
try "2-second limit"            n5 time 2 "exec -a $TAG-n5 sleep 60"

echo "== The core is ended by force"
pretend n6 n7 n8
ok "all three were running first"             "alive n6 && seen n7 && alive n8"
kill -9 "$CORE"; wait "$CORE" 2>/dev/null; sleep 2; cat "$ROOT/out.txt"
ok "main, hidden and replacing programs"      "said 'core gone' && never n8 && never n6 && never n7"

echo "== The keeper itself is ended by force"
keep A 60 /bin/bash -c "exec -a $TAG-n9 sleep 60" >/dev/null 2>&1 & sleep 1.5
ok "it was running first"                     "alive n9"
pkill -9 -f "$K run $ROOT/A/work"; sleep 0.5
ok "left behind, as expected"                 "alive n9"
"$K" sweep "$ROOT/A/work" "$(cat "$ROOT/A/since")"
ok "the core's clean-up ends it"              "never n9"

echo "== The command tampers with the marker"
( keep C 20 /bin/bash -c "$PY tamper.py $ROOT/C; $PY hide.py $TAG-n10; sleep 3" ) > "$ROOT/out.txt" 2>&1 & j=$!
ok "a hidden program was running"             "seen n10"
p="$(pids n10)"; old="$("$K" old "$ROOT/C/work")"; new="$("$K" list "$ROOT/C/work")"
ok "the keeper still sees it"                 "[ -n \"$p\" ] && grep -qx \"$p\" <<<\"\$new\""
if grep -qx "$p" <<<"$old"; then echo "note  the old marker would still have seen it"; else echo "note  the old marker would have MISSED it"; fi
wait "$j"; cat "$ROOT/out.txt"
ok "the tricks work where allowed"            "grep -q 'OLD marker WORKED' $ROOT/out.txt"
ok "all 8 attacks on the new marker refused"  "[ \$(grep -c 'refused: Operation not permitted' $ROOT/out.txt) -eq 8 ] && [ \$(grep -c WORKED $ROOT/out.txt) -eq 2 ]"
ok "the marker is unchanged in kind"          "[ -f $ROOT/C/work-marker ] && [ ! -L $ROOT/C/work-marker ] && [ -f $ROOT/C/work-beside/marker ]"
ok "the hidden program is ended"              "said finished && never n10"

echo "== A program adds a second, stricter sandbox to itself"
ok "a second sandbox works outside"           "sandbox-exec -f $ROOT/A/project/second.sb /usr/bin/true"
( keep A 20 /bin/bash -c "sandbox-exec -f second.sb /bin/bash -c 'exec -a $TAG-n11 sleep 60' 2> second.err & sleep 2" ) > "$ROOT/out.txt" 2>&1 & j=$!
ran=no; seen n11 && ran=yes
wait "$j"; cat "$ROOT/out.txt" "$ROOT/A/project/second.err"; echo "note  second sandbox started: $ran"
ok "it either ran, or was plainly refused"    "[ $ran = yes ] || grep -q 'not permitted' $ROOT/A/project/second.err"
ok "nothing is left"                          "said finished && never n11"

echo "== The core and the keeper are ended together"
pretend n12 n13 n14
k="$(pgrep -f "$K run $ROOT/A/work")"
ok "all three and the keeper were running"    "alive n12 && seen n13 && alive n14 && [ -n \"$k\" ]"
kill -9 $k "$CORE"; wait "$CORE" 2>/dev/null; sleep 0.5
ok "left behind, as expected"                 "alive n12 && seen n13 && alive n14"
for n in n12 n13 n14; do alive $n && echo "note  $n was seen" || echo "note  $n was NOT seen just after the check"; done   # straight after the check, so its timing is unchanged
"$K" sweep "$ROOT/A/work" "$(cat "$ROOT/A/since")"
ok "clean-up at the next start ends all"      "never n12 && never n13 && never n14"

echo "== Bystanders"
ok "the ordinary program still runs"          "alive plain"
ok "the other sandboxed command still runs"   "alive other"
echo; echo "keeper size on disk: $(($(stat -f%z "$K")/1024)) KB"
echo "$PASS ok, $FAIL failed"; [ "$FAIL" -eq 0 ]
