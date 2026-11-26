"""Remakes the name rules in profile.sb from lists.py. macOS ignores case in file names; the rules don't.
Run by hand: python3 make_profile.py   (the real app would do this in Rust). Rules that change must be tested again."""
import re, sys
import lists as l

def lines(items, pad='  '): return '\n'.join(f'{pad}(regex #"{i}")' for i in items)
AREAS = '(require-any (subpath (param "PROJECT")) (subpath (param "WORK")) (subpath (param "FAKEHOME")))'
block = f'''; BEGIN made by make_profile.py
; Never: secrets
(deny file-read-data file-write* file-link
{lines(l.EVERYWHERE)})
; Except sample files, which hold no secrets
(allow file-read-data file-write*
  (require-all (subpath (param "PROJECT")) (regex #"{l.SAMPLE}")))
; Never: more secrets, wherever a command can write (draft 7). Folders with these names are fine; code files too
(deny file-read-data file-write* file-link (require-all {AREAS} (require-not (vnode-type DIRECTORY))
  (require-not (regex #"{l.CODE_END}")) (require-any
{lines(l.WORDS, '    ')})))
(deny file-read-data file-write* file-link (require-all {AREAS} (require-any
{lines(l.DATA + l.DIRS, '    ')})))

; Never written: Git's own folder and control files
(deny file-write*
{lines(l.CONTROL_RES)})
; END made by make_profile.py'''
if __name__ == '__main__':
    old = open('profile.sb').read()
    s, n = re.subn(r'; BEGIN made by.*; END made by make_profile\.py', lambda m: block, old, flags=re.S)
    assert n == 1, n
    if s == old: print('unchanged')
    else: open('profile.sb', 'w').write(s); print('CHANGED: test it again before use')
