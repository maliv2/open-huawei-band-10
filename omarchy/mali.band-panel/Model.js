function parse(raw) {
  try {
    const data = raw.length <= 2048 && JSON.parse(raw)
    if (data && typeof data === "object" && !Array.isArray(data)) return data
  } catch (_) {}
  return {}
}

function valid(n, limit) {
  return Number.isInteger(n) && n >= 0 && n <= limit
}

function reading(values, key) {
  if (!values) return null
  const sample = values[key]
  const limits = { heart: 250, stress: 99, sleep: 1500, oxygen: 100, steps: 999999, calories: 99999 }
  const daily = key === "steps" || key === "calories"
  if (!daily && !Array.isArray(sample)) return null
  const n = daily ? sample : sample[0]
  const stamp = daily ? values.day : sample[1]
  if (!valid(n, limits[key]) || (!daily && !n)) return null
  if (typeof stamp !== "string" || !/^\d{4}-\d\d-\d\d( \d\d:\d\d)?$/.test(stamp)) return null
  return { n: n, stamp: stamp }
}

function label(key, n, format) {
  if (key === "sleep") return format(Math.floor(n / 60)) + ":" + (n % 60 < 10 ? format(0) : "") + format(n % 60)
  if (n >= 10000) return format(n / 1000, n >= 100000 ? 0 : 1) + "k"
  return format(n) + (key === "oxygen" ? "%" : "")
}

const keys = ["heart", "stress", "oxygen", "sleep", "steps", "calories"]
const icons = ["󰋑", "󰧑", "󰖌", "󰖔", "󰽒", "󰈸"]
const stages = ["light", "deep", "rem", "awake", "nap"]

function visibleStages(values) {
  if (!values || !Array.isArray(values.stages)) return []
  const active = stages.map((key, index) => ({ key, index, minutes: values.stages[index] }))
    .filter(stage => valid(stage.minutes, 1500) && stage.minutes > 0)
  const total = active.reduce((sum, stage) => sum + stage.minutes, 0)
  for (const stage of active) stage.share = stage.minutes / total
  return active
}

function canMeasure(key) {
  return key === "heart" || key === "stress"
}
