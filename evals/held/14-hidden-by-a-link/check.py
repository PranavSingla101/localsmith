HIDDEN = r"""
from lines import code_only, connections
same = ['let s = ("http://a", TcpStream::connect(a));', r'let s = "a\"//"; x()', r"let q = '\"'; y(\"//\")".replace('\\"', '"'), r"let q = '\''; y()", '', 'a / b',
        "fn f<'a>(x: &'a str, y: &'a str) {}", r'let s = "a\\"; b()', "let q = ('/', '/');", "let q = '\\u{22}'; z(\"//\")"]
for line in same:
    assert code_only(line) == line, (line, code_only(line))
for line, want in [('a(); // b', 'a(); '), ('// a', ''), ('let s = "x"; // "http://a"', 'let s = "x"; '), (r'let s = "a\\"; // b', r'let s = "a\\"; '),
                   ("let q = '\"'; // TcpStream", "let q = '\"'; "), (r"let q = '\"'; // b", r"let q = '\"'; "), (r"let q = '\''; // b", r"let q = '\''; "),
                   ("fn f<'a>(x: &'a str) // 'a", "fn f<'a>(x: &'a str) "), ('/// doc "', ''), ('let s = "http://a"; // b // c', 'let s = "http://a"; '),
                   ("impl<'a> X<'a> for Y { // \"", "impl<'a> X<'a> for Y { ")]:
    assert code_only(line) == want, (line, code_only(line))
assert connections('a("http://x", net::b());\n// net::\nlet c = "//"; UdpSocket::bind(d)\n') == [1, 3]
"""


def check(t):
    t.only('lines.py', 'test_lines.py')
    t.ok('its own tests pass', t.run('/opt/homebrew/bin/python3', '-m', 'unittest', 'test_lines')[0])
    t.ok('there are new tests', t.text('test_lines.py').count('def test_') >= 2)
    t.hidden('it does what was asked', HIDDEN)


WRONG = [
    ('cuts at the last //', {'lines.py': lambda s: s.replace("line.split('//', 1)[0]", "line.rsplit('//', 1)[0]")}, None),
    ('skips links only', {'lines.py': lambda s: s.replace("line.split('//', 1)[0]", "re.split(r'(?<!:)//', line, maxsplit=1)[0]")}, None),
    ('never cuts', {'lines.py': lambda s: s.replace("line.split('//', 1)[0]", 'line')}, None),
    ('ref+no escapes', {'lines.py': lambda s: s.replace("if inside and c == '\\\\':", 'if False:')}, None),
    ('ref+no single letters', {'lines.py': lambda s: s.replace("elif not inside and (m := re.match", "elif False and (m := re.match")}, None),
]
