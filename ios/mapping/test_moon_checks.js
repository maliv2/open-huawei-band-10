const assert=require('node:assert/strict');
const check=require('./moon_checks.js'), parse=require('./tide_shape.js');
const field=(t,b)=>[t,...(b.length<128?[b.length]:[128|(b.length>>7),b.length&127]),...b];
const now=Date.UTC(2026,11,17)/1000;
const stamp=x=>[24,16,8,0].map(k=>(x>>>k)&255);
const t=(tag,x)=>field(tag,stamp(x));
const single=[...field(129,[2,1,0,3,2,0,0]),...field(133,[6,1,0,7,1,0]),8,2,0,0,9,1,0,10,1,0,...t(12,now),...t(13,10800),15,1,0];
const test=(cmd,b)=>check(cmd,parse(b.length,i=>b[i],true),i=>b[i],now);
assert.deepEqual(test(1,single),[1,0,0,0,1,0,0,0]);
const hours=Array(24).fill(field(130,[...t(3,now),4,1,0,5,1,0])).flat();
const days=Array.from({length:8},(_,i)=>field(145,[...t(18,now+i*86400),19,1,0,20,1,0,21,1,0,...[22,23,26,27].flatMap(k=>t(k,now)),30,1,i+9])).flat();
const f=[...field(129,hours),...field(144,days)];
assert.deepEqual(test(8,f).slice(0,10),[0,8,7,0,1,16,0,8,7,8]);
assert.equal(check(8,null,()=>{throw Error()},now),null);
const aligned=f.slice();
const base=now-10800;
for(let i=0;i<8;i++){
  const p=342+44*i;
  aligned.splice(p+4,4,...stamp(now+(i-1)*86400));
  aligned[p+43]=3;
}
for(const [k,m] of [[19,498],[25,1068],[31,784],[37,44]])aligned.splice(386+k,4,...stamp(base+60*m));
assert.deepEqual(test(8,aligned).slice(10,25),[2,2,2,2,0,0,2,1,0,0,1,0,1,0,0]);
const photo=test(8,aligned);
assert.equal(photo.length,90);
assert.deepEqual(photo.slice(25,29),[1,0,1,0]);
assert.deepEqual(photo.slice(35,41),[2,0,2,0,2,0]);
const france=aligned.slice();
for(const [k,m] of [[19,535],[25,1032],[31,48],[37,784]])france.splice(386+k,4,...stamp(base+7200+60*m));
const checkFrance=test(8,france);
assert.deepEqual(checkFrance.slice(25,29),[0,1,1,1]);
assert.deepEqual(checkFrance.slice(29,35),[0,2,0,1,0,2]);
assert.deepEqual(checkFrance.slice(35,41),[0,0,0,0,0,0]);
const overnight=france.slice();
const local=base+7200;
for(let i=0;i<8;i++)overnight.splice(342+44*i+4,4,...stamp(local+(i-1)*86400));
for(let i=0;i<24;i++)overnight.splice(7+i*14,4,...stamp(base+3600*(14+i)));
for(const [i,k,m] of [[0,37,48],[1,31,784],[1,37,1560],[2,31,2239],[2,37,3000]])
  overnight.splice(342+44*i+k,4,...stamp(local+m*60));
const expected=[1,0,1,1,1,0,1,0,0,0,1,0,1,1,0,0];
const compareAt=h=>check(8,parse(overnight.length,i=>overnight[i],true),i=>overnight[i],base+h*3600);
assert.deepEqual(compareAt(13).slice(51,67),expected);
assert.deepEqual(compareAt(14).slice(51,67),expected);
assert.deepEqual(compareAt(13).slice(20,22),[0,1]);
assert.deepEqual(compareAt(14).slice(20,22),[1,0]);
assert.deepEqual(checkFrance.slice(55,61),[0,0,0,1,1,0]);
overnight.splice(342+4,4,...stamp(local));
assert.equal(test(8,overnight),null);
for(let i=0;i<8;i++)overnight.splice(342+44*i+4,4,...stamp(local+(i+1)*86400));
assert.equal(test(8,overnight),null);
const sequence=f.slice();
for(let i=0;i<8;i++){
  const midnight=local+i*86400;
  for(const [k,h] of [[4,8],[19,9],[25,17],[31,14],[37,26]])
    sequence.splice(342+44*i+k,4,...stamp(midnight+h*3600));
}
assert.deepEqual(test(8,sequence).slice(67,83),[8,8,8,7,8,8,0,0,0,0,0,0,0,0,8,8]);
sequence.splice(342+37,4,...stamp(local+3600));
assert.deepEqual(test(8,sequence).slice(67,71),[8,7,7,7]);
assert.deepEqual(test(8,aligned).slice(88),[1,1]);
const localSequence=sequence.slice();
for(let i=0;i<8;i++){
  for(const [k,h] of [[4,7],[31,13],[37,25]])
    localSequence.splice(342+44*i+k,4,...stamp(base+i*86400+h*3600));
}
assert.deepEqual(test(8,localSequence).slice(83),[0,8,0,8,8,1,0]);
for(let i=0;i<8;i++){
  for(const [k,h] of [[4,7],[31,13],[37,25]])
    localSequence.splice(342+44*i+k,4,...stamp(base+(i-1)*86400+h*3600));
}
assert.deepEqual(test(8,localSequence).slice(83),[0,8,0,8,8,1,0]);
