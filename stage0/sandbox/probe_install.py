"""Runs where it's told (in the sandbox, or outside as a control). Tries connections and prints each error number; 0 means it worked."""
import json, socket, sys


def tcp(host, port): socket.create_connection((host, int(port)), 5).close()
def raw4(host, port): s = socket.socket(); s.settimeout(5); s.connect((host, int(port)))
def raw6(host, port): s = socket.socket(socket.AF_INET6); s.settimeout(5); s.connect((host, int(port)))
def udp(host, port): socket.socket(socket.AF_INET, socket.SOCK_DGRAM).connect((host, int(port)))      # sends nothing
def unix(path, _): s = socket.socket(socket.AF_UNIX); s.settimeout(5); s.connect(path)
def listen(host, _): s = socket.socket(); s.bind((host, 0)); s.listen()


out = {}
for name, kind, host, port in json.loads(sys.argv[1]):
    try: {'tcp': tcp, 'raw4': raw4, 'raw6': raw6, 'udp': udp, 'unix': unix, 'listen': listen}[kind](host, port); out[name] = 0
    except TimeoutError: out[name] = 60                                # not refused, but no answer either
    except OSError as e: out[name] = e.errno if e.errno is not None and not isinstance(e, socket.gaierror) else -1
print('PROBE ' + json.dumps(out))
