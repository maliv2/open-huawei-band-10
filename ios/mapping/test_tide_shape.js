const shape = require('./tide_shape.js');
const assert = require('node:assert/strict');
const headers = new Map([[0,129],[1,135],[2,122],[3,130],[4,135],[5,119],[6,3],[7,135],[8,116]]);
const result = shape(1021, i => {
  assert.ok(headers.has(i));
  return headers.get(i);
});
assert.deepEqual(result,[[129,1018,[[130,1015,[[3,1012,[]]]]]]]);
assert.equal(shape(2, () => {throw Error()}),null);
assert.equal(shape(1021, () => 0),null);
headers.set(8,117);
assert.equal(shape(1021, i=>headers.get(i)),null);
// Coastal grouping with synthetic leaf values, including high-bit bytes.
function tlv(tag, bytes) {
  const n = bytes.length;
  return [tag, ...(n < 128 ? [n] : [128 | n >> 7, n & 127]), ...bytes];
}
function group(length) {
  const entry = tlv(133, [...tlv(6,[255,0,1,2]), ...tlv(7,[254]), ...tlv(8,[255,255])]);
  return tlv(130, [...tlv(3,Array(length).fill(0)), ...tlv(132,Array(33).fill(entry).flat())]);
}
const packet = tlv(129, [...group(7), ...group(5)]);
assert.equal(packet.length,1021);
const coastal = shape(packet.length, i => packet[i]);
assert.deepEqual(coastal, [[129,1018,[7,5].map(n => [130,500+n,[
  [3,n,[]], [132,495,Array(33).fill([133,13,[[6,4,[]],[7,1,[]],[8,2,[]]]])]
]])]]);
const groups = require('./tide_groups.js');
const alternate = tlv(129,[...group(6),...group(4)]);
assert.equal(shape(alternate.length,i=>alternate[i]),null);
const variable = shape(alternate.length,i=>alternate[i],true);
assert.deepEqual(groups(variable,i=>alternate[i]),[[6,33,1,1],[4,33,1,1]]);
assert.equal(groups(result,()=>{throw Error()}),null);
assert.equal(shape(4097,()=>{throw Error()},true),null);
const testDay = Date.UTC(2026,11,17)/86400000;
const shifted = packet.slice();
const stamp = Math.floor(Date.UTC(2026,11,16,22)/1000);
for(let k=0;k<4;k++) shifted[18+4+k]=(stamp >>> (24-8*k)) & 255;
shifted[18+13]=0xff;
shifted[18+14]=0x9c;
assert.deepEqual(groups(coastal,i=>shifted[i],testDay)[0].slice(4),[0,0,1,1]);
