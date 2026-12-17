// Structural metadata for the observed 0F/0B size or bounded coastal comparison.
// Read tag and length bytes individually. Skip leaf values without reading them.
function tideShape(n, read, coastal = false) {
  if ((coastal ? n < 20 || n > 4096 : n !== 1021) || read(0) !== 0x81) return null;
  let nodes = 0;
  function list(start, end, depth) {
    if (depth > 6) throw Error();
    const fields = [];
    let pos = start;
    while (pos < end) {
      if (++nodes > 512 || end - pos < 2) throw Error();
      const tag = read(pos++);
      let size = read(pos++);
      if (size >= 128) {
        if (pos >= end) throw Error();
        const low = read(pos++);
        if (low >= 128) throw Error();
        size = (size & 127) * 128 + low;
        if (size < 128) throw Error();
      }
      if (pos + size > end) throw Error();
      const sub = tag >= 128 && size ? list(pos, pos + size, depth + 1) : [];
      fields.push([tag, size, sub]);
      pos += size;
    }
    return fields;
  }
  try { return list(0,n,0); } catch (_) { return null; }
}
if (typeof module !== 'undefined') module.exports = tideShape;
