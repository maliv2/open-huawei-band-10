// Count only FE01 weather frame lengths. Never read continuation payload bytes.
function weatherFrames() {
  let pending = null;
  return (h, n) => {
    const kind = h[3];
    if (h.length < 5 || h[0] !== 90 || h[1] * 256 + h[2] + 5 !== n || n < 8 || n > 512) {
      pending = null;
      return;
    }
    if (kind === 0 || kind === 1 || kind === 5) {
      pending = null;
      const i = kind === 0 ? 4 : 5;
      if (h.length < i + 2 || h[i] !== 15 || ![1, 8, 11].includes(h[i+1])) return;
      if (!kind) return [h[i+1], 1, n - 6];
      if (h[4] === 0 && n >= 9) pending = {cmd:h[i+1], flag:kind & 4, count:1, total:n-7};
      return;
    }
    if (!pending || ![2,3,6,7].includes(kind) || (kind & 4) !== pending.flag ||
        h[4] !== pending.count || pending.total + n - 7 > 16378) {
      pending = null;
      return;
    }
    pending.total += n - 7;
    pending.count++;
    if ((kind & 3) === 3) {
      const result = [pending.cmd, pending.count, pending.total];
      pending = null;
      return result;
    }
  };
}
if (typeof module !== "undefined") module.exports = weatherFrames;
