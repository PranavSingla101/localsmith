Give the cache in src/cache.js a largest size and an age, and use both in remember in index.js.

new Cache({ max, ttl, now }): all three may be left out.
- `now` is a function that gives the time in milliseconds. It's Date.now if left out.
- `ttl` is how long an item lives after it was last set, in milliseconds. At exactly that age it's gone. Left out, items never get old. Reading an item doesn't make it live longer.
- `max` is the most items it holds. Left out, there's no limit. When setting a new key would go over it, items that are too old go first. If it's still full, the one used longest ago goes. Both get (when it finds the item) and set count as using it; has doesn't.
- Setting a key that's there already replaces its value, and never pushes another item out.

Methods: get(key), set(key, value), has(key), delete(key), which says whether it was there, keys(), an array with the one used longest ago first, and size.
- An item that's too old is treated by all of these as not there.
- Any value can be kept, undefined, null, 0 and false included.

remember(load, options) must ask `load` only once for each key while its answer is in the cache, whatever that answer is. If `load` throws, nothing is kept and the error goes to the caller. It must also give the right answer when max is 0, where nothing is ever kept.

Add tests to test/cache.test.js. The tests run with: node --test
