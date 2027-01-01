const { Store } = require("./src/store");
const { formatAll } = require("./src/format");

function show(json) {
  return formatAll(Store.load(json).list());
}

module.exports = { show, Store };
