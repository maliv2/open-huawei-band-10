# Huawei Band 10 Weather, Lunar & Coastal Tide Protocol

This document is the permanent, hardware-verified protocol reference for Huawei Band 10 weather, lunar details, and coastal tides. Every capability bit, command order, TLV tag, byte layout, and weather icon code below was verified against the official Huawei Health Android client (`17.0.11.300`, full 48-DEX audit), live BLE captures on a real Huawei Band 10 across six coastal and inland cities, and end-to-end hardware verification on iPhone + Huawei Band 10 (**Open Band 10 Beta 53**).

All values use Huawei's encrypted TLV framing (`5A` frame + AES-256-GCM envelope `7C/7D/7E`) over BLE service `0x0F` (weather) and `0x18` (GPS/location). Multi-byte integers are big-endian unless explicitly noted as little-endian IEEE-754 doubles (`18/07`). TLV lengths use big-endian 7-bit varint encoding.

---

## 1. Band 10 Reported Capabilities (Hardware Verified)

| Command | TX Payload | Band 10 RX | Meaning |
| --- | --- | --- | --- |
| `01/03` (`0x0F`) | `[01..0C]` | `01` × 12 | All 12 weather commands `0x01..0x0C` supported |
| `01/03` (`0x18`) | `[01..09]` | `01` × 9 | All 9 GPS/location commands `0x01..0x09` supported |
| `0F/02` | `01 00` | `01 01 FF` | Basic weather mask `0xFF`: bit 0 icon, bit 1 wind, bit 2 PM2.5, bit 3 low/high, bit 4 city, bit 5 current temp, bit 6 unit, bit 7 AQI |
| `0F/06` | `01 00` | `01 02 00 0F` | Extended weather mask `0x000F`: bit 0 obs time (`0x0C`), bit 1 source (`0x0E`), **bit 2 CN weather icons (`true`)**, **bit 3 expanded weather icons (`true`)** |
| `0F/0A` | `01 00` | `01 04 00 00 00 03` | Sky mask `0x00000003`: bit 0 sunrise/sunset/moonrise/moonset, bit 1 moon phase |
| `01/37` bit `47` | — | `true` (`caps[5] & 0x80`) | UV index (`0x0F`) in `0F/01` supported |
| `01/37` bit `192` | — | `false` (`caps[24] & 0x01`) | Extended weather extras (`0F/01` tags `10..12, 93` and `0F/08` hourly `06..08` / glow `A3`) are **not** supported on Band 10 |

---

## 2. Exact Session & Push Command Sequence

### Connection / Setup (`18/04`–`18/07`)
Run `01/03` for service `0x18` (`[4, 6, 7]`) in **all** connection modes (`.activate`, `.offline`, and `.session`). Never skip `.gpsSupport` during initial activation. After `01/35` completes:
1. Send `18/04`: `01 08 01 01 01 01 01 01 01 01 02 01 01` → Band replies `7F 04 000186A0`.
2. If Band sends `18/06` (`01 01 02`), reply `18/06` `7F 04 000186A0`.
3. Send `18/07` with current coordinates (`01`: 4B BE Unix timestamp, `02`: 8B **LE** IEEE-754 `Double` latitude, `03`: 8B **LE** IEEE-754 `Double` longitude).

### Weather Push Sequence
1. **First push of an authenticated session only:**
   - `0F/09`: `01 01 03` (weather push start — send unconditionally, ignore decline gracefully).
   - `0F/05`: `01 01 00` (`0x00` = °C, `0x01` = °F).
2. **Capability queries (2-byte payload `01 00`):**
   - `0F/02` (`01 00`) → `basic`
   - `0F/06` (`01 00`) → `extended`
   - `0F/0A` (`01 00`) → `sky`
3. **Current weather (`0F/01`)**
4. **Location coordinates (`18/07`)** — sent **immediately after `0F/01`** with the forecast city's `(latitude, longitude)` so Band 10 updates its internal lunar/location context.
5. **Hourly + Daily + Sun/Moon forecast (`0F/08`)**
6. **Coastal tides (`0F/0B`)**

---

## 3. Packet TLV Schemas

### `0F/01` — Current Weather
| Tag | Length | Encoding | Gate / Notes |
| --- | --- | --- | --- |
| `0x81` | var | Nested condition container | Contains `0x02` and/or `0x03` |
| `0x81 → 0x02` | `1` | `UInt8` weather icon | Gated by **`basic & 0x01`** (uses CN table when `extended & 0x04 != 0`, else global fallback) |
| `0x81 → 0x03` | `2` | `[windDir, windLevel]` | Gated by `basic & 0x02`. `windDir`: `0`=none, `1`=NE, `2`=E, `3`=SE, `4`=S, `5`=SW, `6`=W, `7`=NW, `8`=N. `windLevel`: Beaufort `0..17` |
| `0x85` | `6` | Nested daily bounds container | Gated by `basic & 0x08` |
| `0x85 → 0x06` | `1` | `Int8` low temp (°C) | Clamped so `low <= round(current)` |
| `0x85 → 0x07` | `1` | `Int8` high temp (°C) | Clamped so `high >= round(current)` |
| `0x08` | var | UTF-8 city name (`<= 120` B) | Gated by `basic & 0x10` |
| `0x09` | `1` | `Int8` current temp (°C) | Gated by `basic & 0x20` |
| `0x0A` | `1` | `0x00` (always °C) | Gated by `basic & 0x40`; display unit is controlled by `0F/05` |
| `0x0C` | `4` | `UInt32` BE Unix timestamp | Gated by `extended & 0x01` (observation / update time) |
| `0x0D` | `4` | `00 00 00 00` | Gated by `extended & 0x01` (included in iOS Huawei Health) |
| `0x0F` | `1` | `UInt8` UV index (`0..15`) | Gated by `01/37` bit `47` |

### `0F/08` — Hourly & Daily Forecast + Sun/Moon (694 B for 24 hours + 8 days)
- **`0x81` (Hourly container):** 24 × `0x82` entries (`12` bytes each on Band 10):
  - `0x03`: `UInt32` BE Unix timestamp (hourly)
  - `0x04`: `UInt8` weather icon
  - `0x05`: `Int8` temperature (°C)
  - *(Only when `01/37` bit 192 is set — `false` on Band 10: `0x06` rain %, `0x07` UV `0..15`, `0x08` apparent temp)*
- **`0x90` (Daily container):** 8 × `0x91` entries (`42` bytes each on Band 10):
  - `0x12`: `UInt32` BE Unix timestamp anchored to **07:00 local time** (`dayMidnight + 7 * 3600`)
  - `0x13`: `UInt8` weather icon
  - `0x14`: `Int8` daily high (°C)
  - `0x15`: `Int8` daily low (°C)
  - `0x16`: `UInt32` BE sunrise (minute-aligned, gated by `sky & 0x01`)
  - `0x17`: `UInt32` BE sunset (minute-aligned, gated by `sky & 0x01`)
  - `0x1A`: `UInt32` BE moonrise (minute-aligned, gated by `sky & 0x01`)
  - `0x1B`: `UInt32` BE moonset (minute-aligned, **paired following moonset `0 < moonset - moonrise < 24h`**, gated by `sky & 0x01`)
  - `0x1E`: `UInt8` moon phase `1..8` (gated by `sky & 0x02`):
    - `1` New, `2` Waxing Crescent, `3` First Quarter, `4` Waxing Gibbous, `5` Full, `6` Waning Gibbous, `7` Last Quarter, `8` Waning Crescent.

#### How Band 10 Displays Moon Illumination % and Lunar Cycle Day
Auditing all 48 DEX files of Huawei Health confirmed there is **no** separate BLE TLV tag for moon illumination percentage or lunar cycle day. Band 10 computes both values internally on-watch from:
- `0F/08` daily `0x1A` (moonrise), `0x1B` (paired moonset > moonrise), and `0x1E` (phase `1..8`),
- `01/05` watch clock + timezone offset, and
- `18/07` city coordinates.

### `0F/0B` — Coastal Tides (Critical TLV Child Order!)
- **Inland / no nearby coastal tide data:** `81 00` (2 bytes).
- **Coastal city:** `0x81` → one or more `0x82` station blocks.
  - **CRITICAL:** Inside `0x82`, **`0x84` (tide array) MUST appear BEFORE `0x03` (station name)**. Reversing them (`0x03` before `0x84`) causes Band 10 to reject or fail to render the tide graph.
  - `0x84`: up to 40 × `0x85` tide turning points (`13` bytes each):
    - `0x06`: `UInt32` BE Unix timestamp
    - `0x07`: `UInt8` tide type (`1` = Low tide, `2` = High tide)
    - `0x08`: `Int16` BE signed tide height in **centimetres** (`round(metres * 100)`)
  - `0x03`: UTF-8 station name truncated on valid Unicode scalar boundaries to **`<= 60` UTF-8 bytes**.
  - **Time window:** Start from yesterday (`daily.time[0] - 86400`, spanning 8 days, matching Open-Meteo Marine `past_days=1&forecast_days=7`) so Band 10's tide curve spans both before and after the current hour.

### `0F/04` — Band-Initiated Weather Refresh Request
- Band sends `0F/04` with `01 = 01` (automatic check), `01 = 02` (user pull-to-refresh on watch), or `7F = 0x000186AA`.
- Phone replies with **encrypted `0F/04` `7F 04 000186A0` (`Wire.ok`)** and immediately pushes fresh weather (or `0F/0C` if disabled/unavailable).

### `0F/0C` — Weather Error / Disabled Notice
- Payload: `81 03 02 01 <code: 0=network, 1=location, 2=disabled>`.

---

## 4. Official Weather Condition Codes (CN & Global Tables)

Band 10 reports `0F/06` bit 2 = `1`, so it uses the **CN** code table (`0..31, 53, 99`). When `0F/06` bit 2 = `0`, fall back to the **Global** table (`0..4, 6..8, 13, 15, 18, 19, 32..35, 99`).

| Code | Meaning | WMO Mapping (`cn = true`) | WMO Mapping (`cn = false`) |
| --- | --- | --- | --- |
| `0` (`0x00`) | Sunny / Clear | `0` | `0` |
| `1` (`0x01`) | Partly / Mostly Cloudy | `1, 2` | `1, 2` |
| `2` (`0x02`) | Overcast / Dreary | `3` | `3` |
| `3` (`0x03`) | Showers | `80` | `80` |
| `4` (`0x04`) | Thunderstorm | `95` | `95, 96, 99` |
| `5` (`0x05`) | Thunderstorm with Hail (CN) | `96, 99` | *(maps to `4`)* |
| `6` (`0x06`) | Sleet / Rain & Snow | — | — |
| `7` (`0x07`) | Light Rain / Drizzle | `51, 53, 55, 61` | `51, 53, 55, 61` |
| `8` (`0x08`) | Moderate Rain | `63, 81` | `63, 65, 81, 82` |
| `9` (`0x09`) | Heavy Rain (CN) | `65` | *(maps to `8`)* |
| `10` (`0x0A`) | Rainstorm (CN) | `82` | *(maps to `8`)* |
| `11` (`0x0B`) | Heavy Rainstorm (CN) | — | — |
| `12` (`0x0C`) | Severe Rainstorm (CN) | — | — |
| `13` (`0x0D`) | Snow Showers / Flurries | `85, 86` | `71, 77, 85, 86` |
| `14` (`0x0E`) | Light Snow (CN) | `71, 77` | *(maps to `13`)* |
| `15` (`0x0F`) | Moderate Snow | `73` | `73, 75` |
| `16` (`0x10`) | Heavy Snow (CN) | `75` | *(maps to `15`)* |
| `17` (`0x11`) | Blizzard (CN) | — | — |
| `18` (`0x12`) | Fog | `45, 48` | `45, 48` |
| `19` (`0x13`) | Freezing Rain / Drizzle | `56, 57, 66, 67` | `56, 57, 66, 67` |
| `20..25` | Duststorm, Light–Severe Rain transitions (CN) | — | — |
| `26..31` | Light–Blizzard Snow transitions, Dust, Sand, Sandstorm (CN) | — | — |
| `32..35` | Global expanded (`0F/06` bit 3): Ice, Hot, Cold, Windy | — | — |
| `53` (`0x35`) | Haze / Smog (CN; also used when PM2.5 > 200) | — | — |
| `99` (`0x63`) | Unknown / Default | default | default |

---

## 5. Regression Invariants

Do not violate these invariants when editing weather code on iOS or Linux:
1. **`0F/0B` child order:** Always emit `0x84` (tides) **before** `0x03` (station name), keep station name valid UTF-8 `<= 60` bytes, and start the marine turning-point window one day before `daily[0]` (`days = 8`).
2. **`18/07` location delivery:** Always include `.gpsSupport` in `.activate`, `.offline`, and `.session`, and send `18/07` immediately after `0F/01`.
3. **Manual send parity:** Manual **Send to band** actions must pass `marine` and `updatedAt` through the exact same `weather(...)` path as automatic refreshes.
4. **`0F/04` band refresh:** Treat `01=01`, `01=02`, and `7F=0x186AA` as refresh requests and reply with encrypted `Wire.ok` (`7F 04 000186A0`).
5. **Icon & range guards:** Gate `0F/01` icon (`02`) on `basic & 1` (selecting CN vs Global via `extended & 4`), clamp daily `[low, high]` around `round(current)`, clamp UV to `0..15`, and gate `0F/08` hourly extras (`06/07`) strictly on `01/37` bit `192`.
