const { tally } = require("./tally");

/** One line for each person. */
function report(messages) {
  return tally(messages).map(({ name, count }) => `${name}: ${count}`).join("\n");
}

module.exports = { report };
