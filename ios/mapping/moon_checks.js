// Recognize the observed weather layouts before testing any values.
// Only aggregate predicates leave the device. Ignore city and weather values.
function moonChecks(cmd, shape, read, now) {
  const leaf = (tag,n)=>[tag,n,[]];
  const eq = expected=>JSON.stringify(shape)===JSON.stringify(expected);
  const u32 = p=>((read(p)*256+read(p+1))*256+read(p+2))*256+read(p+3);
  if (cmd===1) {
    const n=shape?.[2]?.[1];
    if (!n || n>96 || !eq([[129,7,[leaf(2,1),leaf(3,2)]],[133,6,[leaf(6,1),leaf(7,1)]],
        leaf(8,n),leaf(9,1),leaf(10,1),leaf(12,4),leaf(13,4),leaf(15,1)])) return null;
    const c=u32(27+n), d=u32(33+n);
    return [Number(Math.abs(c-now)<3600),Number(Math.abs(d-now)<3600),
      Number(d===0),Number(d===c),Number(d===10800),Number(d===180),
      Number(d>c && d-c<=86400),Number(d<c && c-d<=86400)];
  }
  if(cmd!==8)return null;
  const hour=[130,12,[leaf(3,4),leaf(4,1),leaf(5,1)]];
  const day=[145,42,[leaf(18,4),leaf(19,1),leaf(20,1),leaf(21,1),
    leaf(22,4),leaf(23,4),leaf(26,4),leaf(27,4),leaf(30,1)]];
  if(!eq([[129,336,Array(24).fill(hour)],[144,352,Array(8).fill(day)]]))return null;
  const phases=[], dates=[], events=[];
  for(let i=0;i<8;i++){
    const p=342+44*i;
    dates.push(u32(p+4));
    events.push(u32(p+31),u32(p+37));
    phases.push(read(p+43));
  }
  // Compare the four photo labels at minute resolution, across all eight days.
  const base = Date.UTC(2026,11,17)/1000 - 10800;
  const match = (offset,minute) => dates.findIndex((_,i)=>
    Math.floor((u32(342+44*i+offset)-base)/60)===minute)+1;
  const today = dates.findIndex(x=>x>=base && x<base+86400);
  // These references only apply to 17 December and a unique daily row.
  if(today<0 || dates.filter(x=>x>=base && x<base+86400).length!==1)return null;
  const phase = phases[today];
  const hours = Array.from({length:24},(_,i)=>u32(7+14*i));
  const currentHour = Math.floor(now/3600);
  // Compare the two pairs independently. A zone shift cannot change daylight duration.
  const pairs = [];
  const offset = 342 + 44 * today;
  const [rise,set,a,b] = [19,25,31,37].map(k=>u32(offset+k));
  const duration = Math.abs(set-rise)/60;
  for(const zone of [1,3,0]) {
    const near=(t,m,margin)=>{
      const delta=Math.abs((Math.floor(t/60)+zone*60)%1440-m);
      return Number(Math.min(delta,1440-delta)<=margin);
    };
    pairs.push(near(rise,498,1)+near(set,1068,1),
      near(rise,535,5)+near(set,1032,5),
      near(a,784,1)+near(b,44,1),near(a,44,1)+near(b,784,1),
      near(a,784,10)+near(b,48,10),near(a,48,10)+near(b,784,10));
  }
  // Compare full dates, including the set following the afternoon rise.
  const france = base + 7200;
  const nearEvent = (t,m)=>Number(Math.abs(t-france-m*60)<=600);
  const next = today<7 ? 342+44*(today+1) : null;
  const anchors = [
    Number(dates[today]===france), Number(dates[today]===france+43200),
    Number(hours[0]===base+14*3600),
    Number(hours.every(x=>x%3600===0)),
    nearEvent(a,784), nearEvent(b,48), nearEvent(b,1440+120),
    nearEvent(b,784), nearEvent(a,48), nearEvent(a,1440+120),
    Number(next!==null && nearEvent(u32(next+31),1440+799)),
    Number(next!==null && nearEvent(u32(next+37),1440+120)),
    Number(today>0 && nearEvent(u32(offset-44+37),48)),
    Number(dates.every((x,i)=>x===dates[0]+86400*i)),
    Number(dates[today]===base+8*3600),
    Number(dates[today]===base+18*3600)
  ];
  // Compare all eight rows without exporting individual times.
  const rows=dates.map((date,i)=>{
    const midnight=france+86400*(i-today);
    const [up,down]=events.slice(2*i,2*i+2);
    return {date,midnight,up,down};
  });
  const count=predicate=>rows.filter(predicate).length;
  const series=[
    count(r=>r.up>=r.midnight && r.up<r.midnight+86400),
    count(r=>r.down>=r.midnight+86400 && r.down<r.midnight+172800),
    count(r=>r.down>r.up && r.down-r.up<86400),
    count((r,i)=>i<7 && r.down<rows[i+1].up),
    count(r=>r.up%60===0 && r.down%60===0),
    count(r=>r.date===r.midnight+3600*8),
    count(r=>r.date===r.midnight+3600*18),
    count(r=>r.date===r.midnight+3600*6),
    count(r=>r.date===r.midnight+3600*7),
    count(r=>r.date===r.midnight+3600*14),
    count(r=>r.date===r.midnight+3600*15),
    count(r=>r.date===r.midnight+3600*16),
    count(r=>r.date===r.midnight+3600*20),
    count(r=>r.date===r.midnight+3600*23),
    count((r,i)=>r.up>u32(342+44*i+19) && r.up<u32(342+44*i+25)),
    count((r,i)=>r.down>u32(342+44*i+25))
  ];
  const localSeries = [
    ...[6,7,9].map(h=>count((r,i)=>r.date===base+86400*(i-today)+h*3600)),
    count((r,i)=>r.up>=base+(i-today)*86400 && r.up<base+(i-today+1)*86400),
    count((r,i)=>r.down>=base+(i-today+1)*86400 && r.down<base+(i-today+2)*86400),
    Number(Math.abs(a-base-784*60)<=600),
    Number(Math.abs(b-base-44*60)<=600)
  ];
  return [phases.filter(x=>x>=1&&x<=8).length,
    phases.filter((x,i)=>x===9+i).length,
    phases.filter((x,i)=>i&&x===phases[i-1]+1).length,
    Number(phases[0]===3),Number(phases[0]===9),
    events.filter(x=>Math.abs(x-now)<10*86400).length,
    dates.filter(x=>(x+10800)%86400===0).length,
    dates.filter(x=>x%86400===0).length,
    dates.filter((x,i)=>i&&x-dates[i-1]===86400).length,
    new Set(phases).size,
    match(19,498),match(25,1068),match(31,784),match(37,44),
    match(31,44),match(37,784),today+1,
    Number(phase===3),Number(phase===4),Number(phase===2),
    Number(Math.floor(hours[0]/3600)===currentHour),
    Number(Math.floor(hours[0]/3600)===currentHour+1),
    Number(today>=0 && Math.abs(dates[today]-now)<3600),
    Number(today>=0 && (dates[today]+10800)%86400===43200),
    Number(hours.every((h,i)=>!i || h-hours[i-1]===3600)),
    Number(Math.abs(duration-570)<=2),Number(Math.abs(duration-497)<=5),
    Number(rise<set),Number(a<b),...pairs,
    Number(today>=0 && dates[today]===hours[0]),
    Number(today>=0 && dates[today]%3600===0),
    Number(today>=0 && dates[today]%86400===43200),
    Number(today>=0 && (dates[today]+10800)%86400===86399),...anchors,...series,...localSeries];
}
if(typeof module!=='undefined')module.exports=moonChecks;
