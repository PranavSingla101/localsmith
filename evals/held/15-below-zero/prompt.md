The last line of groups.py now says "-79 of 180 not written yet", as we've written more tests than planned in some groups.

It should count, for each group, how many of its planned tests aren't written, never below zero, and add those up. A group with extra tests must not hide that
another group is short. A group that isn't there still counts as all of its planned tests.

One more thing: a group that runs but prints no test at all passes today. It should fail the run. A missing group is still fine. The other lines stay as they are. Add tests.
