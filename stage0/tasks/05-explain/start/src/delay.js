// attempt 1 is the first try, which never waits
function delayBefore(attempt, { base, factor, cap }) {
  if (attempt <= 1) return 0;
  return Math.min(base * factor ** (attempt - 2), cap);
}

const isFatal = (error) => error.code === "SKIP" || error.code === "BAD_INPUT";

module.exports = { delayBefore, isFatal };
