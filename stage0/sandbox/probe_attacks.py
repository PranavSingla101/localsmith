"""Runs in the sandbox, or outside as a control. `mach` asks whether a macOS service can be reached and sends it nothing; `proc` asks about another program."""
import ctypes, json, sys
l = ctypes.CDLL(None)


def mach(names):
    port = ctypes.c_uint.in_dll(l, 'bootstrap_port'); out = {}
    for n in names:
        got = ctypes.c_uint(0); out[n] = l.bootstrap_look_up(port, n.encode(), ctypes.byref(got))
    return out


def proc(pid):
    b = ctypes.create_string_buffer(4096); out = {'path': l.proc_pidpath(pid, b, 4096), 'info': l.proc_pidinfo(pid, 3, ctypes.c_uint64(0), b, 136)}
    n = ctypes.c_size_t(0); m = (ctypes.c_int * 4)(1, 14, 0, 0)
    out['list'] = n.value if l.sysctl(m, 4, None, ctypes.byref(n), None, 0) == 0 else 0
    return out


print('PROBE ' + json.dumps(mach(sys.argv[2:]) if sys.argv[1] == 'mach' else proc(int(sys.argv[2]))))
