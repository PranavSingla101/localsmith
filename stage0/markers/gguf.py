"""Reads only the start of a GGUF model file: its settings, vocabulary and chat template. Never the weights."""
import struct

SIMPLE = {0: '<B', 1: '<b', 2: '<H', 3: '<h', 4: '<I', 5: '<i', 6: '<f', 7: '<?', 10: '<Q', 11: '<q', 12: '<d'}
WANT = ('tokenizer.ggml.tokens', 'tokenizer.ggml.token_type', 'tokenizer.chat_template', 'general.architecture', 'general.name')


class Reader:
    def __init__(self, f): self.f = f
    def take(self, fmt): return struct.unpack(fmt, self.f.read(struct.calcsize(fmt)))[0]
    def text(self): return self.f.read(self.take('<Q')).decode('utf-8', 'replace')

    def value(self, t):
        if t in SIMPLE: return self.take(SIMPLE[t])
        if t == 8: return self.text()
        if t == 9:
            it, n = self.take('<I'), self.take('<Q')
            if it in SIMPLE:
                fmt = SIMPLE[it]; size = struct.calcsize(fmt)
                return list(struct.unpack(f'<{n}{fmt[1]}', self.f.read(n * size)))
            return [self.value(it) for _ in range(n)]
        raise ValueError(f'unknown GGUF type {t}')


def settings(path):
    with open(path, 'rb') as f:
        if f.read(4) != b'GGUF': raise ValueError(f'{path} isn\'t a GGUF file')
        r = Reader(f); version = r.take('<I'); r.take('<Q'); n = r.take('<Q')
        out = {'version': version}
        for _ in range(n):
            k = r.text(); v = r.value(r.take('<I'))
            if k in WANT: out[k] = v
        return out
