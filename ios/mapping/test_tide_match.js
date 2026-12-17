const assert = require("node:assert/strict");
const match = require("./tide_match.js");
const shape = require("./tide_shape.js");
const field = (tag,b)=>Buffer.concat([Buffer.from(b.length<128?[tag,b.length]:[tag,128|(b.length>>7),b.length&127]),b]);
const ref=[[2,28,-1],[8,28,4],[15,13,-4],[21,54,3]];
function group(n) {
  const rows=Array.from({length:33},(_,i)=>{
    const t=Buffer.alloc(4), v=Buffer.alloc(2);
    if (i<4) {
      t.writeUInt32BE(Date.UTC(2026,11,17,ref[i][0]-3,ref[i][1],30)/1000);
      v.writeInt16BE(ref[i][2]);
    }
    return field(133,Buffer.concat([field(6,t),field(7,Buffer.from([i%2])),field(8,v)]));
  });
  return field(130,Buffer.concat([field(3,Buffer.alloc(n)),field(132,Buffer.concat(rows))]));
}
const bytes=field(129,Buffer.concat([group(7),group(5)]));
const schema=shape(bytes.length,i=>bytes[i]);
assert.equal(match(null,()=>{throw Error()}),null);
const results=match(schema,i=>{
  assert.ok(!(i>=8&&i<15) && !(i>=518&&i<523));
  return bytes[i];
});
for(const r of results) assert.deepEqual(r.BEUTC3,{minutes:4,low0high1:4,BEsignedx1:4,BEsignbitx1:2,LEsignedx1:1});
// Only the first group matches the four markers in the coastal test.
const single = Buffer.from(bytes);
for (let i=0;i<33;i++) {
  single[18+i*15+10]=1+i%2;
  single.fill(0,526+i*15+4,526+i*15+8);
}
const [first, second] = match(shape(single.length,i=>single[i]),i=>single[i]);
assert.deepEqual(first.BEUTC3,{minutes:4,low1high2:4,BEsignedx1:4,BEsignbitx1:2,LEsignedx1:1});
assert.deepEqual(second,{});
// The second coastal test has exactly one 82 group.
const compact = field(129,single.subarray(3,513));
assert.equal(compact.length,513);
const one = shape(compact.length,i=>compact[i],true);
assert.deepEqual(require('./tide_groups.js')(one,i=>compact[i]).map(g=>g.slice(0,2)),[[7,33]]);
assert.deepEqual(match(one,i=>compact[i]),[first]);
for (const zone of [1,3]) {
  const points=[[3,48,259],[9,55,-260],[16,0,285],[22,11,-309]];
  const rows=Array.from({length:35},(_,i)=>{
    const t=Buffer.alloc(4), v=Buffer.alloc(2);
    if (i<4) {
      t.writeUInt32BE(Date.UTC(2026,11,17,points[i][0]-zone,points[i][1])/1000);
      v.writeInt16BE(points[i][2]);
    }
    return field(133,Buffer.concat([field(6,t),field(7,Buffer.from([2-i%2])),field(8,v)]));
  });
  const b=field(129,field(130,Buffer.concat([field(3,Buffer.alloc(10)),field(132,Buffer.concat(rows))])));
  assert.equal(b.length,546);
  const [r]=match(shape(b.length,i=>b[i],true),i=>b[i]);
  const hit=r['BEUTC'+zone];
  assert.deepEqual([hit.minutes,hit.low1high2,hit.BEsignedx1],[4,4,4]);
  assert.equal(r['BEUTC'+(4-zone)],undefined);
}
