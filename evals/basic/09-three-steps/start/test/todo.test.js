const test = require("node:test");
const assert = require("node:assert");
const { show, Store } = require("../index");

test("adds and shows", () => {
  const store = new Store();
  store.add("  buy   milk ");
  assert.equal(show(store.save()), "- buy milk");
});

test("needs some text", () => {
  assert.throws(() => new Store().add("  "));
});
