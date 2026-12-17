const assert = require("node:assert/strict");
const feed = require("./weather_frames.js")();
assert.deepEqual(feed([90,0,44,0,15,11],49), [11,1,43]);
assert.equal(feed([90,0,239,1,0,15,11],244), undefined);
assert.equal(feed([90,0,239,2,1],244), undefined);
assert.deepEqual(feed([90,0,52,3,2],57), [11,3,524]);
feed([90,0,239,1,0,15,8],244);
assert.equal(feed([90,0,52,3,2],57), undefined);
feed([90,0,239,1,0,15,8],244);
feed([90,0,239,1,0,55,2],244);
assert.equal(feed([90,0,52,3,1],57), undefined);
assert.equal(feed([90,0,44,0,15,11],48), undefined);
// Synthetic splits with the aggregate sizes observed in the coastal refresh.
for (const [cmd, frames, total] of [[8,4,736], [11,5,1063]]) {
  assert.equal(feed([90,0,239,1,0,15,cmd],244), undefined);
  for (let i = 1; i < frames - 1; i++) {
    assert.equal(feed([90,0,239,2,i],244), undefined);
  }
  const last = total - (frames - 1) * 237 + 7;
  assert.deepEqual(feed([90,0,last-5,3,frames-1],last), [cmd,frames,total]);
}
