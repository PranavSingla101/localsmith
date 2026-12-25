Add undo and redo to Document in editor/document.py.

- undo() takes back the last step and redo() does it again. Each returns True, or False if there was nothing to do, and then changes nothing.
- A new edit after an undo clears what could be redone.
- An edit that leaves the text as it was, such as inserting "" or deleting at the very end, isn't a step, and doesn't clear what could be redone. Neither does an edit that raises an error.
- Typing is undone together: an insert of one letter joins the step before it if that step was also typing and this letter goes right after its last one. A space or a line break is typed as part of the step, but the letter after it starts a new step. Undoing or redoing also ends the step being typed.
- Inserts of more than one letter, and deletes, are always steps of their own.
- `with d.together():` makes all edits inside it one step. One inside another is part of the outer one. If the text ends up as it was, there's no step, and what could be redone still can be. If the block raises an error, its edits are taken back, what can be undone and redone is as it was before the block, and the error goes on. undo() and redo() inside a block raise RuntimeError.
- Document(text, limit=100) keeps the last `limit` steps and forgets older ones.

Add tests to tests/test_document.py. The tests run with: python3 -m unittest
