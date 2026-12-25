/** How many messages each person sent. */
function tally(messages) {
  const counts = {};
  for (const { from } of messages) {
    counts[from] = (counts[from] || 0) + 1;
  }
  return Object.entries(counts).map(([name, count]) => ({ name, count }));
}

module.exports = { tally };
