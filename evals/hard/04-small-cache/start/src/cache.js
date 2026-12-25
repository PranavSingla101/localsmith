class Cache {
  constructor() {
    this.items = new Map();
  }

  get(key) {
    return this.items.get(key);
  }

  set(key, value) {
    this.items.set(key, value);
  }

  get size() {
    return this.items.size;
  }
}

module.exports = { Cache };
