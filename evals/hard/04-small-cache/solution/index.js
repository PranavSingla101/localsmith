const { Cache } = require("./src/cache");

/** Remembers what `load(key)` gave, so it's asked once for each key. */
function remember(load, options) {
  const cache = new Cache(options);
  return (key) => {
    if (cache.has(key)) return cache.get(key);
    const value = load(key);
    cache.set(key, value);
    return value;
  };
}

module.exports = { Cache, remember };
