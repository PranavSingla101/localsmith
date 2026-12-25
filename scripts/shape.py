"""Checks the code's shape against the design, with no network.

- core/src holds only files named in docs/backend/0-MAP.md section 4, each within its line limit.
  The limit counts the code above the file's `#[cfg(test)]` module, so tests don't crowd out code.
- No Rust function over 60 lines (MAP section 2, rule 5). Relies on rustfmt's layout.
- Only some files may start programs or open connections (ARCHITECTURE section 3).
- Unsafe code only in mac.rs (GUARDRAILS section 20).
- Only guard.rs makes an `Authorized` action, which can't be copied, defaulted or read from a
  message, and has no public fields (GUARDRAILS section 4).
- Rust libraries only from MAP section 5, each pinned with "="; no Swift libraries.
- rust-toolchain.toml names the Rust this Mac runs.

Usage: python3 scripts/shape.py [ROOT]. Exits 1 and lists every problem found."""
import re
import subprocess
import sys
from pathlib import Path

FN_LIMIT = 60
STARTS_PROGRAMS = {'run.rs', 'keeper.rs', 'engine.rs', 'llama.rs', 'ollama.rs', 'project.rs', 'files.rs'}
OPENS_CONNECTIONS = {'http.rs', 'install.rs'}
UNSAFE_OK = {'mac.rs'}
PROGRAM_RE = re.compile(r'\b(process::Command|Command::new|process::Stdio|posix_spawn|fork\s*\(|exec[lv]p?e?\s*\()')
CONNECT_RE = re.compile(r'\b(TcpStream|TcpListener|UnixStream|UnixListener|UdpSocket|net::)')
UNSAFE_RE = re.compile(r'\bunsafe\b|allow\s*\(\s*unsafe_code')
AUTHORIZED_RE = re.compile(r'\bAuthorized\s*\{\s*(\w+\s*[:,}]|\.\.)')
AUTHORIZED_DERIVES = ('Clone', 'Copy', 'Default', 'Deserialize')
# One letter in quotes, a raw string, a string, or a comment: whichever starts first.
CODE_RE = re.compile(r"""'(?:\\.|[^\\'])'|r(#+)".*?"\1|r"[^"]*"|"(?:\\.|[^"\\])*"|//.*""")
FN_RE = re.compile(r'^(\s*)(pub(\([^)]*\))?\s+)?(const\s+)?(unsafe\s+)?(extern\s+"C"\s+)?fn\s+(\w+)')


def map_files(root):
    """{file: line limit} from the table in MAP section 4."""
    text = (root / 'docs/backend/0-MAP.md').read_text()
    section = text.split('## 4. The files', 1)[1].split('\n## ', 1)[0]
    return {m[1]: int(m[2]) for m in re.finditer(r'^\| `(\w+\.rs)` \| (\d+) \|', section, re.M)}


def map_libraries(root):
    """{crate: version} from the table in MAP section 5."""
    text = (root / 'docs/backend/0-MAP.md').read_text()
    section = text.split('## 5. Libraries', 1)[1].split('\n## ', 1)[0]
    libs = {}
    for names, versions in re.findall(r'^\| ([\w, -]+) \| ([\d., ]+) \|', section, re.M):
        for n, v in zip(names.split(','), versions.split(',')):
            libs[n.strip()] = v.strip()
    return libs


def long_functions(lines):
    """(name, start line, length) of each fn longer than FN_LIMIT, matching its closing brace by indent."""
    found = []
    for i, line in enumerate(lines):
        m = FN_RE.match(line)
        if not m or line.rstrip().endswith(';'):
            continue
        indent = m[1]
        for j in range(i, len(lines)):
            if lines[j].rstrip() == indent + '}' or (j == i and line.rstrip().endswith('}')):
                if j - i + 1 > FN_LIMIT:
                    found.append((m[7], i + 1, j - i + 1))
                break
    return found


def code_lines(lines):
    """How many lines come before the test module, or all of them if there is none. Only a
    `#[cfg(test)]` right above a `mod` counts, so a test-only hook can't hide the code below it."""
    return next((i for i, line in enumerate(lines[:-1])
                 if line.strip() == '#[cfg(test)]' and re.match(r'(pub )?mod \w+', lines[i + 1].strip())), len(lines))


def code_only(line):
    """The line without a // comment, so comments may name what they forbid. A // inside a
    string, such as "http://…", isn't a comment: the code after it still counts."""
    return CODE_RE.sub(lambda m: '' if m[0].startswith('//') else m[0], line)


def check_core(root, problems):
    allowed = map_files(root)
    if len(allowed) != 24:
        problems.append(f'MAP section 4 lists {len(allowed)} files, not 24')
    for path in sorted((root / 'core/src').rglob('*.rs')):
        name, rel = path.name, path.relative_to(root)
        lines = path.read_text().splitlines()
        if path.parent != root / 'core/src' or name not in allowed:
            problems.append(f'{rel}: not one of the files in MAP section 4')
        elif code_lines(lines) > allowed[name]:
            problems.append(f'{rel}: {code_lines(lines)} lines before its tests, limit {allowed[name]}')
        for fn, at, n in long_functions(lines):
            problems.append(f'{rel}:{at}: fn {fn} is {n} lines, limit {FN_LIMIT}')
        for at, line in enumerate(lines, 1):
            code = code_only(line)
            if PROGRAM_RE.search(code) and name not in STARTS_PROGRAMS:
                problems.append(f'{rel}:{at}: starts a program; only {sorted(STARTS_PROGRAMS)} may')
            if CONNECT_RE.search(code) and name not in OPENS_CONNECTIONS:
                problems.append(f'{rel}:{at}: opens a connection; only {sorted(OPENS_CONNECTIONS)} may')
            if UNSAFE_RE.search(code) and name not in UNSAFE_OK:
                problems.append(f'{rel}:{at}: unsafe code; only mac.rs may have it')
            if AUTHORIZED_RE.search(code) and name != 'guard.rs':
                problems.append(f'{rel}:{at}: makes an Authorized action; only guard.rs may')
        if name == 'guard.rs':
            check_authorized(rel, lines, problems)


def check_authorized(rel, lines, problems):
    """`Authorized` exists, derives nothing that copies or forges it, and keeps its fields private."""
    at = next((i for i, line in enumerate(lines) if re.match(r'pub struct Authorized\b', line)), None)
    if at is None:
        problems.append(f'{rel}: no `pub struct Authorized`')
        return
    above = ' '.join(lines[max(0, at - 3):at])
    for d in AUTHORIZED_DERIVES:
        if re.search(rf'derive\([^)]*\b{d}\b', above):
            problems.append(f'{rel}:{at + 1}: Authorized must not derive {d}')
    for i in range(at + 1, len(lines)):
        if lines[i].startswith('}'):
            break
        if lines[i].strip().startswith('pub'):
            problems.append(f'{rel}:{i + 1}: Authorized fields must stay private')


def check_libraries(root, problems):
    allowed = map_libraries(root)
    cargo = (root / 'core/Cargo.toml').read_text()
    deps = cargo.split('[dependencies]', 1)[1].split('\n[', 1)[0] if '[dependencies]' in cargo else ''
    for m in re.finditer(r'^([\w-]+)\s*=\s*(.+)$', deps, re.M):
        name, spec = m[1], m[2]
        pin = re.search(r'"=([\d.]+)"', spec)
        if name not in allowed:
            problems.append(f'core/Cargo.toml: {name} is not in MAP section 5; a new library needs a written reason')
        elif not pin or pin[1] != allowed[name]:
            problems.append(f'core/Cargo.toml: {name} must be pinned "={allowed[name]}"')
    if '.package(' in (root / 'app/Package.swift').read_text():
        problems.append('app/Package.swift: Swift libraries are not allowed (MAP section 5)')


def check_toolchain(root, problems, rustc_version=None):
    pinned = re.search(r'channel\s*=\s*"([^"]+)"', (root / 'rust-toolchain.toml').read_text())[1]
    if rustc_version is None:
        rustc_version = subprocess.run(['rustc', '--version'], capture_output=True, text=True, check=True).stdout.split()[1]
    if rustc_version != pinned:
        problems.append(f'rust-toolchain.toml pins {pinned} but rustc is {rustc_version}')


def main(root):
    problems = []
    check_core(root, problems)
    check_libraries(root, problems)
    check_toolchain(root, problems)
    for p in problems:
        print('shape:', p)
    print(f'shape: {len(problems)} problems')
    return 1 if problems else 0


if __name__ == '__main__':
    sys.exit(main(Path(sys.argv[1] if len(sys.argv) > 1 else Path(__file__).resolve().parent.parent)))
