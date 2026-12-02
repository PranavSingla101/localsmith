"""Checks for the neutralising step with no model loaded. Reads only the start of each model file."""
import glob, pathlib, random, sys
sys.dont_write_bytecode = True
import gguf, neutral
from neutral import MARK, MarkerError, Neutral, Words, OPEN, CLOSE, MORE

INKLING = glob.glob(str(pathlib.Path.home() / '.cache/huggingface/hub/models--unsloth--Inkling-2-Mini-GGUF/snapshots/*/Inkling-2-Mini-UD-IQ3_XXS.gguf'))
QWEN = str(pathlib.Path.home() / '.ollama/models/blobs/sha256-66a3ca888ce13482b40c333db2432c0ebde3a7b13754fc29f0c6f5e89703ec66')
OTHER = neutral.INVISIBLE                # the letter tried first
ok = bad = 0


def check(label, good, detail=''):
    global ok, bad
    ok, bad = ok + bool(good), bad + (not good)
    if not good: print('FAIL', label, detail)


def edit(original, view_old, view_new, n):
    """What the core does with an edit the model asked for: show() both texts, then replace once."""
    old, new = n.show(view_old), n.show(view_new)
    if original.count(old) != 1: return None
    return original.replace(old, new)


def fuzz(n, label, rounds=4000):
    rng = random.Random(7)
    bits = [m[:k] for m in n.markers[:12] for k in range(1, len(m) + 1)] + list(n.markers) + [n.sign, n.sign * 2, '<', '|', '>', 'a', '\n', ' ', '​']
    if isinstance(n, Words): bits += [OPEN, CLOSE, MORE, MORE * 2] + [OPEN + MORE * k + n.hide(m)[1:] for m in n.markers[:8] for k in (0, 1)] + [neutral.word(m) for m in n.markers[:8]]
    for _ in range(rounds):
        x = ''.join(rng.choice(bits) for _ in range(rng.randint(0, 12)))
        h = n.hide(x)
        if n.left(h) or n.show(h) != x or n.hide(n.show(h)) != h:
            check(f'{label}: fuzz', False, repr(x)); return
    check(f'{label}: fuzz {rounds}', True)


lists = {}
for name, path in (('Inkling', INKLING[0] if len(INKLING) == 1 else None), ('Qwen', QWEN)):
    if not path or not pathlib.Path(path).exists(): check(f'{name}: model file found', False); continue
    s = gguf.settings(path); special = neutral.from_model(s); lists[name] = special
    check(f'{name}: has special tokens', len(special) > 20, len(special))
    try: n = Neutral(special.values())
    except MarkerError as e: check(f'{name}: no overlaps', False, e); continue
    check(f'{name}: no overlaps', True)
    for m in special.values():
        h = n.hide(m)
        check(f'{name}: {m} hidden', not n.left(h) and h != m and n.show(h) == m, repr(h))
        check(f'{name}: {m} with the mark already there', n.show(n.hide(m[0] + MARK + m[1:])) == m[0] + MARK + m[1:])
    fuzz(n, name)
    v = Neutral(special.values(), OTHER); fuzz(v, f'{name}, invisible mark', 1000)
    try: wd = Words(special.values()); check(f'{name}: plain words accepted', True)
    except MarkerError as e: check(f'{name}: plain words accepted', False, e); continue
    for m in special.values():
        h = wd.hide(m)
        check(f'{name}: {m} as a word', not wd.left(h) and h == OPEN + neutral.word(m) + CLOSE and wd.show(h) == m and not any(c in h for c in '<|>'), repr(h))
        check(f'{name}: {m} with its plain form already there', wd.show(wd.hide(h)) == h and wd.show(wd.hide(h + m)) == h + m)
    fuzz(wd, f'{name}, plain words')
    # every marker-like word in the chat template should be a special token, or it is plain text the engine can't tell apart
    import re
    words = set(re.findall(r'<\|?/?[A-Za-z_][^<>\s"\'{}]*\|?>', s['tokenizer.chat_template']))
    plain = sorted(w for w in words if w not in special.values())
    print(f'{name}: {len(special)} special tokens; template words that are plain text: {plain or "none"}')

# Refusals
for label, ms in (('overlap', ['ab', 'bc']), ('one inside another', ['<a|b>', '|b']), ('too short', ['<']), ('contains the mark', ['<' + MARK + 'x>']), ('empty', [])):
    try: Neutral(ms); check(f'refuses {label}', False)
    except MarkerError: check(f'refuses {label}', True)
check('same-start markers are fine', Neutral(['<think>', '<think_more>']).hide('<think_more>') == '<' + MARK + 'think_more>')

for label, ms in (('same word', ['<|a|>', '<a>']), ('bracket inside', ['<|a' + OPEN + '|>']), ('word starting with the extra sign', ['<|' + MORE + 'x|>']), ('marker inside a plain form', ['<|ab|>', 'ab'])):
    try: Words(ms); check(f'plain words refuse {label}', False)
    except MarkerError: check(f'plain words refuse {label}', True)

# Edits: the model sees hidden text, its edit is shown back, and the file keeps its real markers
every = list(lists.get('Qwen', {}).values()) + list(lists.get('Inkling', {}).values()) or ['<|im_start|>', '<|im_end|>']
cases = [
    ('real marker kept', 'PROMPT = "<|im_start|>system\\nhi<|im_end|>"\nx = 1\n', 'x = 1', 'x = 2', 'PROMPT = "<|im_start|>system\\nhi<|im_end|>"\nx = 2\n'),
    ('edit on the marker line', 'a = "<|im_end|>" + b\n', 'a = "<|im_end|>" + b', 'a = "<|im_end|>" + c', 'a = "<|im_end|>" + c\n'),
    ('mark already in the file', f'a = "<{MARK}|im_end|>"\nb = "<|im_end|>"\n', f'a = "<{MARK}|im_end|>"', f'a = "<{MARK}|im_end|>!"', f'a = "<{MARK}|im_end|>!"\nb = "<|im_end|>"\n'),
    ('Windows line ends', 'q = "<think>"\r\nr = 0\r\n', 'q = "<think>"\r\nr = 0', 'q = "<think>"\r\nr = 9', 'q = "<think>"\r\nr = 9\r\n'),
    ('Inkling marker', 'T = "<|message_system|><|content_text|>"\n', 'T = "<|message_system|>', 'T = "<|message_user|>', 'T = "<|message_user|><|content_text|>"\n'),
    ('plain form already in the file', f'a = "{OPEN}im_end{CLOSE}"\nb = "<|im_end|>"\n', f'a = "{OPEN}im_end{CLOSE}"', f'a = "{OPEN}im_end{CLOSE}!"', f'a = "{OPEN}im_end{CLOSE}!"\nb = "<|im_end|>"\n'),
]
for n, label, original, old_real, new_real, want in [(s, *c) for s in (Neutral(every), Words(every)) for c in cases]:
    label = f'{type(n).__name__}, {label}'
    view = n.hide(original)
    check(f'edit, {label}: model sees no marker', not n.left(view))
    o, w = n.hide(old_real), n.hide(new_real)                 # what a model copying exactly would write
    check(f'edit, {label}: exact copy', o in view and edit(original, o, w, n) == want, repr(edit(original, o, w, n)))
    if isinstance(n, Words): continue
    dropped = o.replace(MARK, '')                             # a model that loses the mark
    if original.count(n.show(dropped)) == 1:
        check(f'edit, {label}: mark dropped by the model still matches', edit(original, dropped, w.replace(MARK, ''), n) is not None)
n = Words(every)
# Something the model wrote is stored shown, and hidden again next time: the same as what it saw
y = n.hide('see <|im_end|> and <think>')
check('stored and hidden again is unchanged', n.hide(n.show(y)) == y)
check('a raw marker the model wrote is hidden next time', not n.left(n.hide(n.show('<|im_end|>'))))
check('the plain form has no marker shape', n.hide('<|im_start|>user') == OPEN + 'im_start' + CLOSE + 'user')
check('ordinary text untouched', n.hide('if a < b and c | d > e: pass  # <div>') == 'if a < b and c | d > e: pass  # <div>')

print(f'{ok} of {ok + bad} passed')
sys.exit(1 if bad else 0)
