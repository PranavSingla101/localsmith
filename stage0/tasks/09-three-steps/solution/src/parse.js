const MARKS = { "!high": "high", "!low": "low" };

function parse(text) {
  let priority = "normal";
  const words = text.split(/\s+/).filter((word) => {
    if (Object.hasOwn(MARKS, word)) priority = MARKS[word];
    return word && !Object.hasOwn(MARKS, word);
  });
  const title = words.join(" ");
  if (!title) throw new Error("nothing to do");
  return { title, done: false, priority };
}

module.exports = { parse };
