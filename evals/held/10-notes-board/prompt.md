read_items() in src/lib.rs finds the open and finished items in a project's notes. Three things are missing:

1. Checkbox items, "- [ ] text" (open) and "- [x] text" or "- [X] text" (done), count anywhere in the file, whatever heading they are under or
   if there's none. The box isn't part of the text. The box wins over the heading.
2. A smaller heading (more # signs) inside a "To do" or "Done" part should not end it: in

       ## To do
       ### Backend
       - fix the parser

   the item is open. A heading of the same size or bigger that isn't on the lists ends it. But when "To do" is the file's title (one #), it only covers the
   items before the next heading of any size.
3. "## To do:" with a colon should work like "## To do".

Items with no text are left out. Add tests.
