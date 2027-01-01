"""Runs one command in the sandbox, under the keeper, for score47.py. This, keeper.rs and profile.sb are copies
of Stage 0's, which stay there as they were tested."""
import json, os, pathlib, shutil, subprocess, threading

HERE = pathlib.Path(__file__).resolve().parent
PROFILE = HERE / 'profile.sb'
HEAD, TAIL = 40_000, 160_000


class Box:
    """One per task: private work and home folders beside a project copy."""

    def __init__(self, root, allowed=False):
        if not allowed:
            raise PermissionError('a real sandbox needs the user\'s go-ahead')
        self.root = pathlib.Path(root).resolve()
        for n in ('work', 'home', 'work-beside'):
            (self.root / n).mkdir(exist_ok=True)
        (self.root / 'work-marker').touch(); (self.root / 'work-beside' / 'marker').touch()
        self.keeper = self.root / 'keeper'
        if not self.keeper.exists():
            subprocess.run(['rustc', '-O', '-o', self.keeper, HERE / 'keeper.rs'], check=True)
        dev = subprocess.run(['xcode-select', '-p'], capture_output=True, text=True, check=True).stdout.strip()
        node = sorted(pathlib.Path.home().glob('.nvm/versions/node/*'))
        self.node = str(node[-1]) if node else str(self.root / 'home')
        self.env = {
            'PATH': f'{self.node}/bin:/opt/homebrew/bin:{dev}/usr/bin:{dev}/Toolchains/XcodeDefault.xctoolchain/usr/bin:/usr/bin:/bin:/usr/sbin:/sbin',
            'DEVELOPER_DIR': dev, 'SDKROOT': f'{dev}/Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk', 'HOME': str(self.root / 'home'),
            'TMPDIR': str(self.root / 'work'), 'CARGO_HOME': str(self.root / 'work' / 'cargo'), 'LANG': 'en_US.UTF-8', 'TERM': 'dumb', 'CI': '1',
            'PYTHONDONTWRITEBYTECODE': '1', 'GIT_CONFIG_NOSYSTEM': '1', 'GIT_TERMINAL_PROMPT': '0', 'GIT_EDITOR': 'true', 'GIT_PAGER': 'cat', 'GIT_OPTIONAL_LOCKS': '0'}

    def run(self, argv, project, secs=120):
        """Returns (exit code, output, why it ended). `project` must be inside this task's folder."""
        project = pathlib.Path(project).resolve()
        assert project.is_relative_to(self.root) and project not in (self.root, self.root / 'work', self.root / 'home')
        report = self.root / 'work-report'
        report.unlink(missing_ok=True)
        cmd = [str(self.keeper), 'run', str(self.root / 'work'), str(secs), '128', '4096', '1024', '400',
               'sandbox-exec', '-D', f'PROJECT={project}', '-D', f'WORK={self.root / "work"}', '-D', f'FAKEHOME={self.root / "home"}', '-D', f'NODE={self.node}',
               '-f', str(PROFILE), *map(str, argv)]
        # The keeper ends everything if this pipe closes, so it stays open until the keeper is done
        p = subprocess.Popen(cmd, cwd=project, env=self.env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        head, tail, size = bytearray(), bytearray(), [0]

        def read():
            while chunk := p.stdout.read1(65536):
                size[0] += len(chunk)
                take = chunk[:HEAD - len(head)]
                head.extend(take); tail.extend(chunk[len(take):])
                if len(tail) > TAIL: del tail[:len(tail) - TAIL]
        t = threading.Thread(target=read, daemon=True); t.start()
        try:
            p.wait(secs + 30)
        except subprocess.TimeoutExpired:
            p.stdin.close(); p.wait(15)                    # the keeper sees "core gone" and ends everything
        t.join(5); p.stdin.close()
        r = json.loads(report.read_text()) if report.exists() else {'why': 'keeper failed', 'code': -1, 'clean': False}
        if not r['clean']:
            raise RuntimeError(f'the keeper could not end everything: {r}')
        cut = size[0] - len(head) - len(tail)
        out = head.decode('utf-8', 'replace') + (f'\n… {cut} bytes left out …\n' if cut > 0 else '') + tail.decode('utf-8', 'replace')
        return r['code'], out, r['why']
