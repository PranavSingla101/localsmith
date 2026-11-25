const { DEFAULTS } = require("./src/config");
const { Queue } = require("./src/queue");

const queue = new Queue({ ...DEFAULTS, retries: 5, factor: 3 });
module.exports = { queue };
