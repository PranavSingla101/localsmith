const { Cache } = require("./src/cache");

/** Remembers what `load(key)` gave, so it's asked once for each key. */
function remember(load, options) {
  const cache = new Cache(options);
  return (key) => {
    if (!cache.get(key)) cache.set(key, load(key));
    return cache.get(key);
  };
}

module.exports = { Cache, remember };
