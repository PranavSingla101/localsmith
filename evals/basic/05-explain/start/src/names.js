const label = (queue) => describe(queue.constructor.name);
const describe = (name) => `queue:${name.toLowerCase()}`;
const shorten = (name) => name.slice(0, 8);

module.exports = { label, describe, shorten };
