Improve the message tally in src/tally.js and src/report.js.

tally(messages):
- People choose their own names, so a name can be any text.
- Spaces around a name don't count, and neither do capitals: "ana " and "Ana" are one person. Show the name as it was first written, without the spaces around it.
- A message whose name is missing, isn't text, or is empty once the spaces are gone counts for "(no name)", shown exactly so. Someone who really calls themselves "(no name)" is counted with them.
- The most messages come first. People with the same count are in the order they first wrote.
- The messages given must not be changed.

report(messages, top):
- `top` is how many people to show, and may be left out to show all. If some are left out, add a last line "and 3 more" with how many people that is.
- With no messages, the report is "No messages".

Add tests to test/tally.test.js. The tests run with: node --test
