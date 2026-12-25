const { tally } = require("./tally");

/** One line for each person, or for the first `top`. */
function report(messages, top = Infinity) {
  const people = tally(messages);
  if (!people.length) return "No messages";
  const lines = people.slice(0, top).map(({ name, count }) => `${name}: ${count}`);
  const more = people.length - lines.length;
  return (more ? [...lines, `and ${more} more`] : lines).join("\n");
}

module.exports = { report };
