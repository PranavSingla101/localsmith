The settings in settings/ now come in layers, and hold groups inside groups (dicts in dicts). Make both functions handle that.

merge(base, over) in merge.py:
- Groups are merged setting by setting, at any depth. Anything else in `over`, lists included, replaces what `base` has. So does a group where `base` has something else, and the other way round.
- None in `over` removes that setting. It never appears in the result, also not in a group `base` doesn't have. None in `base`, or inside a list, is an ordinary value.
- `base`'s settings keep their order, and new ones come after them.
- `base` and `over` aren't changed, and changing the result later must not change them either.

changes(old, new) in diff.py gives a list of (name, before, after):
- Groups that are on both sides are compared setting by setting. Anything else is one change as a whole, such as a list, or a group that's only on one side.
- MISSING stands for a setting that isn't there. None is an ordinary value here.
- 1, 1.0 and True are three different values, also inside lists.
- The name of a setting in a group has the groups' names before it, with dots: "window.size.width". A key that is empty, or holds a dot or a ", is written in double quotes with each " inside doubled: a."b.c".d
- Changes come in `old`'s order, then those only in `new`, group by group.

All keys are text. Add tests to tests/test_settings.py. The tests run with: python3 -m unittest
