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

function stageLabel(values, index, format) {
  const minutes = values && Array.isArray(values.stages) ? values.stages[index] : null
  return valid(minutes, 1500) ? label("sleep", minutes, format) : "–"
}

function stageShares(values) {
  const durations = stages.map((_, index) => {
    const n = values && Array.isArray(values.stages) ? values.stages[index] : null
    return valid(n, 1500) ? n : 0
  })
  const total = durations.reduce((sum, n) => sum + n, 0)
  return durations.map(n => total ? n / total : 0)
}
