Add priorities to this to-do list.
1. parse: "!high" or "!low" as a separate word anywhere in the text sets the priority and is removed from it. Otherwise the priority is "normal". If both or several appear, the last one counts and all are removed. Words like "!highway" are ordinary text.
2. list: high first, then normal, then low. Within each, keep the order they were added.
3. format: put "[H] " or "[L] " right before the title, as in "- [H] buy milk". Normal stays as it is.

Lists saved by the old version have no priority. They must still load, as normal.
Add tests to test/todo.test.js. The tests run with: node --test
