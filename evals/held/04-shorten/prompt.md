shorten() in src/lib.rs crashed on a test run whose output had "✓" marks in it. Its note is also wrong: it should say how many characters
were left out.

It should keep the first 1,000 and the last 5,000 characters. Characters, not bytes: 6,000 letters of any language are shown whole.
Fix it and add tests.
