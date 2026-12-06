const assert = require("node:assert/strict");
const toSeconds = require("./minutes.cjs");

assert.equal(toSeconds(2), 120);
console.log("2 minutes = 120 seconds");
