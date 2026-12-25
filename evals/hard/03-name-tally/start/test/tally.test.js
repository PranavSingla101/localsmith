const test = require("node:test");
const assert = require("node:assert");
const { tally, report } = require("../index");

test("counts each person", () => {
  const messages = [{ from: "Ana" }, { from: "Ben" }, { from: "Ana" }];
  assert.deepEqual(tally(messages), [{ name: "Ana", count: 2 }, { name: "Ben", count: 1 }]);
  assert.equal(report(messages), "Ana: 2\nBen: 1");
});
