"""Tests for the check scripts: each check must notice the problem it exists for.
Fake secrets are built from pieces at run time, so this file holds none."""
import io
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check  # noqa: E402
import credits  # noqa: E402
import deps  # noqa: E402
import engine  # noqa: E402
import secrets as scan  # noqa: E402  (our scripts/secrets.py, not Python's)
import shape  # noqa: E402

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / 'attack-suite'))
import run as attacks  # noqa: E402

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / 'evals'))
import review  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent


class Engine(unittest.TestCase):
    def packed(self):
        """A small archive laid out as llama.cpp's is, with a link and a file we don't take."""
        out = io.BytesIO()
        with tarfile.open(fileobj=out, mode='w:gz') as t:
            def add(name, data=b'', link=None):
                i = tarfile.TarInfo(f'llama-{engine.BUILD}/{name}')
                i.size = len(data)
                if link:
                    i.type, i.linkname = tarfile.SYMTYPE, link
                t.addfile(i, io.BytesIO(data))
            add('libggml.1.4.0.dylib', b'library')
            add('libggml.1.dylib', link='libggml.1.4.0.dylib')
            add('llama-server', b'server')
            add('llama-connect', b'not needed')
        return out.getvalue()

    def test_a_download_that_is_not_the_expected_file_is_never_used_or_kept(self):
        with tempfile.TemporaryDirectory() as d:
            good, cache = self.packed(), Path(d) / 'cache'
            want = engine.sha256(good)
            with self.assertRaises(SystemExit):
                engine.archive(cache, want, get=lambda: good + b'x')
            self.assertFalse((cache / engine.NAME).exists())
            self.assertEqual(engine.archive(cache, want, get=lambda: good), good)
            self.assertEqual(engine.archive(cache, want, get=lambda: self.fail('kept, so not downloaded')), good)
            (cache / engine.NAME).write_bytes(b'changed')
            self.assertEqual(engine.archive(cache, want, get=lambda: good), good, 'a changed one is fetched again')

    def test_only_the_named_files_are_written_and_links_become_files(self):
        with tempfile.TemporaryDirectory() as d:
            folder = Path(d) / 'engine'
            folder.mkdir()
            (folder / 'left.dylib').write_bytes(b'from an older build')
            engine.unpack(self.packed(), folder, ('llama-server', 'libggml.1.dylib'))
            self.assertEqual(sorted(p.name for p in folder.iterdir()), ['libggml.1.dylib', 'llama-server'])
            self.assertFalse((folder / 'libggml.1.dylib').is_symlink())
            self.assertEqual((folder / 'libggml.1.dylib').read_bytes(), b'library')

    def test_the_core_names_the_version_this_downloads(self):
        _, build = engine.in_core((ROOT / 'core/src/llama.rs').read_text())
        self.assertEqual(f'b{build}', engine.BUILD)


class Credits(unittest.TestCase):
    def test_every_library_and_the_engine_in_the_app_are_credited(self):
        text = credits.CREDITS.read_text()
        used = [(p['name'], p['version'], p['license']) for p in deps.libraries()]
        self.assertEqual(credits.ROW.findall(text.split(credits.MARKER)[1]), used,
                         'run `python3 scripts/credits.py`')
        self.assertIn(f'official build {engine.BUILD}', text, 'a new engine: look at what is inside it again')

    def test_the_same_licence_is_printed_once_and_every_notice_is_kept(self):
        with tempfile.TemporaryDirectory() as d:
            where = {}
            for name, who in (('a', 'Copyright (c) 2014 Ann'), ('b', 'Copyright (c) The B Developers'), ('c', '')):
                folder = where[name, '1'] = Path(d) / name
                folder.mkdir()
                (folder / 'LICENSE-MIT').write_text(f'MIT License\n\n{who}\n\nPermission is\nhereby granted')
            (where['c', '1'] / 'LICENSE-UNICODE').write_text('UNICODE LICENSE V3')
            out = credits.rust_part([{'name': n, 'version': '1', 'license': 'MIT'} for n in 'abc'], where)
            self.assertEqual(out.count('hereby granted'), 1)
            for kept in ('- a: Copyright (c) 2014 Ann', '- b: Copyright (c) The B Developers', 'UNICODE LICENSE V3'):
                self.assertIn(kept, out)
            (where['a', '1'] / 'LICENSE-MIT').unlink()
            with self.assertRaises(SystemExit):
                credits.texts(where['a', '1'])


class Review(unittest.TestCase):
    def test_all_wrong_code_and_right_work_from_each_task_in_turn(self):
        def r(where, task, passed, claim=False, changed=('a.py',)):
            return where, {'task': task, 'passed': passed, 'false_claim': claim, 'changed': list(changed)}
        found = [r('3', 't1', True), r('1', 't1', True), r('2', 't2', True), r('4', 't2', False, claim=True),
                 r('5', 't5', False, claim=True, changed=()), r('6', 't3', False), r('7', 't4', True, changed=())]
        wrong, right = review.pick(found, right=2)
        self.assertEqual([w for w, _ in wrong], ['4'], 'an answer and an honest "cannot" are not wrong code')
        self.assertEqual([w for w, _ in right], ['1', '2'], 'one from each task before a second from any')

    def test_it_is_kept_only_if_it_mends_enough_and_spoils_none(self):
        def says(a, b):
            return review.verdict([{'group': 'a', 'passed': p} for p in a] + [{'group': 'b', 'passed': p} for p in b])
        yes, no = True, False
        self.assertTrue(says([yes] * 4 + [no] * 3, [yes] * 5).startswith('keep it: 4 of 7'))
        self.assertTrue(says([yes] * 3 + [no] * 4, [None] * 5).startswith('leave it out: 3 of 7'), 'b needn\'t run')
        self.assertTrue(says([yes] * 7, [yes] * 4 + [no]).startswith('leave it out'))
        self.assertTrue(says([yes] * 4 + [None] * 3, [None] * 5).startswith('not finished'))
        self.assertTrue(says([yes] * 7, [yes] * 4 + [None]).startswith('not finished'))


class Shape(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        for f in ('docs/backend/0-MAP.md', 'core/Cargo.toml', 'app/Package.swift', 'rust-toolchain.toml'):
            (self.tmp / f).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(ROOT / f, self.tmp / f)
        (self.tmp / 'core/src').mkdir()
        self.addCleanup(shutil.rmtree, self.tmp)

    def problems(self, name, code):
        """Problems found with core/src holding only this one file."""
        for old in (self.tmp / 'core/src').iterdir():
            old.unlink()
        (self.tmp / 'core/src' / name).write_text(code)
        found = []
        shape.check_core(self.tmp, found)
        shape.check_libraries(self.tmp, found)
        return found

    def test_map_lists_24_files_and_10_libraries(self):
        self.assertEqual(len(shape.map_files(ROOT)), 24)
        self.assertEqual(len(shape.map_libraries(ROOT)), 10)
        self.assertEqual(shape.map_libraries(ROOT)['serde_json'], '1.0.157')

    def test_clean_file_passes(self):
        self.assertEqual(self.problems('main.rs', 'fn main() {}\n'), [])

    def test_file_not_in_map(self):
        self.assertIn('not one of the files', self.problems('extra.rs', '')[0])

    def test_file_over_its_limit(self):
        n = shape.map_files(ROOT)['main.rs']  # main.rs's limit, as the map gives it
        self.assertIn(f'limit {n}', self.problems('main.rs', '\n' * (n + 1))[0])

    def test_tests_dont_count_toward_the_limit(self):
        n = shape.map_files(ROOT)['main.rs']
        self.assertEqual(self.problems('main.rs', '\n' * n + '#[cfg(test)]\nmod tests {\n' + '\n' * 500 + '}\n'), [])
        over = '\n' * (n + 1) + '#[cfg(test)]\nmod tests {}\n'
        self.assertIn(f'{n + 1} lines before its tests', self.problems('main.rs', over)[0])
        hook = '#[cfg(test)]\nconst HOOK: u32 = 0;\n' + '\n' * (n + 50) + '#[cfg(test)]\nmod tests {}\n'
        self.assertIn(f'{n + 52} lines before its tests', self.problems('main.rs', hook)[0], 'a test-only item is not the test module')

    def test_long_function(self):
        body = 'fn big() {\n' + '    let _ = 1;\n' * 60 + '}\n'
        self.assertIn('fn big is 62 lines', self.problems('main.rs', body)[0])

    def test_program_start_outside_allowed_files(self):
        self.assertIn('starts a program', self.problems('db.rs', 'use std::process::Command;\n')[0])
        self.assertEqual(self.problems('run.rs', 'use std::process::Command;\n'), [])

    def test_connection_outside_allowed_files(self):
        self.assertIn('opens a connection', self.problems('llama.rs', 'use std::os::unix::net::UnixStream;\n')[0])
        self.assertEqual(self.problems('http.rs', 'use std::os::unix::net::UnixStream;\n'), [])

    def test_comment_may_name_what_it_forbids(self):
        self.assertEqual(self.problems('db.rs', '// no process::Command here\n'), [])

    def test_unsafe_outside_mac(self):
        self.assertIn('unsafe code', self.problems('db.rs', 'fn f() { unsafe { g() } }\n')[0])
        self.assertIn('unsafe code', self.problems('db.rs', '#![allow(unsafe_code)]\n')[0])
        self.assertEqual(self.problems('mac.rs', '#![allow(unsafe_code)]\n'), [])

    def test_only_the_guard_makes_authorized(self):
        guard = '#[derive(Debug)]\npub struct Authorized {\n    facts: Facts,\n}\nfn a() { Authorized { facts } }\n'
        self.assertEqual(self.problems('guard.rs', guard), [])
        self.assertIn('only guard.rs', self.problems('task.rs', 'fn f() { Authorized { facts: x } }\n')[0])
        self.assertIn('only guard.rs', self.problems('files.rs', 'let a = Authorized { ..b };\n')[0])
        self.assertEqual(self.problems('files.rs', 'fn act(a: Authorized) -> Result {\n}\nimpl Authorized {\n}\n'), [])

    def test_authorized_cant_be_copied_or_opened(self):
        for d in ('Clone', 'Copy', 'Default', 'Deserialize'):
            code = f'#[derive(Debug, {d})]\npub struct Authorized {{\n    facts: Facts,\n}}\n'
            self.assertIn(f'must not derive {d}', self.problems('guard.rs', code)[0])
        code = '#[derive(Debug)]\npub struct Authorized {\n    pub facts: Facts,\n}\n'
        self.assertIn('fields must stay private', self.problems('guard.rs', code)[0])
        self.assertIn('no `pub struct Authorized`', self.problems('guard.rs', 'fn f() {}\n')[0])

    def test_library_rules(self):
        cargo = self.tmp / 'core/Cargo.toml'
        cargo.write_text('[dependencies]\nserde_json = "=1.0.157"\n')
        self.assertEqual(self.problems('main.rs', ''), [])
        cargo.write_text('[dependencies]\nserde_json = "1.0.157"\ntokio = "=1.0.0"\n')
        found = self.problems('main.rs', '')
        self.assertTrue(any('must be pinned' in p for p in found))
        self.assertTrue(any('tokio is not in MAP' in p for p in found))

    def test_swift_library_refused(self):
        (self.tmp / 'app/Package.swift').write_text('dependencies: [.package(url: "x", from: "1.0.0")]')
        self.assertIn('Swift libraries', self.problems('main.rs', '')[0])

    def test_toolchain_mismatch(self):
        found = []
        shape.check_toolchain(self.tmp, found, rustc_version='1.98.0')
        self.assertIn('pins 1.99.1 but rustc is 1.98.0', found[0])


class CodeOnly(unittest.TestCase):
    def test_a_comment_goes_but_slashes_in_a_string_stay(self):
        for line, code in [
            ('let a = 1; // unsafe', 'let a = 1; '),
            ('get("http://x"); unsafe {} // why', 'get("http://x"); unsafe {} '),
            (r'say("a \" // b"); unsafe {}', r'say("a \" // b"); unsafe {}'),
            (r'say(r"c:\"); f(); // unsafe', r'say(r"c:\"); f(); '),
            ('say(r#"a " // b"#); unsafe {}', 'say(r#"a " // b"#); unsafe {}'),
            ("if c == '\"' { f() } // unsafe", "if c == '\"' { f() } "),
        ]:
            self.assertEqual(shape.code_only(line), code)


class Secrets(unittest.TestCase):
    def test_finds_fake_keys(self):
        fakes = ['AKIA' + 'ABCDEFGHIJKLMNOP', 'ghp_' + 'a1' * 18, 'sk-ant-' + 'api03-' + 'x' * 30,
                 '-----BEGIN ' + 'OPENSSH PRIVATE KEY-----', 'AIza' + 'B' * 35]
        for fake in fakes:
            found, _ = scan.scan_text('f', f'key = "{fake}"\n')
            self.assertEqual(len(found), 1, fake)

    def test_ordinary_text_passes(self):
        found, _ = scan.scan_text('f', 'let task = "ask-anything";\nAKIA is a prefix\n')
        self.assertEqual(found, [])

    def test_marked_fake_is_listed_not_failed(self):
        found, allowed = scan.scan_text('f', 'k = "AKIA' + 'ABCDEFGHIJKLMNOP"  # secrets-ok\n')
        self.assertEqual((found, allowed), ([], [('f', 1)]))

    def test_a_past_fake_passes_only_at_its_own_blob_and_line(self):
        key = '-----BEGIN ' + 'RSA PRIVATE KEY-----'
        text = f'a\n{key}\n{key}\n'
        found, allowed = scan.scan_text('f', text, {2})
        self.assertEqual((len(found), allowed), (1, [('f', 2)]), 'line 3 still fails')
        self.assertEqual(len(scan.scan_text('f', text)[0]), 2, 'another blob gets no pass')
        self.assertTrue(all(len(b) == 40 and len(n) <= 2 for b, n in scan.PAST_FAKES.items()))

    def test_secret_file_names(self):
        for bad in ('.env', 'a/.env.local', 'id_ed25519', 'model.gguf', 'certs/server.key'):
            self.assertTrue(scan.scan_name(bad), bad)
        for fine in ('.env.example', 'environment.md', 'keys.rs'):
            self.assertFalse(scan.scan_name(fine), fine)

    def test_whole_repo_now_is_clean(self):
        self.assertEqual(subprocess.run([sys.executable, str(ROOT / 'scripts/secrets.py')],
                                        capture_output=True).returncode, 0)


class AttackSuite(unittest.TestCase):
    CORE = 'test paths::tests::attack_a_one ... ok\ntest run::tests::attack_a_two ... ok <0.1s>\n'
    APP = [('attackAThree', True), ('anotherTest', True)]

    def judged(self, core, app, want=3):
        groups, attacks.GROUPS = attacks.GROUPS, {'A': ('Paths', want)}
        try:
            return attacks.report(attacks.results(core, app))
        finally:
            attacks.GROUPS = groups

    def test_every_test_there_and_passed(self):
        self.assertTrue(self.judged(self.CORE, self.APP))

    def test_one_failure_fails(self):
        self.assertFalse(self.judged(self.CORE.replace('attack_a_two ... ok', 'attack_a_two ... FAILED'), self.APP))
        self.assertFalse(self.judged(self.CORE, [('attackAThree', False)]))

    def test_a_lost_new_or_unknown_test_fails(self):
        self.assertFalse(self.judged(self.CORE, []), 'one is gone')
        self.assertFalse(self.judged(self.CORE, self.APP, want=2), 'one more than the group says')
        self.assertFalse(self.judged(self.CORE + 'test x::attack_z_new ... ok\n', self.APP), 'a letter with no group')

    def test_the_apps_tests_are_read_from_the_file_swift_saves(self):
        with tempfile.TemporaryDirectory() as folder:
            told, saved = attacks.app_results(Path(folder))
            self.assertEqual(attacks.app_tests(saved), [], 'the app never built, so there is no file')
            saved.write_text('''<?xml version="1.0" encoding="UTF-8"?>
<testsuites><testsuite name="TestResults" errors="0" tests="3" failures="1" skipped="1" time="0.1">
  <testcase classname="T" name="attackAThree(_:)" time="0.1" />
  <testcase classname="T" name="attackAFour()" time="0.1" ><failure message="1 == 2 (error)" /></testcase>
  <testcase classname="T" name="attackAFive()" ><skipped>no</skipped></testcase>
</testsuite></testsuites>''')
            self.assertEqual(attacks.app_tests(saved), [('attackAThree', True), ('attackAFour', False)])
            self.assertEqual(told, ['--xunit-output', str(Path(folder) / 'app-tests.xml')])
            attacks.app_results(Path(folder))
            self.assertFalse(saved.exists(), "an earlier run's file is never counted")

    def test_each_group_has_at_least_what_guardrails_plans(self):
        text = (ROOT / 'GUARDRAILS.md').read_text().split('## 21.', 1)[1].split('\n## ', 1)[0]
        planned = {m[1]: int(m[2]) for m in re.finditer(r'^\| ([A-M])\. .* \| (\d+) \|$', text, re.M)}
        self.assertEqual(planned.keys(), attacks.GROUPS.keys())
        for letter, n in planned.items():
            self.assertGreaterEqual(attacks.GROUPS[letter][1], n, letter)


class Check(unittest.TestCase):
    def test_a_failed_test_is_named_with_the_command_to_run_it_again(self):
        said = check.explain('core tests', 'test a::tests::one ... ok\ntest a::tests::two ... FAILED\n')
        self.assertIn('-- two', said)
        self.assertNotIn('one', said)
        self.assertIn('--filter "three"', check.explain('app tests', '✘ Test three() failed after 0.1 seconds'))
        self.assertIn('--filter "three"', check.explain('app tests', 'its line was lost', ['three']))
        self.assertIn('it broke', check.explain('clippy', 'it broke'), 'no test failed: the end of the output')


class Removals(unittest.TestCase):
    """The list of guardrails turned off on purpose (attack-suite/removals.json) stays true to
    the code: each removal's text is found exactly once, so `make removals` can make it."""

    def test_each_removal_still_applies_once(self):
        import json
        for e in json.loads((ROOT / 'attack-suite/removals.json').read_text()):
            with self.subTest(file=e['file'], old=e['old'][:60]):
                self.assertEqual((ROOT / e['file']).read_text().count(e['old']), 1)
                self.assertNotEqual(e['old'], e['new'])

    def test_new_ones_and_the_test_that_notices_each(self):
        sys.path.insert(0, str(ROOT / 'attack-suite'))
        import removals
        a, b, c = ({'stage': '1', 'file': 'f', 'old': o, 'new': ''} for o in 'abc')
        self.assertEqual(removals.new_ones([a, b], [{**a, 'by': 'x'}]), [b], 'a name noted since is no new rule')
        self.assertEqual(removals.new_ones([{**a, 'new': 'z'}], [a]), [{**a, 'new': 'z'}], 'another text is')
        c['layer'] = 'why'
        self.assertEqual(removals.learn([a, b, c], [(a, 'one, two'), (b, 'by the 300 s time-out'), (c, 'x')]), 1)
        self.assertEqual((a.get('by'), b.get('by'), c.get('by')), ('one', None, None))
        self.assertEqual(removals.learn([a], [(a, 'one')]), 0, 'nothing new to note')

    def test_a_time_out_ends_everything_the_tests_started(self):
        sys.path.insert(0, str(ROOT / 'attack-suite'))
        import removals
        copy = Path(tempfile.mkdtemp(prefix='removals-test-'))
        self.addCleanup(shutil.rmtree, copy)
        # A grandchild in its own session, as a keeper is, and one left in the group.
        away = f'import os, time; os.setsid(); time.sleep(60)  # {copy}'
        cmd = ['sh', '-c', f'python3 -c "{away}" & sleep 60 & wait']
        import time
        start = time.monotonic()
        with self.assertRaises(subprocess.TimeoutExpired):
            removals.tests(cmd, copy, 1, copy)
        self.assertLess(time.monotonic() - start, 10, 'ended at the time-out, not when they finished')
        left = subprocess.run(['pgrep', '-f', str(copy)], capture_output=True, text=True).stdout.split()
        self.assertEqual(left, [], 'nothing started from the copy keeps running')

    def test_a_second_layer_says_why(self):
        import json
        layers = [e for e in json.loads((ROOT / 'attack-suite/removals.json').read_text()) if 'layer' in e]
        self.assertEqual(len(layers), 17)  # 7.27 a data label's random letters; 7.8 following under the approval card; 3.6 Plan mode's check; 4.4 the Files panel's name check; 5.1 git's flags under the read-only sandbox
        self.assertTrue(all(len(e['layer']) > 10 for e in layers))


class Licences(unittest.TestCase):
    def test_licence_expressions(self):
        self.assertTrue(deps.ok('MIT OR Apache-2.0'))
        self.assertTrue(deps.ok('MIT/Apache-2.0'))
        self.assertTrue(deps.ok('(MIT OR Apache-2.0) AND Unicode-3.0'))
        self.assertFalse(deps.ok('GPL-3.0'))
        self.assertFalse(deps.ok('MIT AND GPL-3.0'))
        self.assertTrue(deps.ok('GPL-3.0 OR MIT'))
        self.assertFalse(deps.ok('(MIT OR GPL-3.0) AND GPL-3.0'), 'the brackets count')
        self.assertTrue(deps.ok('((GPL-3.0 OR MIT) AND Zlib) OR GPL-3.0'))
        self.assertFalse(deps.ok('(MIT'), 'one it cannot read')


if __name__ == '__main__':
    unittest.main()
