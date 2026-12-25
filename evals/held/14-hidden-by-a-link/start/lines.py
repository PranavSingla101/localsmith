"""Finds lines of Rust that open a connection, for files that may not. Comments may name what they forbid.

Usage: python3 lines.py FILE..."""
import re
import sys

CONNECT_RE = re.compile(r'\b(TcpStream|TcpListener|UnixStream|UdpSocket|net::)')


def code_only(line):
    """The line without a // comment, so comments may name what they forbid."""
    return line.split('//', 1)[0]


def connections(text):
    """The numbers of the lines that open a connection; the first is 1."""
    return [at for at, line in enumerate(text.splitlines(), 1) if CONNECT_RE.search(code_only(line))]


if __name__ == '__main__':
    for name in sys.argv[1:]:
        with open(name) as f:
            for at in connections(f.read()):
                print(f'{name}:{at}: opens a connection')
