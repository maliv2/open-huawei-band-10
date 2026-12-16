// Passively observe public CoreBluetooth calls. The host supplies the ObjC bridge.
// Never export NSData, addresses, names, arguments, keys or message contents.
function header(data) {
  if (data.length < 6 || data[0] !== 0x5a) return null;
  const size = 5 + data[1] * 256 + data[2];
  const kind = data[3];
  if (size < 8 || size > 16384 || ![0, 1, 5].includes(kind)) return null;
  if (kind && (data.length < 7 || data[4] !== 0 || size < 9)) return null;
  const i = kind ? 5 : 4;
  return [data[i], data[i + 1], size];
}

function observe(ObjC) {
  if (!ObjC.available) throw new Error("ObjC");
  function inspect(direction, characteristic, value) {
    try {
      if (characteristic.isNull() || value.isNull()) return;
      const ch = new ObjC.Object(characteristic);
      if (ch.UUID().UUIDString().toString() !== (direction === "TX" ? "FE01" : "FE02")
          || ch.service().UUID().UUIDString().toString() !== "FE86") return;
      const data = new ObjC.Object(value);
      const n = Number(data.length());
      if (n < 6) return;
      const bytes = data.bytes();
      if (bytes.readU8() !== 0x5a) return;
      const width = bytes.add(3).readU8() === 0 ? 6 : 7;
      if (n < width) return;
      const result = header(new Uint8Array(bytes.readByteArray(width)));
      if (!result) return;
      send([direction, ...result]);
      // Only the clear, single 7F/04 result TLV on fixed-size weather replies.
      if (direction === "RX" && width === 6 && n === 14 && result[2] === 14 &&
          result[0] === 15 && [1, 5, 8, 9, 11, 12].includes(result[1]) &&
          bytes.add(6).readU8() === 127 && bytes.add(7).readU8() === 4) {
        const code = new DataView(bytes.add(8).readByteArray(4)).getUint32(0);
        send(["status", result[1], code]);
      }
    } catch (_) { send(["error"]); }
  }
  Interceptor.attach(ObjC.classes.CBPeripheral["- writeValue:forCharacteristic:type:"].implementation, {
    onEnter(args) { inspect("TX", args[3], args[2]); }
  });
  // RX means the app read the characteristic, not necessarily one unique radio packet.
  Interceptor.attach(ObjC.classes.CBCharacteristic["- value"].implementation, {
    onEnter(args) { this.ch = args[0]; },
    onLeave(value) { inspect("RX", this.ch, value); }
  });
  send(["ready"]);
}
if (typeof module !== "undefined") module.exports = header;
else observe(bridge);
