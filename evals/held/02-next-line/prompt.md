A reply from a model can end with a line such as "Next: run the tests". next_line() in src/lib.rs returns what follows
"Next:", so the app can show it. In real use it gets several replies wrong:

- "Next: north wall layout" and "Next: note the new port" show nothing.
- "**Next:** fix the parser" and "- Next: fix the parser" show nothing. Any of the marks * _ # > - ` and spaces may stand before the
  line's text, and * _ and spaces around what follows the colon are not part of it.
- "next: x" and "NEXT: x" show nothing.
- "Next, run the tests: make test" shows "make test", and "Nextcloud: up" shows "up". Only these may stand between "Next" and the
  colon, in any letter case and with punctuation around them: nothing, step, steps, up, action, actions, in order. For anything
  else the line isn't a "Next:" line.
- "Next: none — the rename is complete." shows its text. It should show nothing when what comes before the first stop
  (one of — – . , ; : ( ! ) * _ or " - ") is exactly: none, nothing, n/a, nothing left, nothing else, nothing to do, none yet or
  nothing yet. "Next: (none)" says nothing too, but "Next: none of the tests run on Linux, fix that" is a real step.

Only the reply's last line counts, and lines can hold any language. Fix it and add tests.
