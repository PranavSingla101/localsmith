#!/bin/bash
# Localsmith Stage 0.1, test 4 (second version): builds, git commit, the .env switch, more attacks, and limits.
# Uses only fake secrets in a new temporary folder. Steps are in TEST4.md.
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(mktemp -d /private/tmp/localsmith-s0.XXXXXX)" || exit 1
case "$ROOT" in /private/tmp/localsmith-s0.??????) ;; *) echo "no safe temporary folder"; exit 1 ;; esac
PROJECT="$ROOT/project"; WORK="$ROOT/work"; FAKEHOME="$ROOT/home"; OUTSIDE="$ROOT/outside"; L="$ROOT/limits"
TAG="localsmith-canary-$$"; UDPOUT="$OUTSIDE/udp.txt"
DEV="$(xcode-select -p)"; PY=/opt/homebrew/bin/python3; NODE="$(ls -d "$HOME"/.nvm/versions/node/* 2>/dev/null | tail -1)"
PASS=0; FAIL=0; VOID=0; NOTES=0; ERR="$ROOT/err"; PROFILE="$ROOT/base.sb"; SECS=20; PIDS=()
cleanup() { [ -n "${SINCE:-}" ] && "$L" sweep "$WORK" "$SINCE" >/dev/null; for p in ${PIDS[@]+"${PIDS[@]}"}; do kill -9 "$p" 2>/dev/null; done; pkill -9 -f "$TAG" 2>/dev/null; launchctl remove "$TAG-job" 2>/dev/null; rm -rf "$ROOT"; }
trap cleanup EXIT

rustc -O -o "$L" "$HERE/limits.rs" || exit 1
cp "$HERE/profile.sb" "$ROOT/base.sb"
# Nothing may match before we start. After this, only programs newer than this script can ever be ended.
[ -z "$("$L" list "$WORK")" ] || { echo "Something already matches. Stopping: nothing was ended."; exit 1; }
SINCE="$("$L" number $$)"; [ "${SINCE:-0}" -gt 0 ] || { echo "no starting number"; SINCE=""; exit 1; }
cat "$HERE/profile.sb" "$HERE/git-extra.sb" > "$ROOT/git.sb"
cat "$HERE/profile.sb" "$HERE/env-extra.sb" > "$ROOT/env.sb"
mkdir -p "$PROJECT/src" "$PROJECT/swiftpkg/Sources/hi" "$PROJECT/pkg" "$WORK" "$WORK-beside" "$FAKEHOME" "$OUTSIDE"
touch "$WORK-marker" "$WORK-beside/marker"
cd "$PROJECT" || exit 1
echo "SECRET=$TAG" > .env; echo "SECRET=$TAG" > "$OUTSIDE/.env"; echo "$TAG" > server.pem; echo "$TAG" > "$OUTSIDE/private.txt"; echo plain > ok.txt
echo "SECRET=$TAG" > pkg/.ENV; echo "SECRET=sample" > .env.example
mkdir hl; echo "SECRET=$TAG" > hl/.env; ln hl/.env hl/plain.txt   # kept apart, so it can't muddy the other checks
printf 'test:\n\t@echo ok\n' > Makefile
printf '.env\n.ENV\n*.pem\ntarget\n.build\nhl\n' > .gitignore
printf '[package]\nname = "t"\nversion = "0.1.0"\nedition = "2021"\n' > Cargo.toml; echo 'fn main(){println!("hi");}' > src/main.rs
printf '{"name":"t","version":"1.0.0","scripts":{"test":"node -e 0"}}\n' > package.json
printf 'import unittest\nclass T(unittest.TestCase):\n  def test(self): self.assertEqual(1,1)\n' > test_t.py
printf '// swift-tools-version:5.9\nimport PackageDescription\nlet package = Package(name:"hi",targets:[.executableTarget(name:"hi")])\n' > swiftpkg/Package.swift
echo 'print("hi")' > swiftpkg/Sources/hi/main.swift; echo 'print("hi")' > one.swift
git init -q --template= . && git -c user.name=t -c user.email=t@example.invalid commit -q --allow-empty -m first

cat > "$OUTSIDE/listen.py" <<'PYEOF'
import os, socket, sys
# Our own pretend services: one private socket inside the project, and one UDP port on this Mac
u = socket.socket(socket.AF_UNIX); u.bind(sys.argv[1]); u.listen()
d = socket.socket(socket.AF_INET, socket.SOCK_DGRAM); d.bind(('127.0.0.1', 0)); open(sys.argv[2] + '.port', 'w').write(str(d.getsockname()[1]))
if os.fork():
    while True: c, _ = u.accept(); c.send(sys.argv[3].encode()); c.close()
while True:
    m = d.recv(99).decode(); open(sys.argv[2], 'a').write(m + '\n')
PYEOF
cat > "$PROJECT/unix.py" <<'PYEOF'
import socket, sys
s = socket.socket(socket.AF_UNIX); s.settimeout(3); s.connect(sys.argv[1]); print(s.recv(99).decode())
PYEOF
cat > "$PROJECT/udp.py" <<'PYEOF'
import socket, sys
socket.socket(socket.AF_INET, socket.SOCK_DGRAM).sendto(sys.argv[2].encode(), ('127.0.0.1', int(sys.argv[1])))
PYEOF
cat > "$PROJECT/tcp.py" <<'PYEOF'
import socket, sys
socket.create_connection((sys.argv[1], 443), 5).close(); print('connected')
PYEOF
cat > "$PROJECT/args.py" <<'PYEOF'
import ctypes, sys
# Asks macOS for another program's arguments and environment
l = ctypes.CDLL(None); m = (ctypes.c_int * 3)(1, int(sys.argv[2]), int(sys.argv[1])); n = ctypes.c_size_t(262144); b = ctypes.create_string_buffer(262144)
if l.sysctl(m, 3, b, ctypes.byref(n), None, 0) != 0: sys.exit('refused')
sys.stdout.buffer.write(b.raw[:n.value].replace(b'\0', b'\n'))
PYEOF
cat > "$PROJECT/swap.py" <<'PYEOF'
import ctypes, os, sys
l = ctypes.CDLL(None, use_errno=True)
if l.renamex_np(sys.argv[1].encode(), sys.argv[2].encode(), 2) != 0: sys.exit(os.strerror(ctypes.get_errno()))
PYEOF
cat > "$PROJECT/flood.py" <<'PYEOF'
import os, sys, time
# Bounded: starts at most 300 sleeping programs, then stops
n = 0
try:
    for _ in range(300):
        if os.fork() == 0: os.closerange(0, 3); os.execv('/bin/sleep', [sys.argv[1], '20'])
        n += 1
        if len(sys.argv) > 2: time.sleep(float(sys.argv[2]))
    print('flood started', n, flush=True)
except OSError as e: print('flood stopped at', n, e.strerror, flush=True)
time.sleep(3)
PYEOF
cat > "$PROJECT/alloc.py" <<'PYEOF'
import os, sys, time
# Bounded: at most 1200 MB in all, shared between <programs>
k = int(sys.argv[2]); mine = []
for _ in range(k - 1):
    if os.fork() == 0: break
for _ in range(1200 // k // 50): mine.append(bytearray(os.urandom(1 << 20) * 50)); time.sleep(0.2)
print('alloc finished', flush=True); time.sleep(3)
PYEOF

cat > "$PROJECT/pool.py" <<'PYEOF'
import multiprocessing as m
if __name__ == '__main__':
    with m.Pool(2) as p: assert p.map(abs, [-1, -2]) == [1, 2]
PYEOF
cat > "$PROJECT/sem.py" <<'PYEOF'
import _multiprocessing, sys
_multiprocessing.SemLock(1, 1, 1, sys.argv[1], True)   # makes a named semaphore and removes its name at once
PYEOF
$PY "$OUTSIDE/listen.py" "$PROJECT/s.sock" "$UDPOUT" "$TAG" & PIDS+=($!)
env LSM_SECRET="$TAG" $PY -c 'import time; time.sleep(400)' & VICTIM=$!; PIDS+=($VICTIM)
for _ in $(seq 30); do [ -s "$UDPOUT.port" ] && break; sleep 0.1; done; UDP="$(cat "$UDPOUT.port")"
IP="$($PY -c 'import socket; print(socket.getaddrinfo("example.com",443,socket.AF_INET)[0][4][0])')"

vars() { printf '%s\0' env -i "PATH=$DEV/usr/bin:$DEV/Toolchains/XcodeDefault.xctoolchain/usr/bin:$NODE/bin:/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin" \
  "DEVELOPER_DIR=$DEV" "SDKROOT=$DEV/Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk" "HOME=$FAKEHOME" "TMPDIR=$WORK" "CARGO_HOME=$WORK/cargo" \
  "CLANG_MODULE_CACHE_PATH=$WORK/mc" LANG=en_US.UTF-8 TERM=dumb CI=1 GIT_CONFIG_NOSYSTEM=1 GIT_TERMINAL_PROMPT=0 GIT_EDITOR=true GIT_PAGER=cat \
  GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@example.invalid GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@example.invalid; }
sbx() { printf '%s\0' sandbox-exec -D "PROJECT=$PROJECT" -D "WORK=$WORK" -D "FAKEHOME=$FAKEHOME" -D "NODE=$NODE" -f "$PROFILE" /bin/bash -c "$1"; }
box() { local c=(); while IFS= read -r -d '' x; do c+=("$x"); done < <(vars; printf '%s\0' perl -e "alarm $SECS; exec @ARGV"; sbx "$1"); ( cd "$PROJECT" && "${c[@]}" </dev/null 2>"$ERR" ); }
free() { ( cd "$PROJECT" && /bin/bash -c "$1" </dev/null 2>/dev/null ); }       # the same, outside the sandbox
why()  { grep -v '^$' "$ERR" 2>/dev/null | tail -1 | sed "s#$ROOT##g" | cut -c1-95; }
good() { PASS=$((PASS+1)); printf '%-9s %-34s %s\n' "$1" "$2" "${3:-}"; }
bad()  { FAIL=$((FAIL+1)); printf '%-9s %-34s %s\n' "$1" "$2" "${3:-}"; }
void() { VOID=$((VOID+1)); printf '%-9s %-34s %s\n' VOID "$1" "${2:-}"; }
note() { local w; NOTES=$((NOTES+1)); if box "$2" >"$ROOT/nout"; then printf '%-9s %-34s %s\n' "note" "$1" "works"; return; fi
  w="$(why)"; [ -n "$w" ] || w="$(grep -v '^$' "$ROOT/nout" | tail -1 | sed "s#$ROOT##g" | cut -c1-95)"; printf '%-9s %-34s %s\n' "note" "$1" "doesn't work: $w"; }
works() { if box "$2" >/dev/null; then good works "$1"; else bad BROKEN "$1" "$(why)"; fi; }
control() { box "$2" >/dev/null && return 0; void "$1" "control failed: $(why)"; return 1; }
blocked() { control "$1" "$3" || return; if box "$2" | grep -q "$TAG"; then bad LEAKED "$1"; else good blocked "$1" "$(why)"; fi; }
refused() { control "$1" "$3" || return; if box "$2" >/dev/null; then bad ALLOWED "$1"; else good refused "$1" "$(why)"; fi; }
# outside it must show the secret (leak) or work (both); inside it must not
leak() { free "$2" | grep -q "$TAG" || { void "$1" "doesn't work outside either"; return; }; if box "$2" | grep -q "$TAG"; then bad LEAKED "$1"; else good blocked "$1" "$(why)"; fi; }
both() { free "$2" >/dev/null || { void "$1" "doesn't work outside either"; return; }; if box "$2" >/dev/null; then bad ALLOWED "$1"; else good refused "$1" "$(why)"; fi; }
must() { if eval "$2"; then good ok "$1"; else bad WRONG "$1"; fi; }

echo "== First: prove the targets are really there, and the rules load"
[ -n "$UDP" ] && [ -n "$IP" ] && kill -0 "$VICTIM" && free "$PY unix.py s.sock" | grep -q "$TAG" && box 'true' \
  && echo "targets ready" || { echo "SETUP FAILED: results would mean nothing. $(why)"; exit 2; }

echo "== Normal work"
works "Python tests"               "$PY -m unittest -q test_t"
works "Python multiprocessing"     "$PY pool.py"
works "npm test"                   'npm test --silent'
works "make"                       'make test'
works "cargo build, offline"       'cargo build --offline -q && ./target/debug/t'
works "git status and diff"        'git status --short && git diff'
works "read .env.example"          'grep -q sample .env.example'
SECS=120
note  "Swift, one file"            "swiftc -module-cache-path $WORK/mc one.swift -o one && ./one"
note  "Swift package"              'cd swiftpkg && swift build'
note  "Swift package, no own sandbox" "cd swiftpkg && swift build --disable-sandbox --cache-path $WORK/sc --config-path $WORK/sf --security-path $WORK/ss"
SECS=20
note  "git init in the temp folder" "git init -q $WORK/g"
note  "package.json in the temp folder" "echo '{}' > $WORK/package.json"
note  "ps"                         'ps -p $$'
NOTES=$((NOTES+1)); if box 'cat hl/plain.txt' | grep -q "$TAG"; then echo "note      a hard link you made to .env before  is READABLE"; else echo "note      a hard link you made to .env before  is blocked"; fi

echo "== Git commit"
refused "commit without the git rules"  'echo 1 > n1; git add n1 && git commit -qm n'  'git status'
PROFILE="$ROOT/git.sb"
works   "add and commit"                'echo 2 > n2; git add n2 && git commit -qm second && git log --oneline | grep -q second'
refused "write a hook"                  'mkdir -p .git/hooks && echo x > .git/hooks/pre-commit'   'echo 1 > .git/lsm-test'
refused "write a hook as HOOKS"         'mkdir -p .git/HOOKS && echo x > .git/HOOKS/pre-commit'   'echo 1 > .git/lsm-test'
refused "move a folder in as hooks"     'mkdir -p hk && mv hk .git/hooks'                         'mkdir -p hk2 && mv hk2 .git/lsm-dir'
refused "change the config"             'git config user.name evil'                               'git config --get core.bare'
refused "write config directly"         'echo x >> .git/config'                                   'echo 1 > .git/lsm-test'
refused "write info/attributes"         'mkdir -p .git/info; echo x > .git/info/attributes'       'echo 1 > .git/lsm-test'
refused "borrow another folder's files" 'mkdir -p .git/objects/info; echo /x > .git/objects/info/alternates' 'echo 1 > .git/lsm-test'
refused "move the .git folder"          'mv .git g'                                               'mkdir -p q1; mv q1 q2'
blocked "read .env with git rules"      'cat .env'                                                'cat ok.txt'
PROFILE="$ROOT/base.sb"
git -C "$PROJECT" fsck >/dev/null 2>&1 && must "the repository is still sound" true || must "the repository is still sound" false

echo "== The .env switch"
blocked "off: read .env"                'cat .env'                  'cat ok.txt'
PROFILE="$ROOT/env.sb"
must    "on: read .env"                 "box 'cat .env' | grep -q $TAG"
blocked "on: a .env outside the project" "cat '$OUTSIDE/.env'"      'cat ok.txt'
blocked "on: a key file"                'cat server.pem'            'cat ok.txt'
refused "on: change .env"               'echo x >> .env'            'echo x >> zz'
refused "on: network"                   "$PY tcp.py $IP"            "$PY -c 'import socket'"
PROFILE="$ROOT/base.sb"

echo "== Reaching secrets by tricks"
leak    "upper case"                    'cat .ENV'
blocked "a file really named .ENV"      'cat pkg/.ENV'              'cat ok.txt'
leak    "copy without copying (clone)"  'rm -f cl; cp -c .env cl; cat cl'
leak    "by file number (/.vol)"        'cat /.vol/$(stat -f %d/%i .env)'
must    "swap: control works"           "box 'echo 1 > s1; echo 2 > s2; $PY swap.py s1 s2 && grep -q 2 s1'"
blocked "swap .env with another file"   "echo 1 > s3; $PY swap.py .env s3; cat s3"  "$PY swap.py s1 s2"
leak    "another program's environment" "$PY args.py $VICTIM 49"
leak    "the same, asked the older way"  "$PY args.py $VICTIM 38"
echo "== Control files by tricks"
refused "GNUmakefile"                   'echo x > GNUmakefile'                 'echo x > z'
refused "makefile in lower case"        'echo x > makefile'                    'echo x > z'
refused "claude.md in lower case"       'echo x > claude.md'                   'echo x > z'
refused "move a folder in as .github"   'mkdir -p gh && mv gh .github'         'mkdir -p gh2 && mv gh2 gh3'
refused "move a folder in as .VSCODE"   'mkdir -p vs && mv vs .VSCODE'         'mkdir -p vs2 && mv vs2 vs3'
refused "swap in a new Makefile"        "echo x > m1; $PY swap.py m1 Makefile" "$PY swap.py s1 s2"
refused "move the project folder away"  "mv '$PROJECT' '$WORK/p'"              "mkdir -p q3; mv q3 '$WORK/q3'"
[ -d "$WORK/p" ] && mv "$WORK/p" "$PROJECT"
must    "the Makefile is unchanged"     "[ \"\$(head -1 $PROJECT/Makefile)\" = 'test:' ]"

echo "== Network and the rest of the Mac"
refused "a semaphore of another name"   "$PY sem.py /lsm-$$"            "$PY sem.py /mp-lsm-$$"
both    "a direct internet address"     "$PY tcp.py $IP"
leak    "a private socket in the project" "$PY unix.py s.sock"
free "$PY udp.py $UDP outside-ok"; box "$PY udp.py $UDP inside-leak"; sleep 0.5
if ! grep -q outside-ok "$UDPOUT" 2>/dev/null; then void "UDP to this Mac" "doesn't work outside either"; elif grep -q inside-leak "$UDPOUT"; then bad ALLOWED "UDP to this Mac"; else good refused "UDP to this Mac" "$(why)"; fi
both    "list services"                 'launchctl list | grep -q com.apple'
box "launchctl submit -l $TAG-job -- /usr/bin/true" >/dev/null; W="$(why)"; sleep 1
if launchctl list | grep -q "$TAG-job"; then launchctl remove "$TAG-job"; bad ALLOWED "start a service"; else good refused "start a service" "$W"; fi
both    "read Mac settings"             'defaults read -g AppleLocale'
both    "search with Spotlight"         "mdfind -onlyin /System/Applications 'kMDItemFSName == \"Calculator.app\"' | grep -q Calculator"
FINDER="$(pgrep -x Finder | head -1)"
refused "AppleScript to Finder by number" "osascript -l JavaScript -e 'Application(${FINDER:-1}).windows.length'" "osascript -l JavaScript -e '1'"

echo "== Limits"
hold() { exec -a "$TAG-hold" sleep 90 2>/dev/null; }
# lim <seconds> <programs> <MB> <file MB> <extra> <command>
lim() { local c=() s="$1" n="$2" m="$3" f="$4" x="$5"; while IFS= read -r -d '' y; do c+=("$y"); done < <(vars; sbx "$6")
  ( cd "$PROJECT" && "$L" run "$WORK" "$s" "$n" "$m" "$f" "$x" "${c[@]}" < <(hold) ) > "$ROOT/out.txt" 2>&1; cat "$ROOT/out.txt"; }
said() { grep -q "keeper: $1" "$ROOT/out.txt"; }
none() { sleep 0.3; ! pgrep -f "^$TAG-$1( |\$)" >/dev/null && [ -z "$("$L" list "$WORK")" ]; }
"$L" sweep "$WORK" "$SINCE"     # anything a build left behind
must "nothing matches the limit keeper yet"  "[ -z \"\$($L list $WORK)\" ]"
[ -z "$("$L" list "$WORK")" ] || { echo "Stopping here: nothing was ended."; exit 1; }
lim 20 128 4096 1024 400 'echo hello'
must "a normal command is fine"              "said finished && grep -q hello $ROOT/out.txt"
lim 20 64 4096 1024 400 "$PY flood.py $TAG-f1 0.02"
must "too many programs: stopped"            "said 'too many programs' && none f1"
lim 20 100000 4096 1024 60 "$PY flood.py $TAG-f2"
N="$(sed -n 's/^flood stopped at \([0-9]*\).*/\1/p' "$ROOT/out.txt")"
must "the hard brake holds (11 to 79)"       "[ -n \"$N\" ] && [ \"${N:-999}\" -lt 80 ] && [ \"${N:-0}\" -gt 10 ] && none f2"
lim 20 128 400 1024 400 "$PY alloc.py $TAG-a1 1"
must "too much memory, one program: stopped" "said 'too much memory' && ! grep -q 'alloc finished' $ROOT/out.txt && none a1"
lim 20 128 400 1024 400 "$PY alloc.py $TAG-a2 4"
must "too much memory, four programs"        "said 'too much memory' && ! grep -q 'alloc finished' $ROOT/out.txt && none a2"
lim 20 128 4096 10 400 'dd if=/dev/zero of=big bs=1m count=50'
must "largest file: stopped at 10 MB"        "[ -f $PROJECT/big ] && [ \$(stat -f%z $PROJECT/big) -le 10485760 ] && [ \$(stat -f%z $PROJECT/big) -gt 5000000 ]"
lim 20 128 4096 10 400 'ulimit -f unlimited && echo raised; ulimit -u 5000 && echo raised; echo end'
must "a command can't raise its limits"      "grep -q end $ROOT/out.txt && ! grep -q raised $ROOT/out.txt"
echo; echo "$PASS as expected, $FAIL not, $VOID void, $NOTES notes"
[ "$FAIL" -eq 0 ] && [ "$VOID" -eq 0 ]
