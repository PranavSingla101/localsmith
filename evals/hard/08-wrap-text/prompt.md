wrap in src/wrap.rs is only a sketch. Make it right:

    pub fn wrap(text: &str, width: usize) -> Result<Vec<String>, String>

- `width` is the most letters a line may have. Every char counts as one letter, whatever its size in bytes.
- Each line of the text, ended by \n, is wrapped on its own, so its line breaks stay. A line with nothing but spaces gives one empty line. So a text that ends with \n gives an empty line at its end, and an empty text gives one empty line.
- Words are parted by spaces only. However many there are between two words, one is kept. No line that's returned ends with a space.
- Spaces at the start of a line are its indent. Every line it's wrapped into starts with the same indent, which counts towards the width.
- As many words as fit go on each line.
- A word that's too long for a line of its own starts on a new line, and is cut so that every piece but the last fills its line. The words after it go on after the last piece if they fit.
- A width of 0 is an error. So is an indent that leaves no room for a letter, but only on a line that has a word.

It must never panic. Update the test that's there, and add more.
