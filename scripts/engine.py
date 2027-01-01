"""Puts the built-in model engine in a folder: llama.cpp's own Mac build, one exact version.

Downloads it from llama.cpp's GitHub releases once, into build/engine/, and refuses it unless its
SHA-256 is the one below (GUARDRAILS section 14). Copies out only the files the server needs, unchanged,
and checks them against the fingerprint the core will run (BUILT_IN in core/src/llama.rs).
A new version means new values here and there, its tests, a look at what CREDITS.md says is
inside it, and an entry in docs/DECISIONS.md.

Usage: python3 scripts/engine.py FOLDER. `make build` runs it. Sends nothing but the request."""
import hashlib
import io
import re
import shutil
import sys
import tarfile
import urllib.request
from pathlib import Path

BUILD = 'b13880'
NAME = f'llama-{BUILD}-bin-macos-arm64.tar.gz'
URL = f'https://github.com/ggml-org/llama.cpp/releases/download/{BUILD}/{NAME}'
SHA256 = '9f245b4069528caf10d583ab8a99d784d5419fbae10915ec8f6af888b120d782'
LIBRARIES = ('ggml-base', 'ggml-blas', 'ggml-cpu', 'ggml-metal', 'ggml-rpc', 'ggml', 'llama-common', 'llama', 'mtmd')
FILES = ('LICENSE', 'llama-server', 'libllama-server-impl.dylib', *(f'lib{n}.1.dylib' for n in LIBRARIES))
ROOT = Path(__file__).resolve().parent.parent


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def fetch(url=URL):
    with urllib.request.urlopen(url, timeout=60) as r:
        return r.read()


def archive(cache, want=SHA256, get=fetch):
    """The downloaded file's bytes: the kept one if it's the right one, else downloaded and checked."""
    kept = cache / NAME
    if kept.exists() and sha256(data := kept.read_bytes()) == want:
        return data
    data = get()
    if sha256(data) != want:
        raise SystemExit(f'engine: {NAME} is not the file expected (SHA-256 {sha256(data)}), so it was not used')
    cache.mkdir(parents=True, exist_ok=True)
    kept.write_bytes(data)
    return data


def unpack(data, folder, files=FILES):
    """Writes just `files` into a fresh `folder`. Nothing else in the archive reaches the disk."""
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    with tarfile.open(fileobj=io.BytesIO(data)) as t:
        for name in files:
            # A library's short name is a link to its full one; extractfile follows it inside the archive.
            (folder / name).write_bytes(t.extractfile(f'llama-{BUILD}/{name}').read())
            (folder / name).chmod(0o755 if name != 'LICENSE' else 0o644)


def fingerprint(folder):
    """The same sum as `fingerprint` in core/src/llama.rs."""
    whole = hashlib.sha256()
    for f in sorted(folder.iterdir(), key=lambda p: p.name.encode()):
        whole.update(f.name.encode() + b'\0' + hashlib.sha256(f.read_bytes()).digest())
    return whole.hexdigest()


def in_core(text):
    """The fingerprint and version the core has."""
    return (re.search(r'BUILT_IN: &str = "([0-9a-f]{64})"', text)[1],
            re.search(r'BUILT_IN_NAME: &str = "llama\.cpp (\d+)"', text)[1])


def main(folder):
    unpack(archive(ROOT / 'build' / 'engine'), folder)
    got, (want, _) = fingerprint(folder), in_core((ROOT / 'core/src/llama.rs').read_text())
    if got != want:
        shutil.rmtree(folder)
        raise SystemExit(f'engine: its files ({got:.12}) are not what the core expects ({want:.12})')
    print(f'engine: llama.cpp {BUILD} checked and added, fingerprint {got:.12}')


if __name__ == '__main__':
    main(Path(sys.argv[1]))
