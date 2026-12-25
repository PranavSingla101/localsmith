const test = require("node:test");
const assert = require("node:assert");
const { tally, report } = require("../index");

test("counts each person", () => {
  const messages = [{ from: "Ana" }, { from: "Ben" }, { from: "Ana" }];
  assert.deepEqual(tally(messages), [{ name: "Ana", count: 2 }, { name: "Ben", count: 1 }]);
  assert.equal(report(messages), "Ana: 2\nBen: 1");
});

test("a name can be anything", () => {
  const messages = ["constructor", " Ana", "ana", "", "12"].map((from) => ({ from }));
  assert.equal(report(messages), "Ana: 2\nconstructor: 1\n(no name): 1\n12: 1");
});

test("shows the first few", () => {
  assert.equal(report([{ from: "a" }, { from: "b" }], 1), "a: 1\nand 1 more");
  assert.equal(report([]), "No messages");
});
