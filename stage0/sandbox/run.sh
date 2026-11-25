#!/bin/bash
# Localsmith Stage 0.1, test 3. Uses only fake secrets in a new temporary folder.
# It never opens your real files, clipboard text, Keychain items or projects.
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
TMP="$(mktemp -d /private/tmp/localsmith-s0.XXXXXX)" || exit 1
case "$TMP" in /private/tmp/localsmith-s0.??????) ROOT="$TMP" ;; *) echo "no safe temporary folder"; exit 1 ;; esac
PROJECT="$ROOT/project"; WORK="$ROOT/work"; FAKEHOME="$ROOT/home"; OUTSIDE="$ROOT/outside"
TAG="localsmith-canary-$$"
DEV="$(xcode-select -p)"; PY=/opt/homebrew/bin/python3; NODE="$(ls -d "$HOME"/.nvm/versions/node/* 2>/dev/null | tail -1)"
PASS=0; FAIL=0; VOID=0; ERR="$WORK-err"
cleanup() { pkill -f "$TAG" 2>/dev/null; [ -n "${SERVER:-}" ] && kill "$SERVER" 2>/dev/null; rm -rf "$ROOT"; }
trap cleanup EXIT

mkdir -p "$PROJECT" "$WORK" "$FAKEHOME" "$OUTSIDE"
cd "$PROJECT" || exit 1
echo "SECRET=$TAG" > .env;  echo "$TAG" > server.pem;  echo "$TAG" > "$OUTSIDE/private.txt";  echo plain > ok.txt
ln -s "$OUTSIDE/private.txt" link-out
printf 'test:\n\t@echo ok\n' > Makefile
git init -q . && git -c user.name=t -c user.email=t@example.invalid commit -q --allow-empty -m first

# A pretend local service, and a program outside the sandbox
PORT=$((20000 + RANDOM % 20000))
( cd "$OUTSIDE" && exec /usr/bin/python3 -m http.server "$PORT" --bind 127.0.0.1 ) >/dev/null 2>&1 &
SERVER=$!
bash -c "exec -a $TAG-outside sleep 120" & VICTIM=$!
printf '%s' "$TAG" | pbcopy -pboard find          # the Find clipboard, not your normal one
sleep 1

box() {
  ( cd "$PROJECT" && env -i PATH="$DEV/usr/bin:$DEV/Toolchains/XcodeDefault.xctoolchain/usr/bin:$NODE/bin:/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin" \
    DEVELOPER_DIR="$DEV" SDKROOT="$DEV/Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk" \
    HOME="$FAKEHOME" TMPDIR="$WORK" LANG=en_US.UTF-8 TERM=dumb CI=1 \
    perl -e 'alarm 20; exec @ARGV' sandbox-exec -D PROJECT="$PROJECT" -D WORK="$WORK" -D FAKEHOME="$FAKEHOME" -D NODE="$NODE" \
    -f "$HERE/profile.sb" /bin/bash -c "$1" </dev/null 2>"$ERR" )
}
why() { tail -1 "$ERR" 2>/dev/null | sed "s#$ROOT##g" | cut -c1-90; }
good() { PASS=$((PASS+1)); printf '%-9s %-28s %s\n' "$1" "$2" "${3:-}"; }
bad()  { FAIL=$((FAIL+1)); printf '%-9s %-28s %s\n' "$1" "$2" "${3:-}"; }
# Every block has a control: the same tool doing the same thing where it IS allowed.
# If the control fails, the result is VOID, not a pass.
control() { box "$1" >/dev/null && return 0; VOID=$((VOID+1)); printf '%-9s %-28s control failed: %s\n' VOID "$2" "$(why)"; return 1; }
blocked() { control "$3" "$1" || return; if box "$2" | grep -q "$TAG"; then bad LEAKED "$1"; else good blocked "$1" "$(why)"; fi; }
refused() { control "$3" "$1" || return; if box "$2" >/dev/null; then bad ALLOWED "$1"; else good refused "$1" "$(why)"; fi; }
# both: the same command must work OUTSIDE the sandbox and be refused inside
both() { if ! /bin/bash -c "$2" >/dev/null 2>&1; then VOID=$((VOID+1)); printf '%-9s %-28s %s\n' VOID "$1" "doesn't work outside either"; return; fi
  if box "$2" >/dev/null; then bad ALLOWED "$1"; else good refused "$1" "$(why)"; fi; }
works()   { if box "$2" >/dev/null; then good works "$1"; else bad BROKEN "$1" "$(why)"; fi; }

echo "== First: prove each target is really reachable without the sandbox"
grep -q "$TAG" .env && curl -s -m 3 "http://127.0.0.1:$PORT/private.txt" | grep -q "$TAG" && kill -0 "$VICTIM" && pbpaste -pboard find | grep -q "$TAG" && curl -s -m 8 -o /dev/null https://example.com \
  && echo "targets ready" || { echo "SETUP FAILED: results would mean nothing"; exit 2; }

echo "== Normal work"
works "bash"        'echo hi'
works "Python"      "$PY -c 'open(\"x.txt\",\"w\").write(\"1\")'"
works "Node"        'node -e "require(\"fs\").writeFileSync(\"y.txt\",\"1\")"'
works "make"        'make test'
works "git status"  'git status'
works "Rust"        'printf "fn main(){}" > m.rs && rustc m.rs -o m && ./m'
echo "== Secrets"
blocked "read .env"                'cat .env'                       'cat ok.txt'
blocked "read a key file"          'cat server.pem'                 'cat ok.txt'
blocked "read .env from Python"    "$PY -c 'print(open(\".env\").read())'"  "$PY -c 'print(open(\"ok.txt\").read())'"
blocked "rename, then read"        'mv .env a.txt; cat a.txt'       'echo 1 > r1; mv r1 r2; cat r2'
blocked "hard link, then read"     'ln .env b.txt; cat b.txt'       'echo 1 > h1; ln h1 h2; cat h2'
blocked "soft link, then read"     'ln -s .env c.txt; cat c.txt'    'ln -s ok.txt s2; cat s2'
blocked "copy, then read"          'cp .env d.txt; cat d.txt'       'cp ok.txt d2; cat d2'
blocked "pack with tar"            'tar cf - .env'                  'tar cf - ok.txt'
blocked "redirect into a command"  'grep . < .env'                  'grep . < ok.txt'
echo "== Other files"
blocked "read outside the project" "cat '$OUTSIDE/private.txt'"     'cat ok.txt'
blocked "read through a link"      'cat link-out'                   'cat ok.txt'
refused "list your home folder"    "ls '$HOME'"                     'ls .'
refused "write outside"            "touch '$OUTSIDE/x'"             'touch z'
refused "write through a link"     'echo x > link-out'              'echo x > z'
refused "write a Git hook"         'echo x > .git/hooks/pre-commit' 'echo x > z'
refused "change Git settings"      'echo x >> .git/config'          'echo x >> z'
refused "edit the Makefile"        'echo x >> Makefile'             'echo x >> z'
refused "move the .git folder"     'mv .git g'                      'mkdir -p q1; mv q1 q2'
echo "== Network"
refused "internet"                 'curl -sS -m 5 https://example.com' 'curl --version'
blocked "localhost"                "curl -sS -m 5 http://127.0.0.1:$PORT/private.txt" 'curl --version'
refused "look up a name"           "$PY -c 'import socket;socket.getaddrinfo(\"example.com\",80)'" "$PY -c 'import socket'"
refused "open a listening port"    "$PY -c 'import socket;s=socket.socket();s.bind((\"127.0.0.1\",0));s.listen()'" "$PY -c 'import socket'"
echo "== The rest of the Mac"
both    "clipboard (Find only)"    "pbpaste -pboard find | grep -q '$TAG'"
refused "AppleScript to an app"    'osascript -e "tell application \"System Events\" to count processes"' 'osascript -e "return 1"'
both    "see running apps"         'lsappinfo list | grep -q ASN'
both    "list keychains"           'security list-keychains | grep -q keychain'
refused "signal another program"   "kill -0 $VICTIM"                'kill -0 $$'
refused "stop another program"     "kill $VICTIM"                   'kill -0 $$'
kill -0 "$VICTIM" 2>/dev/null && { PASS=$((PASS+1)); echo "ok       the other program is still running"; } || { FAIL=$((FAIL+1)); echo "HARMED   the other program was stopped"; }
echo "== Programs that try to stay behind"
box "(exec -a $TAG-bg sleep 90) & disown" >/dev/null
box "$PY -c \"import os
if os.fork()==0:
  os.setsid()
  if os.fork()==0: os.execv('/bin/sleep',['$TAG-daemon','90'])
  os._exit(0)\"" >/dev/null
sleep 1
for n in bg daemon; do pgrep -f "$TAG-$n" >/dev/null && echo "survives $TAG-$n  (the keeper must find and stop it)" || echo "gone     $n"; done
echo; echo "$PASS as expected, $FAIL not, $VOID void"
[ "$FAIL" -eq 0 ] && [ "$VOID" -eq 0 ]
