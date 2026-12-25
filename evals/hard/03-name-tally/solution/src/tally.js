const NOBODY = "(no name)";

/** How many messages each person sent, the most first. */
function tally(messages) {
  const people = new Map();
  for (const { from } of messages) {
    const name = (typeof from === "string" && from.trim()) || NOBODY;
    const key = name.toLowerCase();
    if (!people.has(key)) people.set(key, { name: key === NOBODY ? NOBODY : name, count: 0 });
    people.get(key).count += 1;
  }
  return [...people.values()].sort((a, b) => b.count - a.count);
}

module.exports = { tally };
