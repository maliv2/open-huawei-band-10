const assert = require("node:assert/strict");
const header = require("./headers.js");
assert.deepEqual(header([90, 0, 5, 0, 15, 1, 99, 88]), [15, 1, 10]);
for (const kind of [1,5]) {
  assert.deepEqual(header([90, 0, 239, kind, 0, 37, 2]), [37, 2, 244]);
}
for (const kind of [2,3,6,7]) assert.equal(header([90,0,239,kind,1,1,2]), null);
assert.equal(header([90,0,239,1,0,1]), null);
assert.equal(header([90,0,239,5,2,1,2]), null);
assert.equal(header([91,0,239,0,1,2]), null);
