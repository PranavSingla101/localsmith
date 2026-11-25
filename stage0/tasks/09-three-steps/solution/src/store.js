const { parse } = require("./parse");

const RANK = { high: 0, normal: 1, low: 2 };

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
    return this.items.filter((item) => !item.done)
      .sort((a, b) => RANK[a.priority ?? "normal"] - RANK[b.priority ?? "normal"]);
  }
}

module.exports = { Store };
