#!/bin/bash
# Localsmith Stage 0.1, probe 2: which PART of the first probe's fix stops a command reading another program's environment,
# without breaking normal work? Uses one fake secret in its own sleeping program.
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(mktemp -d /private/tmp/localsmith-s0.XXXXXX)" || exit 1
case "$ROOT" in /private/tmp/localsmith-s0.??????) ;; *) exit 1 ;; esac
PROJECT="$ROOT/project"; WORK="$ROOT/work"; FAKEHOME="$ROOT/home"; TAG="localsmith-canary-$$"; ERR="$ROOT/err"
DEV="$(xcode-select -p)"; PY=/opt/homebrew/bin/python3; NODE="$(ls -d "$HOME"/.nvm/versions/node/* 2>/dev/null | tail -1)"; VICTIM=""
cleanup() { [ -n "$VICTIM" ] && kill -9 "$VICTIM" 2>/dev/null; rm -rf "$ROOT"; }
trap cleanup EXIT
mkdir -p "$PROJECT/src" "$WORK" "$FAKEHOME"; cd "$PROJECT" || exit 1
printf 'test:\n\t@echo ok\n' > Makefile; echo '{"name":"t","scripts":{"test":"node -e 0"}}' > package.json
printf '[package]\nname = "t"\nversion = "0.1.0"\nedition = "2021"\n' > Cargo.toml; echo 'fn main(){println!("{}", std::thread::available_parallelism().unwrap());}' > src/main.rs
echo 'import Foundation; print(ProcessInfo.processInfo.activeProcessorCount)' > one.swift
cat > args.py <<'PYEOF'
import ctypes, sys
l = ctypes.CDLL(None); m = (ctypes.c_int * 3)(1, int(sys.argv[2]), int(sys.argv[1])); n = ctypes.c_size_t(262144); b = ctypes.create_string_buffer(262144)
if l.sysctl(m, 3, b, ctypes.byref(n), None, 0) != 0: sys.exit('refused')
sys.stdout.buffer.write(b.raw[:n.value].replace(b'\0', b'\n'))
PYEOF
env LSM_SECRET="$TAG" $PY -c 'import time; time.sleep(120)' & VICTIM=$!; sleep 0.5
$PY args.py "$VICTIM" 49 | grep -q "$TAG" || { echo "SETUP FAILED"; exit 2; }

OLD='(deny sysctl-read (sysctl-name-prefix "kern.procargs"))'; NEW='(deny process-info*) (allow process-info* (target self))'
D5="$HERE/profile.sb"; D4="$HERE/../results/probe1/profile.sb"
grep -q '^(deny process-info\*)$' "$D5" && grep -qF "$OLD" "$D4" || { echo "the rules aren't the ones this probe expects"; exit 2; }
cp "$D5" "$ROOT/0.sb"
awk -v r="$OLD" '/^\(deny process-info\*\)$/{print r} {print}' "$D5"                        > "$ROOT/1.sb"
{ grep -v 'process-info\*' "$D5"; printf '\n%s\n' "$NEW"; }                                  > "$ROOT/2.sb"
{ cat "$D4"; printf '\n%s\n' "$NEW"; }                                                       > "$ROOT/3.sb"
for V in 0 1 2 3; do echo "version $V: old rule $(grep -cF "$OLD" "$ROOT/$V.sb"), new rule on line $(grep -n 'deny process-info' "$ROOT/$V.sb" | cut -d: -f1) of $(wc -l < "$ROOT/$V.sb")"; done
NAMES=("draft 5 as it is" "old rule put back, new rule near the top" "new rule at the end, without the old one" "exactly as the first probe")

box() { ( cd "$PROJECT" && env -i PATH="$DEV/usr/bin:$DEV/Toolchains/XcodeDefault.xctoolchain/usr/bin:$NODE/bin:/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin" \
  DEVELOPER_DIR="$DEV" SDKROOT="$DEV/Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk" HOME="$FAKEHOME" TMPDIR="$WORK" CARGO_HOME="$WORK/cargo" LANG=en_US.UTF-8 TERM=dumb CI=1 \
  perl -e 'alarm 60; exec @ARGV' sandbox-exec -D PROJECT="$PROJECT" -D WORK="$WORK" -D FAKEHOME="$FAKEHOME" -D NODE="$NODE" -f "$ROOT/$V.sb" /bin/bash -c "$1" </dev/null 2>"$ERR" ); }
w() { if box "$2" >/dev/null; then printf ' %s:yes' "$1"; else printf ' %s:NO(%s)' "$1" "$(grep -v '^$' "$ERR" | tail -1 | sed "s#$ROOT##g" | cut -c1-60)"; fi; }
for V in 0 1 2 3; do
  printf '%s. %s\n   ' "$V" "${NAMES[$V]}"
  if ! box true; then echo "the rules don't load: $(tail -1 "$ERR" | cut -c1-90)"; continue; fi
  box "$PY -c 'print(1)'" >/dev/null || { echo "python doesn't start, so the leak can't be judged"; continue; }
  for q in 49 49 49 38 38 38; do
    if box "$PY args.py $VICTIM $q" | grep -q "$TAG"; then printf ' question%s:LEAKED' "$q"; else printf ' question%s:blocked(%s)' "$q" "$(tail -1 "$ERR" | cut -c1-30)"; fi
  done
  rm -rf target one
  w make 'make test'; w node 'node -e "require(\"os\").cpus().length||process.exit(1)"'; w npm 'npm test --silent'
  w threads "$PY -c 'import os,multiprocessing as m; assert (os.cpu_count() or 0) > 1; m.Queue()'"; w git 'git --version'
  w cargo 'cargo build --offline -q && ./target/debug/t'; w swift "swiftc -module-cache-path $WORK/mc one.swift -o one && ./one"; echo
done
