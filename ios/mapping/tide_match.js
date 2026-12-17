// Compare only the observed coastal layouts against the four visible markers.
// No names, timestamps, heights or other source values leave the comparison.
function compareTide(shape, read) {
  const french = shape?.[0]?.[1] === 543;
  const count = french ? 35 : 33;
  const one = shape?.[0]?.[1] === 510;
  const expected = [[129,french ? 543 : one ? 510 : 1018,(french ? [10] : one ? [7] : [7,5]).map(n => [130,5+15*count+n,[
    [3,n,[]], [132,15*count,Array(count).fill([133,13,[[6,4,[]],[7,1,[]],[8,2,[]]]])]
  ]])]];
  if (JSON.stringify(shape) !== JSON.stringify(expected)) return null;
  const reference = french ? [[3,48,259],[9,55,-260],[16,0,285],[22,11,-309]] : [[2,28,-1],[8,28,4],[15,13,-4],[21,54,3]];
  return (french ? [21] : one ? [18] : [18,526]).map(start => {
    const rows = Array.from({length:count}, (_,i) => {
      const p = start + i*15;
      const stamp = [4,5,6,7].map(k=>read(p+k));
      const value = [read(p+13),read(p+14)];
      return {stamp, kind:read(p+10), value};
    });
    const uint = (bytes, le) => (le ? bytes.slice().reverse() : bytes).reduce((a,b)=>256*a+b,0);
    const results = {};
    for (const little of [false,true]) {
      const times = rows.map(r=>uint(r.stamp,little));
      for (const zone of [3,1,0,-3]) {
        const indices = reference.map(([h,m])=>times.findIndex(t=>
          Math.floor(t/60)===Date.UTC(2026,11,17,h-zone,m)/60000));
        const count = indices.filter(i=>i>=0).length;
        if (!count) continue;
        const score = {minutes:count};
        const hits = fn=>indices.reduce((sum,j,i)=>sum+Number(j>=0 && fn(rows[j],i)),0);
        for (const low of [0,1,2]) for (const high of [0,1,2]) {
          if (low===high) continue;
          const n = hits((r,i)=>r.kind===((i%2===1)!==french ? high : low));
          if (n===count) score['low'+low+'high'+high]=n;
        }
        for (const le of [false,true]) for (const scale of [1,10,100]) {
          for (const mode of ['signed','signbit','bias']) {
            const n = hits((r,i)=>{
              const u=uint(r.value,le);
              const v=mode==='signed' ? (u>=32768?u-65536:u) :
                mode==='signbit' ? (u>=32768?32768-u:u) : u-32768;
              return v===reference[i][2]*scale;
            });
            if (n) score[(le?'LE':'BE')+mode+'x'+scale]=n;
          }
        }
        results[(little?'LE':'BE')+'UTC'+zone]=score;
      }
    }
    return results;
  });
}
if (typeof module !== 'undefined') module.exports = compareTide;
