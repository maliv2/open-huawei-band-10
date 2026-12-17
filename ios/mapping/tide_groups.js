// Only return counts for recognized 0F/0B groups. Skip 03 content completely.
function tideGroups(shape, read, testDay = null) {
  if (!shape || shape.length !== 1 || shape[0][0] !== 129) return null;
  const groups = shape[0][2];
  if (!groups.length || groups.length > 8) return null;
  const width = n => n < 128 ? 2 : 3;
  let pos = width(shape[0][1]);
  const offsets = [];
  for (const [tag,size,fields] of groups) {
    if (tag !== 130 || fields.length !== 2 || fields[0][0] !== 3 || fields[1][0] !== 132) return null;
    const length = fields[0][1], entries = fields[1][2];
    if (!length || length>128 || !entries.length || entries.length>64) return null;
    if (!entries.every(e=>JSON.stringify(e)==='[133,13,[[6,4,[]],[7,1,[]],[8,2,[]]]]')) return null;
    const start = pos + width(size) + width(length) + length + width(fields[1][1]);
    offsets.push([start,length,entries.length]);
    pos += width(size) + size;
  }
  const stats = offsets.map(()=>[0,0,0,0]);
  const days = offsets.map(([start,length,count],index)=>{
    const result = new Set();
    for (let i=0;i<count;i++) {
      const p = start + 15*i + 4;
      const stamp = ((read(p)*256+read(p+1))*256+read(p+2))*256+read(p+3);
      if (testDay !== null) {
        const raw = read(p+9)*256+read(p+10);
        const cm = raw >= 32768 ? raw-65536 : raw;
        for (const [k,hours] of [1,3].entries()) {
          if (Math.floor((stamp+hours*3600)/86400) === testDay) {
            stats[index][2*k]++;
            if (Math.abs(cm)>=100) stats[index][2*k+1]++;
          }
        }
      }
      result.add(Math.floor((stamp+10800)/86400));
    }
    return result;
  });
  return offsets.map(([,length,count],i)=>[
    length,count,days[i].size,[...days[i]].filter(day=>days[0].has(day)).length,
    ...(testDay===null ? [] : stats[i])
  ]);
}
if (typeof module !== 'undefined') module.exports = tideGroups;
