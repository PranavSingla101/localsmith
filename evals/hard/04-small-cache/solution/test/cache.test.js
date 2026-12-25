const test = require("node:test");
const assert = require("node:assert");
const { Cache, remember } = require("../index");

test("keeps a value", () => {
  const cache = new Cache();
  cache.set("a", 1);
  assert.equal(cache.get("a"), 1);
  assert.equal(cache.size, 1);
});

test("asks once", () => {
  let asked = 0;
  const double = remember((n) => { asked += 1; return n * 2; });
  assert.equal(double(4) + double(4), 16);
  assert.equal(asked, 1);
});

test("the one used longest ago goes", () => {
  const cache = new Cache({ max: 2 });
  cache.set("a", 1);
  cache.set("b", 2);
  cache.get("a");
  cache.set("c", 3);
  assert.deepEqual(cache.keys(), ["a", "c"]);
});

test("old items go", () => {
  let time = 0;
  const cache = new Cache({ ttl: 10, now: () => time });
  cache.set("a", undefined);
  assert.equal(cache.has("a"), true);
  time = 10;
  assert.equal(cache.has("a"), false);
  assert.equal(cache.size, 0);
});
