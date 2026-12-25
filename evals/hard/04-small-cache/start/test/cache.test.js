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
