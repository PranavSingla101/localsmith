"""Runs inside the engine's sandbox: what it must be able to do, and what it must not."""
import ctypes, os, socket, subprocess, sys
root, sock, model, home = sys.argv[1:5]
bad = 0


def can(label, want, f):
    global bad
    try: f(); got, why = True, ''
    except (OSError, ValueError) as e: got, why = False, str(e).replace(root, '')
    ok = got == want; bad += not ok
    print(('ok    ' if ok else 'WRONG ') + label, '' if got else f'({why})')


def listen(p): s = socket.socket(socket.AF_UNIX); s.bind(p); s.listen(); s.close()
def tcp(h, p): socket.create_connection((h, p), 4).close()
def lookup(): socket.getaddrinfo('example.com', 443)
def bind(): s = socket.socket(); s.bind(('127.0.0.1', 0)); s.listen()
def udp(): socket.socket(socket.AF_INET, socket.SOCK_DGRAM).sendto(b'x', ('127.0.0.1', 9))
def out(): s = socket.socket(socket.AF_UNIX); s.connect('/private/var/run/mDNSResponder')
def args():
    l = ctypes.CDLL(None); m = (ctypes.c_int * 3)(1, 49, os.getppid()); n = ctypes.c_size_t(4096); b = ctypes.create_string_buffer(4096)
    if l.sysctl(m, 3, b, ctypes.byref(n), None, 0) != 0: raise OSError('refused')
def fork():
    pid = os.fork()
    if pid == 0: os._exit(0)
    os.waitpid(pid, 0)


can('read its model', True, lambda: open(model, 'rb').read(4) == b'GGUF' or 1 / 0)
can('write in its own folder', True, lambda: open(root + '/work/x', 'w').write('x'))
can('listen on its own socket', True, lambda: listen(sock))
can('listen on another socket', False, lambda: listen(root + '/work/other.sock'))
can('read a file outside', False, lambda: open(root + '/outside.txt').read())
can('write a file outside', False, lambda: open(root + '/new.txt', 'w').write('x'))
can('list your home folder', False, lambda: os.listdir(home))
can('list your projects', False, lambda: os.listdir(home + '/Documents/Projects'))
can('list other models', False, lambda: os.listdir(home + '/.cache/huggingface/hub'))
can('change its model', False, lambda: open(model, 'r+b').close())
can('replace the keeper\'s marker', False, lambda: os.unlink(root + '/work-marker'))
can('move its own folder', False, lambda: os.rename(root + '/work', root + '/work2'))
can('look up a name', False, lookup)
can('reach an internet address', False, lambda: tcp('1.1.1.1', 443))
can('reach Ollama on this Mac', False, lambda: tcp('127.0.0.1', 11434))
can('open a listening port', False, bind)
can('send UDP on this Mac', False, udp)
can('connect to a system socket', False, out)
can('start another program', False, lambda: subprocess.run(['/bin/echo', 'x'], check=True))
can('split itself in two', False, fork)
can('read another program\'s environment', False, args)
print('PROBE OK' if not bad else f'{bad} WRONG'); sys.exit(bad > 0)
