const { delayBefore, isFatal } = require("./delay");
const { withEnv } = require("./config");
const { label, describe } = require("./names");

class Queue {
  constructor(settings) {
    this.settings = withEnv(settings, {});
    this.done = [];
    this.failed = [];
    this.skipped = [];
    this.title = label(this);
  }

  async run(job, handler, wait) {
    for (let attempt = 1; attempt <= this.settings.retries + 1; attempt++) {
      await wait(delayBefore(attempt, this.settings));
      try {
        await handler(job);
        this.done.push(job);
        return;
      } catch (error) {
        if (isFatal(error)) break;
        if (error.code === "SKIP") this.skipped.push(job);
      }
    }
    this.failed.push(job);
  }
}

module.exports = { Queue };
