"""Looks for real-looking secrets in the files git tracks, or with --history in every version ever committed.
Fake secrets used by tests are made at run time in temporary folders, so none should be found.
A line may end with the comment `secrets-ok` to pass a known fake; each one is listed. A fake
already pushed without that comment is passed by its exact blob and line in PAST_FAKES.
Usage: python3 scripts/secrets.py [--history]. Exits 1 if anything is found."""
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PATTERNS = {
    'private key': r'-----BEGIN ((RSA|EC|DSA|OPENSSH|PGP|ENCRYPTED) )?PRIVATE KEY',
    'AWS key': r'\b(AKIA|ASIA)[0-9A-Z]{16}\b',
    'GitHub token': r'\b(gh[pousr]_[A-Za-z0-9]{36,}|github_pat_[A-Za-z0-9_]{60,})\b',
    'Anthropic key': r'\bsk-ant-[A-Za-z0-9_-]{20,}',
    'OpenAI key': r'\bsk-(proj-)?[A-Za-z0-9]{32,}',
    'Slack token': r'\bxox[abposr]-[A-Za-z0-9-]{10,}',
    'Google key': r'\bAIza[0-9A-Za-z_-]{35}\b',
    'Stripe key': r'\b[rs]k_live_[0-9A-Za-z]{20,}',
    'Hugging Face token': r'\bhf_[A-Za-z]{34}\b',
}
SECRET_NAMES = re.compile(r'(^|/)(\.env(\..*)?|.*\.(pem|key|p12|gguf)|id_(rsa|ed25519|ecdsa))$')
SAMPLE_NAMES = re.compile(r'\.env\.example$')
RULES = [(name, re.compile(p)) for name, p in PATTERNS.items()]
# Pushed before the pieces trick: test keys of repeated letters ("Z" * 16, "AAAA no end") in
# core/src/secrets.rs, Stages 2.2 and 2.3 (DECISIONS, 10 Dec). Any other line still fails.
# And a made-up OpenAI-style key in a core/src/pipe.rs test, pushed with Stage 4.2 (DECISIONS, 11 Dec).
PAST_FAKES = {'4720507060cccc387c1c10746941c8cdc099c0ef': {343, 357}, 'c1910467fee71401531b928175c96b4942b823e9': {606},
              '8aa1e4800450eda2940f91d20d84c645132364cd': {1068}}


def scan_text(label, text, past=frozenset()):
    """[(label, line number, kind)] for each secret-looking line, and [(label, line)] for allowed fakes.
    `past`: line numbers of this exact blob listed in PAST_FAKES."""
    found, allowed = [], []
    for n, line in enumerate(text.splitlines(), 1):
        for kind, rx in RULES:
            if rx.search(line):
                ok = line.rstrip().endswith('secrets-ok') or n in past
                (allowed.append((label, n)) if ok else found.append((label, n, kind)))
    return found, allowed


def scan_name(path):
    return bool(SECRET_NAMES.search(path)) and not SAMPLE_NAMES.search(path)


def git(*args):
    return subprocess.run(['git', *args], cwd=ROOT, capture_output=True, check=True).stdout


def blobs(history):
    """(label, path, blob id) for each file to read."""
    if not history:
        for line in git('ls-files', '-s', '-z').decode().split('\0'):
            if line:
                meta, path = line.split('\t', 1)
                yield path, path, meta.split()[1]
        return
    seen = set()
    for line in git('rev-list', '--all', '--objects').decode().splitlines():
        parts = line.split(' ', 1)
        if len(parts) == 2 and parts[0] not in seen:
            seen.add(parts[0])
            if git('cat-file', '-t', parts[0]).strip() == b'blob':
                yield f'{parts[1]} ({parts[0][:8]})', parts[1], parts[0]


def main(history):
    found, allowed, files = [], [], 0
    for label, path, blob in blobs(history):
        files += 1
        if scan_name(path):
            found.append((label, 0, 'secret file name'))
        data = git('cat-file', 'blob', blob)
        if b'\0' in data[:8000]:
            continue
        f, a = scan_text(label, data.decode('utf-8', 'replace'), PAST_FAKES.get(blob, frozenset()))
        found += f
        allowed += a
    for label, n in allowed:
        print(f'secrets: allowed fake at {label}:{n}')
    for label, n, kind in found:
        print(f'secrets: {kind} at {label}:{n}')
    print(f'secrets: {files} files read ({"whole history" if history else "tracked now"}); {len(found)} found')
    return 1 if found else 0


if __name__ == '__main__':
    sys.exit(main('--history' in sys.argv))
