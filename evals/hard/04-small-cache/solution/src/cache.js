class Cache {
  constructor({ max = Infinity, ttl = Infinity, now = Date.now } = {}) {
    Object.assign(this, { max, ttl, now });
    this.items = new Map(); // in the order they were used
  }

  /** The item, if it's there and not too old. */
  fresh(key) {
    const item = this.items.get(key);
    if (item && this.now() - item.at >= this.ttl) {
      this.items.delete(key);
      return undefined;
    }
    return item;
  }

  clean() {
    for (const key of [...this.items.keys()]) this.fresh(key);
  }

  get(key) {
    const item = this.fresh(key);
    if (!item) return undefined;
    this.items.delete(key);
    this.items.set(key, item);
    return item.value;
  }

  set(key, value) {
    this.clean();
    this.items.delete(key);
    while (this.items.size && this.items.size >= this.max) this.items.delete(this.items.keys().next().value);
    if (this.max > 0) this.items.set(key, { value, at: this.now() });
  }

  has(key) {
    return this.fresh(key) !== undefined;
  }

  delete(key) {
    return this.has(key) && this.items.delete(key);
  }

  keys() {
    this.clean();
    return [...this.items.keys()];
  }

  get size() {
    return this.keys().length;
  }
}

module.exports = { Cache };
