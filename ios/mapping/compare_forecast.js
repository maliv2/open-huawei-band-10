// Offline Saint-Malo case. Compile the existing Swift encoder with synthetic weather.
// No Bluetooth, saved forecasts or capture files are used.
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
const {execFileSync}=require('node:child_process');
const check=require('./moon_checks.js');
const shape=require('./tide_shape.js');
const section=(file,start,end)=>{
  const src=fs.readFileSync(path.join(__dirname,'..',file),'utf8');
  const a=src.indexOf(start), b=src.indexOf(end,a);
  if(a<0 || b<a)throw Error('Review Swift section: '+start);
  return src.slice(a,b);
};
const swift=`
import Foundation
typealias Bytes = [UInt8]
enum BandError: Error { case packet, unsupported }
func label(_ key:String)->String { key }
${section('Sources/Bluetooth/BandWire.swift','enum Wire {','  // Matches iOS link-parameter')}
}
${section('Sources/Health/Health.swift','struct City:', 'struct MarineReport:')}
${section('Sources/Health/Health.swift','enum Lunar {','struct LiveReading {')}
let city = City(id: 0, name: "Saint-Malo", country: nil, admin1: nil, latitude: 48.65, longitude: -2.02)
let day: UInt32 = 1797462000
let dates = (0..<8).map { day + UInt32($0)*86400 }
let times = (0..<48).map { day + UInt32($0)*3600 }
let following = dates.map { Lunar.events(Int($0)+86400, city).1 }
print(String(decoding:try JSONEncoder().encode(following),as:UTF8.self))
for hour: UInt32 in [11,12] {
  let f = Forecast(utc_offset_seconds: 3600,
    current: .init(time: day+hour*3600, temperature_2m: 8, weather_code: 0),
    hourly: .init(time: times, temperature_2m: Array(repeating: 8,count:48),weather_code: Array(repeating: 0,count:48)),
    daily: .init(time: dates, sunrise: dates.map{$0+535*60}, sunset: dates.map{$0+1032*60},
      temperature_2m_min: Array(repeating: 7,count:8),temperature_2m_max: Array(repeating: 11,count:8),
      weather_code: Array(repeating: 0,count:8)))
  let packet = try f.forecastPacket(basic:255,extended:7,sky:3,capabilities:[],location:city)
  print(String(decoding:try JSONEncoder().encode(packet),as:UTF8.self))
}
`;
const data=execFileSync('swift',['-'],{input:swift,encoding:'utf8'}).trim().split('\n');
const following=JSON.parse(data.shift());
if(data.length!==2)throw Error('Expected two simulated updates');
for(const [i,line] of data.entries()){
  const bytes=JSON.parse(line);
  const read=k=>bytes[k];
  const checks=check(8,shape(bytes.length,read,true),read,1797462000+(11+i)*3600);
  if(!checks)throw Error('Unrecognized forecast, bytes='+bytes.length);
  assert.equal(bytes.length,694);
  assert.deepEqual([checks[53],checks[75],checks[67],checks[68],checks[69]],[1-i,8,8,8,8]);
  // Counterfactual on a copy only. Never write these bytes to a device.
  const copy=Buffer.from(bytes);
  for(const [j,set] of following.entries()){
    if(!Number.isInteger(set))throw Error('Missing set in the synthetic case');
    copy.writeUInt32BE(set,342+44*j+37);
  }
  const shifted=check(8,shape(copy.length,k=>copy[k],true),k=>copy[k],1797462000+(11+i)*3600);
  console.log({sourceHourFrance:11+i,bytes:bytes.length,firstHour14Turkey:checks[53],
    dateAt07France:checks[75],riseOnDate:checks[67],setNextDay:checks[68],
    riseBeforeSet:checks[69],phase04Today:checks[18],
    simulatedFollowingSet:{riseBeforeSet:shifted[69],beforeNextRise:shifted[70],
      firstSetNearReference:shifted[57],
      minutesFromReference:Math.round((following[0]-1797462000)/60-1560)}});
}
