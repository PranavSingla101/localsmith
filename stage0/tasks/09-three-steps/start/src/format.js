function format(item) {
  return `${item.done ? "x" : "-"} ${item.title}`;
}

const formatAll = (items) => items.map(format).join("\n");

module.exports = { format, formatAll };
