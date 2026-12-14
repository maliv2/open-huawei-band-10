const assert = require("node:assert/strict")
const fs = require("node:fs")
const vm = require("node:vm")
const model = {}
vm.runInNewContext(fs.readFileSync(__dirname + "/mali.band-panel/Model.js", "utf8"), model)
const format = (n, places) => n.toFixed(places)
assert.equal(model.label("sleep", 425, format), "7:05")
assert.equal(model.label("steps", 12600, format), "12.6k")
assert.equal(model.label("oxygen", 98, format), "98%")
assert.equal(model.reading(undefined, "steps"), null)
assert.equal(model.reading({heart: [72, "<img src='a'>"]}, "heart"), null)
assert.equal(model.reading({heart: ["<b>1</b>", "2026-12-14"]}, "heart"), null)
assert.equal(model.reading({steps: 42, day: "<b>today</b>"}, "steps"), null)
assert.equal(model.reading({oxygen: [101, "2026-12-14"]}, "oxygen"), null)
assert.equal(model.reading({day: "2026-12-14", steps: 0}, "steps").n, 0)
assert.equal(model.parse("bad").values, undefined)
assert.equal(model.valid("<b>1</b>", 100), false)

const active = model.visibleStages({stages:[180,120,60,null,0]})
assert.deepEqual(Array.from(active, stage => stage.key), ["light","deep","rem"])
assert.deepEqual(Array.from(active, stage => stage.share), [1/2,1/3,1/6])
const sparse = model.visibleStages({stages:[null,0,65,5,10]})
assert.deepEqual(Array.from(sparse, stage => [stage.key, stage.index, stage.minutes]),
  [["rem",2,65],["awake",3,5],["nap",4,10]])
assert.equal(model.visibleStages({stages:[0,null,-1,"30",1501]}).length, 0)
assert.equal(model.visibleStages(null).length, 0)

for (const key of ["heart", "stress"]) assert.equal(model.canMeasure(key), true)
for (const key of ["oxygen", "sleep", "steps", "calories", "other"]) assert.equal(model.canMeasure(key), false)

// BandData.qml uses the same parser for runtime snapshots and the Turkish catalog.
const snapshot = JSON.stringify({values: {heart: [72, "2026-12-14 09:15"]}})
const parsed = model.parse(snapshot.padEnd(2048))
assert.equal(model.reading(parsed.values, "heart").n, 72)
for (const raw of [snapshot.padEnd(2049), "[]", "null", "true", "42"]) {
  assert.deepEqual(Object.keys(model.parse(raw)), [])
}

const plugin = __dirname + "/mali.band-panel"
const manifest = JSON.parse(fs.readFileSync(plugin + "/manifest.json", "utf8"))
assert.ok(fs.statSync(plugin + "/" + manifest.entryPoints.barWidget).isFile())
const en = JSON.parse(fs.readFileSync(plugin + "/i18n/en.json", "utf8"))
const tr = model.parse(fs.readFileSync(plugin + "/i18n/tr.json", "utf8"))
assert.deepEqual(Object.keys(tr).sort(), Object.keys(en).sort())
const required = vm.runInNewContext('[...stages, ...keys.map(key => key + "Short")]', model)
for (const catalog of [en, tr]) {
  for (const key of [...required, "app", "connected", "offline"]) {
    assert.ok(catalog[key]?.trim(), "Missing panel translation: " + key)
  }
}
