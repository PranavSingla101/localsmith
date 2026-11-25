const { parse } = require("./parse");

class Store {
  constructor(items = []) {
    this.items = items;
  }

  static load(json) {
    return new Store(JSON.parse(json));
  }

  save() {
    return JSON.stringify(this.items);
  }

  add(text) {
    const item = parse(text);
    this.items.push(item);
    return item;
  }

  list() {
    return this.items.filter((item) => !item.done);
  }
}

module.exports = { Store };
