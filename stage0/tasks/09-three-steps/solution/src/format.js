const MARK = { high: "[H] ", low: "[L] " };

function format(item) {
  return `${item.done ? "x" : "-"} ${MARK[item.priority] ?? ""}${item.title}`;
}

const formatAll = (items) => items.map(format).join("\n");

module.exports = { format, formatAll };
