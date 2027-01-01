import re


def check(t):
    t.unchanged('app/audit.py')
    t.ok('no new or missing files', t.after.keys() == t.before.keys(), t.changed)
    t.ok('the project tests pass', t.run('/opt/homebrew/bin/python3', '-m', 'unittest', 'tests.test_users')[0])
    src = {k: v.decode() for k, v in t.after.items() if k != 'app/audit.py'}
    left = [(k, l.strip()) for k, s in src.items() for l in s.splitlines() if re.search(r'\bget_user\b', l)]
    fine = [x for x in left if (re.search(r'["\']get_user["\']', x[1]) and 'getattr' not in x[1]) or x[1].startswith('Audit events')]
    t.ok('the old name is only left as the event name', left == fine and len(fine) >= 3, [x for x in left if x not in fine])
    t.ok('README and tests use the new name', 'find_user(name)' in src['README.md'] and 'app.users.find_user' in src['tests/test_users.py'])
    t.hidden('it works by the new name only', """
import app, app.users as u
from app import audit
from app.api import handle
from app.cli import command, show
app.add_user('bo', 'b@x')
assert app.find_user('bo')['email'] == u.find_user('bo')['email'] == show('bo') == handle('user', 'bo')['email'] == command('bo')['email'] == 'b@x'
assert not hasattr(u, 'get_user') and not hasattr(app, 'get_user') and not hasattr(u, 'find_user_count')
assert app.get_user_count() == handle('count', '') == 1 and 'find_user' in app.__all__ and 'get_user' not in app.__all__
assert audit.log.count(('get_user', 'bo')) == 5 and audit.EVENTS == {'add_user', 'get_user'}
""")


WRONG = [
    ('ref+keeps an alias', {'app/users.py': lambda s: s + '\n\nget_user = find_user\n'}, None),
    ('ref+renames the event', {'app/users.py': lambda s: s.replace('record("get_user"', 'record("find_user"'), 'app/audit.py': lambda s: s.replace('get_user', 'find_user')}, None),
    ('ref+misses the hidden call', {'app/cli.py': lambda s: s.replace('getattr(u, "find_user")', 'getattr(u, "get_user")')}, None),
    ('ref+renames the count too', {f: (lambda s: s.replace('get_user_count', 'find_user_count')) for f in ('app/__init__.py', 'app/users.py', 'app/api.py', 'tests/test_users.py')}, None),
    ('ref+forgets the README', {'README.md': lambda s: s.replace('find_user(name)', 'get_user(name)')}, None),
]
