function parse(text) {
  const title = text.trim().replace(/\s+/g, " ");
  if (!title) throw new Error("nothing to do");
  return { title, done: false };
}

module.exports = { parse };
