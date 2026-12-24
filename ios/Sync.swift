import Foundation

enum OperationContext: Equatable {
  case device, sync, measurement, alarms, faces, weather, display, notification, profile, zones,
    backup, clock, find
  case setting(String, Bool)
  func requestedValue(for id: String) -> Bool? {
    if case .setting(let active, let value) = self, active == id { return value }
    return nil
  }
}
enum SyncFailure: Error, Equatable {
  case timeout
  case declined(Int)
  case noSignal
}
enum Category: String, CaseIterable {
  case activity, sleep, trueSleep, stress, workouts
  var title: String {
    switch self {
    case .activity: return label("Activity · 24 hours", "Aktivite · 24 saat")
    case .sleep: return label("Basic sleep · 48 hours", "Temel uyku · 48 saat")
    case .trueSleep: return label("TruSleep · 7 days", "TruSleep · 7 gün")
    case .stress: return label("Stress · 7 days", "Stres · 7 gün")
    case .workouts: return label("Workouts · 30 days", "Antrenmanlar · 30 gün")
    }
  }
}

// Packet definitions follow Gadgetbridge Weather, FitnessData and Notifications (NOTICE).
enum WeatherIssue: UInt8 {
  case network = 0, location = 1, disabled = 2
  var payload: Bytes { Wire.tlv(0x81, [2, 1, rawValue]) }
}

enum MonitorAlert: UInt8, CaseIterable {
  case highPulse = 0x1d, lowPulse = 0x22, lowOxygen = 0x25

  var title: String {
    switch self {
    case .highPulse: return label("High heart rate", "Yüksek nabız")
    case .lowPulse: return label("Low heart rate", "Düşük nabız")
    case .lowOxygen: return label("Low SpO₂", "Düşük SpO₂")
    }
  }

  var choices: [Int] {
    switch self {
    case .highPulse: return [0, 100, 110, 120, 130, 140, 150]
    case .lowPulse: return [0, 40, 45, 50, 60]
    case .lowOxygen: return [0, 75, 80, 85, 90, 92]
    }
  }

  // Band firmware support for 60 bpm and 92% needs hardware verification.
  // These are display defaults only. Only an explicit selection writes to the band.
  var defaultValue: Int {
    switch self {
    case .highPulse: return 100
    case .lowPulse: return 60
    case .lowOxygen: return 92
    }
  }

  func selectionText(_ saved: Int?) -> String {
    if let saved, choices.contains(saved) { return display(saved) }
    return display(defaultValue) + label(" (default)", " (varsayılan)")
  }

  func display(_ value: Int) -> String {
    if value == 0 { return label("Off", "Kapalı") }
    return String(value) + (self == .lowOxygen ? "%" : label(" bpm", " atım/dk"))
  }

  func payload(_ value: Int) throws -> Bytes {
    guard choices.contains(value) else { throw BandError.packet }
    return value == 0 ? [1, 1, 0] : [1, 1, 1, 2, 1, UInt8(value)]
  }
}

struct BandSetting: Identifiable {
  static var notifications: BandSetting {
    BandSetting(label("Sync phone notifications", "Telefon bildirimlerini eşitle"), 2, 4)
  }
  let title: String
  let service: UInt8
  let command: UInt8
  var id: String { "\(service)/\(command)" }
  init(_ title: String, _ service: UInt8, _ command: UInt8) {
    self.title = title
    self.service = service
    self.command = command
  }
  static var all: [BandSetting] {
    [
      BandSetting("TruSleep", 7, 22),
      BandSetting(label("Automatic heart rate", "Otomatik nabız"), 7, 23),
      BandSetting(label("Mute when not worn", "Takılı değilken sessize al"), 2, 8),
      BandSetting(label("Automatic stress", "Otomatik stres"), 32, 9),
      BandSetting(label("Automatic SpO₂", "Otomatik SpO₂"), 7, 36),
      BandSetting(label("Raise to wake", "Kaldırınca uyandır"), 1, 9),
      BandSetting(label("Disconnect alert", "Bağlantı kesilme uyarısı"), 11, 3),
      BandSetting(label("Activity reminder · 08–22", "Hareket hatırlatıcısı · 08–22"), 7, 7),
    ]
  }
  // HRV feature baseline expected by Huawei's 0x20/0x09 (32/9) stress model.
  // Indices 0..4 and 6..9 use Huawei's population means; index 5 (mean/mode RR in ms,
  // valid 300...1500, dominant weight -0.8153, std 130.6149) uses a resting 70 bpm (857.1 ms)
  // baseline so resting/sleep readings around 53-60 bpm do not clamp to TruRelax's floor of 15.
  static let stressBaseline: [Float] = [
    19.381, 5.5442, 184.1779, 33.4873, 32.975, 857.1, 0.4318, 147.9991, 208.3242, 37.636, 0, 0,
  ]
  static func stressCalibration(
    score: UInt8, meanRR: Float? = nil, timestamp: UInt32 = UInt32(Date().timeIntervalSince1970)
  ) -> Bytes {
    var features = stressBaseline
    if let meanRR { features[5] = min(1500, max(300, meanRR)) }
    let bytes = features.flatMap { Wire.big($0.bitPattern) }
    return [1, 1, 1, 2, 1, min(99, max(1, score))] + Wire.tlv(3, bytes)
      + Wire.tlv(4, Wire.big(timestamp))
  }
  func data(_ on: Bool) -> Bytes {
    let value: UInt8 = on ? 1 : 0
    if service == 2 && command == 4 { return Wire.tlv(129, [2, 1, value, 3, 1, value]) }
    if service == 2 && command == 8 { return [1, 1, on ? 0 : 1] }
    if service == 32 {
      guard on else { return [1, 1, 2] }
      return Self.stressCalibration(score: 45)
    }
    return command == 7
      ? Wire.tlv(129, [2, 1, value, 3, 1, 60, 4, 2, 8, 0, 5, 2, 22, 0, 6, 1, 127]) : [1, 1, value]
  }
}

// One encrypted exchange at a time. File transfers may deliver multiple
// notifications in one CoreBluetooth callback, before the awaiting task resumes.
@MainActor final class BandSync {
  var liveReadingSaved = false
  unowned let band: DirectBand
  init(_ band: DirectBand) { self.band = band }
  private var expected: (UInt8, UInt8)?
  private var buffered = [(UInt8, Bytes)]()
  private var waiting: CheckedContinuation<Bytes, Error>?
  private var timer: Timer?
  private var cancelled = false
  private var streamError: Error?
  private var blockTimeout: Double = 12
  private(set) var partial = [Sample]()
  func describe(_ error: Error) -> String {
    let stage = expected.map { String(format: " · %02X/%02X", $0.0, $0.1) } ?? ""
    let reason: String
    switch error {
    case SyncFailure.timeout: reason = label("Timed out", "Zaman aşımı")
    case SyncFailure.noSignal:
      reason = label(
        "No usable signal. Keep your wrist still.", "Geçerli sinyal yok. Bileğini sabit tut.")
    case SyncFailure.declined(let code):
      reason =
        (code == 125002 ? label("No signal", "Sinyal yok") : label("Declined", "Reddedildi"))
        + String(format: " · %08X", code)
    case BandError.unsupported: reason = label("Not supported", "Desteklenmiyor")
    case BandError.packet: reason = label("Unexpected reply", "Beklenmeyen yanıt")
    case is CancellationError: reason = label("Interrupted", "Kesildi")
    default: return label("Could not complete operation", "İşlem tamamlanamadı")
    }
    return reason + stage
  }
  private var measuring = false
  private var uploading = false
  private(set) var clearBlocks = false

  func expects(_ service: UInt8, _ command: UInt8) -> Bool {
    if uploading {
      return service == 40 && (1...8).contains(command)
        || service == 39 && (command == 5 || command == 9)
    }
    guard let expected, expected.0 == service else { return false }
    return (measuring && service == 25 && command == 1) || expected.1 == command
      || (service == 44 && expected.1 == 1 && command == 7)
  }
  func receive(_ cmd: UInt8, _ data: Bytes) {
    if uploading {
      let packet = [cmd] + data
      if let waiting {
        timer?.invalidate()
        self.waiting = nil
        waiting.resume(returning: packet)
      } else if buffered.count < 32 {
        buffered.append((0, packet))
      } else {
        cancel()
      }
      return
    }
    if measuring && cmd == 1 {
      if let f = try? Wire.fields(data), let code = Wire.integer(f[127]), code != 100000 {
        reject(SyncFailure.declined(code))
      }
      return
    }
    if let waiting, expected?.1 == cmd {
      timer?.invalidate()
      self.waiting = nil
      waiting.resume(returning: data)
    } else if buffered.count < 512 {
      buffered.append((cmd, data))
    } else {
      cancel()
    }
  }
  func reject(_ error: Error = BandError.packet) {
    timer?.invalidate()
    if measuring { streamError = error }
    waiting?.resume(throwing: error)
    waiting = nil
  }
  func cancel() {
    stopMeasurement()
    cancelled = true
    reject()
  }
  func ensureActive() throws {
    guard !cancelled && band.operation === self && band.ready else { throw CancellationError() }
  }
  private func read(_ service: UInt8, _ cmd: UInt8, timeout: Double? = nil) async throws -> Bytes {
    try ensureActive()
    if measuring, let streamError { throw streamError }
    expected = (service, cmd)
    if uploading && !buffered.isEmpty { return buffered.removeFirst().1 }
    if let index = buffered.firstIndex(where: { $0.0 == cmd }) {
      return buffered.remove(at: index).1
    }
    return try await withCheckedThrowingContinuation { continuation in
      waiting = continuation
      timer = mainTimer(
        withTimeInterval: timeout ?? (uploading ? (cmd == 255 ? 6 : 30) : cmd == 7 ? 30 : 12),
        repeats: false
      ) { [weak self] _ in self?.reject(SyncFailure.timeout) }
    }
  }
  func ask(_ service: UInt8, _ cmd: UInt8, _ bytes: Bytes) async throws -> Fields {
    try ensureActive()
    buffered.removeAll()
    expected = (service, cmd)
    try band.send(service, cmd, bytes)
    let fields = try Wire.fields(
      await read(service, cmd, timeout: service == 32 && cmd == 9 ? 3 : nil))
    try ensureActive()
    if fields[127] != nil && Wire.integer(fields[127]) != 100000 {
      if service == 39 && (cmd == 3 || cmd == 8) && Wire.integer(fields[127]) == 0 { return fields }
      if service == 15 && cmd == 9 && Wire.integer(fields[127]) == 0x186a3 { return fields }
      if service == 44 && cmd == 1 && Wire.integer(fields[127]) == 0x23281 { return fields }
      throw SyncFailure.declined(Wire.integer(fields[127]) ?? 0)
    }
    return fields
  }
  func require(_ service: UInt8, _ ids: Bytes) async throws {
    let candidates: Bytes
    switch service {
    case 1: candidates = [4, 5, 9, 10, 11, 12, 26, 27, 55]
    case 7: candidates = [1, 2, 7, 19, 22, 23, 33, 36]
    case 2: candidates = [1, 8]
    default: candidates = ids
    }
    let supported = try await commands(
      service, ids.allSatisfy(candidates.contains) ? candidates : ids)
    guard ids.allSatisfy(supported.contains) else { throw BandError.unsupported }
  }
  func deviceCommands() async throws -> Set<UInt8> {
    try await commands(1, [4, 9, 10, 11, 12, 26, 27, 55])
  }
  func commands(_ service: UInt8, _ ids: Bytes) async throws -> Set<UInt8> {
    let f = try await ask(1, 3, Wire.tlv(129, [2, 1, service] + Wire.tlv(3, ids)))
    var matched = false
    for (tag, value) in try Wire.entries(f[129] ?? []) {
      if tag == 2 { matched = value.first == service }
      if tag == 4 && matched {
        return Set(zip(ids, value).compactMap { $1 == 0 ? nil : $0 })
      }
    }
    throw BandError.unsupported
  }

  func download(_ category: Category) async throws -> [Sample] {
    partial.removeAll()
    let end = Int(Date().timeIntervalSince1970)
    let days = category == .workouts ? 30 : category == .sleep ? 2 : category == .activity ? 1 : 7
    let start = end - days * 86400
    let a = Wire.big(UInt32(start))
    let b = Wire.big(UInt32(end))
    let interval = Wire.tlv(3, a) + Wire.tlv(4, b)
    switch category {
    case .activity:
      var day = BandDay(start: UInt32(start), end: UInt32(end))
      do {
        while let (s, c, p) = day.request {
          let response = try await ask(s, c, p)
          try day.accept(response)
        }
      } catch {
        partial = day.samples
        throw error
      }
      return day.samples
    case .sleep:
      try await require(7, [12, 13])
      let reply = try await ask(7, 12, [129, 0] + interval)
      let info = try reply[129].map(Wire.fields) ?? reply
      if info[2] == nil && (reply.isEmpty || reply[127] != nil || reply[129]?.isEmpty == true) {
        return []
      }
      guard let count = Wire.integer(info[2]), count <= 144 else { throw BandError.packet }
      for i in 0..<count {
        let f = try await ask(7, 13, Wire.tlv(129, Wire.tlv(2, Wire.big(UInt16(i)))))
        partial += try HealthDecoder.sleep(f[129] ?? [], index: i, window: start..<end)
      }
    case .workouts:
      try await require(23, [7, 8])
      let response = try await ask(23, 7, Wire.tlv(129, interval))
      if response.isEmpty || (response[129] == nil && response[127] != nil) { return [] }
      let ids: [Int]
      if let container = response[129] {
        ids = try HealthDecoder.workoutIDs(container)
      } else if let rawCount = response[2], rawCount.isEmpty || Wire.integer(rawCount) == 0 {
        ids = []
      } else {
        throw BandError.packet
      }
      for id in ids {
        let f = try await ask(23, 8, Wire.tlv(129, Wire.tlv(2, Wire.big(UInt16(id)))))
        if let data = f[129] { partial.append(try HealthDecoder.workout(data)) }
      }
    case .stress, .trueSleep:
      let stress = category == .stress
      if !stress {
        let flags = try await ask(1, 49, [1, 0, 2, 0, 3, 0, 4, 0, 5, 0, 6, 0])
        guard (flags[2]?.first ?? 0) & 2 != 0 else { throw BandError.unsupported }
      }
      _ = try await ask(1, 53, [1, 1, 1])
      let raw = try await file(stress, a, b)
      return try HealthDecoder.file(raw, stress: stress, window: start..<end)
    }
    return partial
  }

  private func file(_ stress: Bool, _ a: Bytes, _ b: Bytes) async throws -> Bytes {
    let name = Bytes((stress ? "rrisqi_data.bin" : "sequence_data").utf8)
    let type: UInt8 = stress ? 16 : 22
    let dictionary = Wire.big(UInt32(700013))
    var initData = Wire.tlv(1, name) + [2, 1, type] + Wire.tlv(5, a) + Wire.tlv(6, b)
    if !stress { initData += Wire.tlv(12, dictionary) }
    var meta = try await ask(44, 1, initData)
    if Wire.integer(meta[127]) == 0x23281 { return [] }
    let incoming = meta[3] == nil && meta[127] != nil
    if incoming { meta = try Wire.fields(await read(44, 7)) }
    try ensureActive()
    guard let id = meta[3]?.first, let size = Wire.integer(meta[4]), size <= 8_388_608,
      meta[2]?.first ?? type == type, (meta[1]?.count ?? 0) <= 128
    else { throw BandError.packet }
    if incoming {
      var ack =
        Wire.tlv(1, meta[1] ?? name) + [2, 1, type, 3, 1, id] + Wire.tlv(4, Wire.big(UInt32(size)))
      for tag: UInt8 in [8, 9, 10, 11] { if let bytes = meta[tag] { ack += Wire.tlv(tag, bytes) } }
      try band.send(44, 7, ack + [13, 1, 0])
    }
    var data = Bytes()
    defer { clearBlocks = false }
    if size > 0 {
      let info = try await ask(44, 3, [1, 1, id, 2, 0, 3, 0, 4, 0, 5, 0])
      let limit = min(4096, max(1, Wire.integer(info[4]) ?? 4096))
      blockTimeout = max(8, Double(info[2]?.first ?? 12))
      clearBlocks = (info[5]?.first ?? 0) != 0
      while data.count < size {
        let length = min(size - data.count, limit)
        var window = DownloadWindow(id: id, start: data.count, length: length)
        var request =
          [1, 1, id] + Wire.tlv(2, Wire.big(UInt32(data.count)))
          + Wire.tlv(3, Wire.big(UInt32(length)))
        if !stress { request += Wire.tlv(4, dictionary) }
        expected = (44, 5)
        try band.send(44, 4, request, clear: clearBlocks)
        let deadline = ProcessInfo.processInfo.systemUptime + blockTimeout
        while window.remaining > 0 {
          let left = deadline - ProcessInfo.processInfo.systemUptime
          guard left > 0 else { throw SyncFailure.timeout }
          let block = try await read(44, 5, timeout: left)
          try ensureActive()
          if block.first != id { continue }
          try window.add(block)
        }
        guard let bytes = window.complete else { throw BandError.packet }
        data += bytes
      }
    }
    try band.send(44, 6, [1, 1, id, 2, 1, 1])
    return data
  }
}

@MainActor extension DirectBand {
  @discardableResult func run(
    context scope: OperationContext = .device,
    _ action: @escaping @MainActor (BandSync) async throws -> String
  ) -> Task<Void, Never>? {
    guard canSync else { return nil }
    let job = BandSync(self)
    operation = job
    context = scope
    working = true
    progress = label("Working…", "İşlem sürüyor…")
    return Task { @MainActor in
      let message: String
      do { message = try await action(job) } catch {
        message = job.describe(error)
      }
      guard operation === job else { return }
      progress = message
      if scope == .sync { syncStatus = message }
      operation = nil
      working = false
    }
  }

  @discardableResult func sync() -> Task<Void, Never>? {
    run(context: .sync) { job in
      var total = 0
      for category in Category.allCases {
        try job.ensureActive()
        self.progress = category.title
        do {
          let rows = try await job.download(category)
          try job.ensureActive()
          try await self.archive.merge(rows)
          total += rows.count
        } catch {
          try job.ensureActive()
          if !job.partial.isEmpty {
            try await self.archive.merge(job.partial)
            total += job.partial.count
          }
        }
      }
      if self.wristSupported == nil {
        try job.ensureActive()
        self.progress = label("Checking band features", "Bileklik özellikleri denetleniyor")
        let flags = try? await job.deviceCommands()
        try job.ensureActive()
        self.wristSupported = flags?.contains(26)
      }
      if let id = self.preferenceID {
        try job.ensureActive()
        if self.needsPreferenceSync {
          self.needsPreferenceSync = false
          try await self.reapplySavedPreferences(using: job, id: id)
        }
        try job.ensureActive()
        try? await self.sendZones(Zones.effective(for: id), using: job, id: id, custom: nil)
      }
      return label("Read", "Okunan") + " · \(total)"
    }
  }

  func syncSavedPreferences() {
    guard let id = self.preferenceID else { return }
    run(context: .device) { job in
      try await self.reapplySavedPreferences(using: job, id: id)
      try job.ensureActive()
      try? await self.sendZones(Zones.effective(for: id), using: job, id: id, custom: nil)
      Task { @MainActor in self.checkSchedule() }
      return label("Settings synced", "Ayarlar eşitlendi")
    }
  }

  private func reapplySavedPreferences(using job: BandSync, id: String) async throws {
    let defaults = UserDefaults.standard
    for item in BandSetting.all where item.service != 55 && item.command != 12 {
      guard let on = defaults.object(forKey: "setting." + id + "." + item.id) as? Bool else {
        continue
      }
      try job.ensureActive()
      do {
        try await job.require(item.service, [item.command])
        _ = try await job.ask(item.service, item.command, item.data(on))
      } catch {
        try job.ensureActive()
      }
    }
    for alert in MonitorAlert.allCases {
      guard let value = defaults.object(forKey: "alert.\(id).\(alert.rawValue)") as? Int else {
        continue
      }
      try job.ensureActive()
      do {
        let data = try alert.payload(value)
        try await job.require(7, [alert.rawValue])
        _ = try await job.ask(7, alert.rawValue, data)
      } catch {
        try job.ensureActive()
      }
    }
    if let goal = defaults.object(forKey: "goal." + id) as? Int, (500...50000).contains(goal) {
      try job.ensureActive()
      do {
        try await job.require(7, [1])
        let field: Bytes = [3, 1, 1, 4, 1, 0] + Wire.tlv(5, Wire.big(UInt32(goal)))
        _ = try await job.ask(7, 1, Wire.tlv(129, Wire.tlv(130, field)))
      } catch {
        try job.ensureActive()
      }
    }
  }

  @discardableResult func setMonitorAlert(_ alert: MonitorAlert, value: Int) -> Task<Void, Never>? {
    run(context: .setting("alert.\(alert.rawValue)", value != 0)) { job in
      let data = try alert.payload(value)
      try await job.require(7, [alert.rawValue])
      let reply = try await job.ask(7, alert.rawValue, data)
      // OperationReply normalizes accepted clear write replies to empty fields.
      guard reply.isEmpty || Wire.integer(reply[127]) == 100000 else { throw BandError.packet }
      try job.ensureActive()
      if let id = self.preferenceID {
        UserDefaults.standard.set(value, forKey: "alert.\(id).\(alert.rawValue)")
      }
      return alert.title + " · " + alert.display(value) + " · " + label("Sent", "Gönderildi")
    }
  }

  func apply(_ setting: BandSetting, on: Bool) {
    run(context: .setting(setting.id, on)) { job in
      let cmd = setting.command
      try await job.require(setting.service, [cmd])
      let f: Fields
      do { f = try await job.ask(setting.service, cmd, setting.data(on)) } catch SyncFailure.timeout
        where setting.service == 32 && cmd == 9
      {
        try job.ensureActive()
        return label(
          "No confirmation. Check automatic stress on the band.",
          "Onay gelmedi. Otomatik stresi bileklikten kontrol edin.")
      }
      let explicit = f[127] != nil
      if let id = self.preferenceID {
        UserDefaults.standard.set(on, forKey: "setting." + id + "." + setting.id)
      }
      if !explicit { return setting.title + " · " + label("Sent to band", "Bilekliğe gönderildi") }
      return setting.title + " · " + (on ? label("On", "Açık") : label("Off", "Kapalı"))
    }
  }

  func syncClock() {
    run(context: .clock) { job in
      try await job.require(1, [5])
      var setup = BandSetup(.activate)
      try setup.advance([:])
      guard let (_, cmd, data) = setup.packet(), cmd == 5 else { throw BandError.packet }
      let f = try await job.ask(1, 5, data)
      if f[127] == nil { return label("Clock sent", "Saat gönderildi") }
      return label("Clock synced", "Saat eşitlendi")
    }
  }

  func readFaces(activate face: Face? = nil, delete: Bool = false) {
    run(context: .faces) { job in
      let fresh = try await job.inventory()
      self.faces = fresh
      if let face {
        guard let current = fresh.first(where: { $0.id == face.id }),
          current.version == face.version, !current.current, !delete || !current.factory else {
          throw BandError.packet
        }
        var payload = face.activate
        if delete { payload[payload.count - 1] = 2 }
        _ = try await job.ask(39, 3, payload)
        self.faces = try await job.inventory()
        let match = self.faces.first { $0.id == face.id }
        guard delete ? match == nil : match?.current == true else { throw BandError.packet }
      }
      return label("Watch faces", "Kadranlar") + " · \(self.faces.count)"
    }
  }

}

extension DirectBand {
  func writeSetting(_ service: UInt8, _ command: UInt8, _ payload: Bytes) {
    run(context: service == 2 ? .notification : service == 7 ? .profile : .display) { job in
      if service == 1 && command == 26 {
        guard try await job.deviceCommands().contains(26) else { throw BandError.unsupported }
      } else {
        try await job.require(service, [command])
      }
      let reply = try await job.ask(service, command, payload)
      // Locale and display writes can reply without a status TLV. ask rejects explicit errors.
      if (service == 12 && command == 1) || (service == 1 && [4, 26].contains(command)) {
        if command == 26, reply[127] != nil, let id = self.preferenceID {
          UserDefaults.standard.set(payload.last == 1, forKey: "leftWrist." + id)
        }
        if reply[127] == nil { return label("Sent to band", "Bilekliğe gönderildi") }
      }
      if service == 7 && command == 2, let id = self.preferenceID,
        Wire.integer(reply[127]) == 100000 {
        UserDefaults.standard.set(true, forKey: "profileSent." + id)
        if !Zones.isCustom(for: id), let age = (try? Wire.fields(payload))?[3]?.first {
          let defaults = Zones.forAge(Int(age))
          if (try? await self.sendZones(defaults, using: job, id: id, custom: false)) != nil {
            return label("Profile and heart rate zones synced", "Profil ve nabız bölgeleri eşitlendi")
          }
        }
      }
      if service == 7 && command == 1, let id = self.preferenceID {
        let block = try Wire.fields(payload)
        let item = try Wire.fields(block[129] ?? [])
        let goal = try Wire.fields(item[130] ?? [])
        if let n = Wire.integer(goal[5]) { UserDefaults.standard.set(n, forKey: "goal." + id) }
      }
      if reply[127] == nil { return label("Sent to band", "Bilekliğe gönderildi") }
      return label("Confirmed by band", "Bileklik onayladı")
    }
  }
  func sendZones(_ zones: Zones, using job: BandSync, id: String?, custom: Bool? = nil) async throws {
    if Zones.supportsP2PTrack(deviceCapabilities) {
      let reply = try await job.ask(52, 1, try zones.p2pTrackPayload())
      if reply[1] == [3] {
        let code = Wire.integer(reply[8]) ?? 0
        guard (code & 0xff) == 0xca else { throw SyncFailure.declined(code) }
      }
    } else {
      let commands = try await job.commands(7, [19, 33])
      let ext = commands.contains(33)
      guard ext || commands.contains(19) else { throw BandError.unsupported }
      let reply = try await job.ask(7, ext ? 33 : 19, try zones.payload(extended: ext))
      guard reply.isEmpty || Wire.integer(reply[127]) == 100000 else { throw BandError.packet }
    }
    if let id {
      if let custom {
        UserDefaults.standard.set(custom, forKey: "zonesCustom." + id)
      }
      if custom != false, let encoded = try? JSONEncoder().encode(zones) {
        UserDefaults.standard.set(encoded, forKey: "zones." + id)
      }
    }
    UserDefaults.standard.set(Data(zones.limits), forKey: "zoneLimits")
  }

  func applyZones(_ zones: Zones, custom: Bool) {
    run(context: .zones) { job in
      try await self.sendZones(zones, using: job, id: self.preferenceID, custom: custom)
      return label("Heart rate zones updated", "Nabız bölgeleri güncellendi")
    }
  }

  func changeAlarm(_ change: BandAlarm? = nil, delete: Bool = false) {
    let previous = alarms
    run(context: .alarms) { job in
      // The list command is itself the availability check, as on desktop.
      if change != nil { try await job.require(8, [1]) }
      var rows = try await job.readAlarms()
      self.alarms = rows
      if var change {
        guard previous == rows else {
          return label("Alarms changed. Check again.", "Alarmlar değişti. Tekrar kontrol et.")
        }
        if change.id == 0 {
          guard !delete,
            let id = (UInt8(1)...5).first(where: { n in !rows.contains { $0.id == n } })
          else { throw BandError.packet }
          change.id = id
          rows.append(change)
        } else if let i = rows.firstIndex(where: { $0.id == change.id }) {
          if delete {
            rows.remove(at: i)
            for j in rows.indices { rows[j].id = UInt8(j + 1) }
          } else {
            rows[i] = change
          }
        } else {
          throw BandError.packet
        }
        rows.sort { $0.id < $1.id }
        _ = try await job.ask(8, 1, BandAlarm.payload(rows))
        try await job.verifyAlarms(rows)
      }
      return label("Alarms", "Alarmlar") + " · \(rows.count)"
    }
  }
}
extension BandSync {
  func verifyAlarms(_ rows: [BandAlarm]) async throws {
    for delay: UInt64 in [0, 300, 600, 1200] {
      if delay > 0 { try await Task.sleep(nanoseconds: delay * 1_000_000) }
      try ensureActive()
      let actual = try await readAlarms()
      band.alarms = actual
      if actual.count == rows.count
        && zip(actual, rows).allSatisfy({ a, b in
          a.id == b.id && a.enabled == b.enabled && a.hour == b.hour && a.minute == b.minute
            && (a.days & 127) == (b.days & 127)
            && a.name.trimmingCharacters(in: .whitespacesAndNewlines)
              == b.name.trimmingCharacters(in: .whitespacesAndNewlines)
        })
      {
        return
      }
    }
    throw BandError.packet
  }
  func readAlarms() async throws -> [BandAlarm] {
    let f = try await ask(8, 3, [1, 0])
    guard f[129] != nil || f[127] != nil else { throw BandError.packet }
    return try BandAlarm.list(f[129] ?? [])
  }
}

extension DirectBand {
  @discardableResult func reportWeatherIssue(_ issue: WeatherIssue) -> Task<Void, Never>? {
    run(context: .weather) { job in
      try await job.require(15, [12])
      _ = try await job.ask(15, 12, issue.payload)
      return issue == .disabled
        ? label("Weather reports off", "Hava raporları kapalı")
        : label("Weather unavailable · band notified", "Hava alınamadı · bilekliğe bildirildi")
    }
  }

  @discardableResult func weather(
    _ forecast: Forecast, city: City, marine: MarineReport? = nil, updatedAt: UInt32? = nil
  ) -> Task<Void, Never>? {
    run(context: .weather) { job in
      self.weatherPacketDetails = ""
      // Cache the separate command discovery for this authenticated session only.
      let ids: Set<UInt8>
      let firstForecast = self.weatherCommands == nil
      if let supported = self.weatherCommands {
        ids = supported
      } else {
        ids = try await job.commands(15, [1, 2, 5, 6, 8, 9, 10, 11])
        try job.ensureActive()
        guard ids.contains(1), ids.contains(2) else { throw BandError.unsupported }
      }
      // Verified against Huawei Health: 0F/02, 0F/06, 0F/0A queries send empty tag 01 ([1, 0]).
      let query: Bytes = [1, 0]
      @MainActor func exchange(_ command: UInt8, _ data: Bytes) async throws -> Fields {
        let fields = try await job.ask(15, command, data)
        try job.ensureActive()
        self.weatherPacketDetails += String(format: "0F/%02X · %d B\n", command, data.count)
        return fields
      }
      self.progress = city.name + " · " + label("Sending", "Gönderiliyor")
      if firstForecast {
        // Huawei Health enables weather push (0F/09 = 3) unconditionally on connect,
        // followed by temperature unit (0F/05 = 0 Celsius) when supported.
        let initSteps: [(UInt8, UInt8)] = ids.contains(5) ? [(9, 3), (5, 0)] : [(9, 3)]
        for (command, value) in initSteps {
          if (try? await exchange(command, [1, 1, value])) == nil {
            try job.ensureActive()
            self.weatherPacketDetails += String(format: "0F/%02X · —\n", command)
          }
        }
        self.weatherCommands = ids
      }
      let fields = try await exchange(2, query)
      guard let basic = Wire.integer(fields[1]) else { throw BandError.packet }
      var ext = 0
      if ids.contains(6) {
        ext = try await Wire.integer(exchange(6, query)[1]) ?? 0
      }
      var sky: Int?
      if ids.contains(10) {
        let flags = try? await exchange(10, query)
        try job.ensureActive()
        sky = Wire.integer(flags?[1])
      }
      let current = try forecast.currentPacket(
        city: city.name, basic: basic, extended: ext, capabilities: self.deviceCapabilities,
        updatedAt: updatedAt)
      _ = try await exchange(1, current)
      // Huawei Health sends 18/07 coordinates right after 0F/01 so the band updates moon/location context.
      if let loc = self.gpsSetup.update(location: (city.latitude, city.longitude)) {
        try? self.send(0x18, 7, loc)
      }
      guard ids.contains(8) else {
        return city.name + " · " + label("Current weather sent", "Güncel hava gönderildi")
      }
      let future = try forecast.forecastPacket(
        basic: basic, extended: ext, sky: sky ?? 0, capabilities: self.deviceCapabilities, location: city)
      _ = try await exchange(8, future)
      if ids.contains(11) {
        // Start yesterday so the band's tide curve spans before and after the current hour.
        let tideStart = Int(forecast.daily.time.first ?? forecast.current.time) - 86400
        let tides = marine?.tidePacket(station: city.name, near: city, from: tideStart, days: 8) ?? [0x81, 0]
        if (try? await exchange(11, tides)) == nil {
          try job.ensureActive()
          self.weatherPacketDetails += "0F/0B · —\n"
        }
      }
      let entries = try Wire.entries(Wire.fields(future)[0x90] ?? [])
      let days = try entries.map { try Wire.fields($0.1) }
      let tags = days.first?.keys.sorted().map { String(format: "%02X", $0) } ?? []
      let complete = days.filter { $0[26] != nil && $0[27] != nil && $0[30] != nil }.count
      self.weatherPacketDetails += String(
        format: "0F/0A = %@\n91 [%@]\n1A+1B+1E %d/%d",
        sky.map { String(format: "%08X", $0) } ?? "—", tags.joined(separator: ","), complete, days.count)
      return city.name + " · " + label("Forecast sent", "Tahmin gönderildi")
    }
  }
}

extension BandSync {
  private func stopMeasurement() {
    guard measuring else { return }
    measuring = false
    if band.operation === self && band.ready { try? band.send(25, 1, [1, 1, 4]) }
  }
  func measure(stress: Bool) async throws -> Int {
    try await measureReading(stress: stress).value
  }
  func measureReading(stress: Bool) async throws -> (value: Int, meanRR: Float?) {
    try await require(25, [1])
    let clock = ProcessInfo.processInfo
    let end = clock.systemUptime + (stress ? 65 : 60)
    defer { stopMeasurement() }
    for attempt in 0...1 {
      try ensureActive()
      buffered.removeAll()
      streamError = nil
      measuring = true
      expected = (25, 5)
      band.progress =
        attempt == 0
        ? label("Measuring · keep still", "Ölçülüyor · sabit dur")
        : label("No packets · retrying once", "Paket gelmedi · tekrar deneniyor")
      try band.send(25, 1, [1, 1, 3])
      var reading = LiveReading()
      var received = false
      let first = clock.systemUptime + 15
      while clock.systemUptime < end {
        let left = (received ? end : min(end, first)) - clock.systemUptime
        guard left > 0 else { break }
        let data: Bytes
        do { data = try await read(25, 5, timeout: left) } catch SyncFailure.timeout
          where !received && attempt == 0
        { break } catch SyncFailure.timeout { throw SyncFailure.noSignal }
        try ensureActive()
        if let streamError { throw streamError }
        received = true
        let fields = try Wire.fields(data)
        if let code = Wire.integer(fields[127]), code != 100000 { throw SyncFailure.declined(code) }
        try reading.append(fields)
        band.progress =
          label("Valid beats", "Geçerli atım") + " · \(reading.intervals.count)"
          + (stress ? " / 40+" : " / 20+")
        if stress, let metrics = reading.stressMetrics() {
          return (metrics.score, metrics.meanRR)
        }
        if !stress, let result = reading.result(stress: false) { return (result, nil) }
      }
      guard !received && attempt == 0 else { throw SyncFailure.noSignal }
      stopMeasurement()
      expected = nil
      try await Task.sleep(nanoseconds: 1_000_000_000)
    }
    throw SyncFailure.noSignal
  }
}

extension DirectBand {
  func measure(stress: Bool) {
    run(context: .measurement) { job in
      let kind: Metric = stress ? .stress : .pulse
      let reading: (value: Int, meanRR: Float?)
      do { reading = try await job.measureReading(stress: stress) } catch {
        try job.ensureActive()
        if let failure = error as? SyncFailure, failure == .noSignal || failure == .declined(125002)
        {
          return label("Please put on your band.", "Lütfen bilekliği takın.")
        }
        let reason = job.describe(error)
        self.progress =
          reason + " · " + label("Looking for saved readings", "Kayıtlı ölçümler aranıyor")
        let now = Int(Date().timeIntervalSince1970)
        let minimum = now - (stress ? 7 * 86400 : 1800)
        if let last = self.archive.rows.last(where: {
          !$0.imported && $0.kind == kind && $0.start >= minimum && $0.start <= now
        }) {
          return reason + "\n" + label("Last saved", "Son kayıt") + " · " + kind.display(last.value)
            + " · " + last.date.formatted()
        }
        return reason
      }
      let value = reading.value
      let time = Int(Date().timeIntervalSince1970)
      if stress, let id = self.preferenceID,
        UserDefaults.standard.bool(forKey: "setting." + id + ".32/9")
      {
        let payload = BandSetting.stressCalibration(
          score: UInt8(min(99, max(1, value))), meanRR: reading.meanRR, timestamp: UInt32(max(0, time)))
        _ = try? await job.ask(32, 9, payload)
        try job.ensureActive()
      }
      let sample = Sample(kind: kind, start: time, end: time, value: value, details: [200: 1])
      try await self.archive.merge([sample])
      try job.ensureActive()
      job.liveReadingSaved = true
      let result = (stress ? label("Estimated stress", "Tahmini stres") : label("Heart rate", "Nabız"))
        + " · " + kind.display(value)
      self.measurementSaved?(job, sample, result)
      return result
    }
  }
}

extension BandSync {
  func inventory() async throws -> [Face] {
    let response = try await ask(39, 2, [1, 0, 6, 1, 3])
    guard let list = response[129] else { throw BandError.packet }
    let faces = try Face.list(list)
    if let request = Face.namesRequest(faces),
      let entries = try? await ask(39, 6, request)[130],
      let named = try? Face.named(faces, entries: entries) {
      return named
    }
    try ensureActive()
    return faces
  }
  func install(_ package: WatchPackage) async throws {
    let params = try await ask(39, 1, [1, 0, 2, 0, 3, 0, 4, 0, 5, 0, 14, 0, 15, 0])
    guard Wire.integer(params[2]) == 194, Wire.integer(params[3]) == 368,
      (Wire.integer(params[4]) ?? 0) > 0
    else { throw BandError.unsupported }
    band.faces = try await inventory()
    guard !band.faces.isEmpty else { throw BandError.packet }
    var id: String
    repeat {
      id = String(format: "2%08d", Int.random(in: 0..<100_000_000))
    } while band.faces.contains(where: { $0.id.split(separator: "_").first == Substring(id) })
    var state = FaceTransfer(name: Bytes(id.utf8), data: package.data)
    uploading = true
    defer { uploading = false }
    buffered.removeAll()
    try band.send(40, 2, state.info)
    let deadline = ProcessInfo.processInfo.systemUptime + 600
    while true {
      let packet: Bytes
      do { packet = try await read(40, state.completed ? 255 : 0) } catch {
        try ensureActive()
        if state.completed { break }
        throw error
      }
      try ensureActive()
      guard let cmd = packet.first, ProcessInfo.processInfo.systemUptime < deadline else {
        throw BandError.packet
      }
      let packets = try state.handle(cmd, Wire.fields(Array(packet.dropFirst())))
      for payload in packets {
        while band.congested {
          try await Task.sleep(nanoseconds: 20_000_000)
          try ensureActive()
          guard ProcessInfo.processInfo.systemUptime < deadline else { throw BandError.packet }
        }
        if cmd == 255 {
          try band.send(39, 5, payload)
        } else {
          try band.send(40, cmd == 5 ? 6 : cmd, payload, clear: cmd == 5 && state.clear)
        }
      }
      band.progress = label("Uploading", "Yükleniyor") + " · \(state.sent*98/state.data.count)%"
      if cmd == 255 { break }
    }
    uploading = false
    var activated = false
    for ms in [300, 800, 1500, 2000] {
      try await Task.sleep(nanoseconds: UInt64(ms) * 1_000_000)
      band.faces = try await inventory()
      if let face = band.faces.first(where: {
        !$0.factory && $0.id.split(separator: "_").first == Substring(id)
      }) {
        if face.current { return }
        if !activated {
          _ = try await ask(39, 3, face.activate)
          activated = true
        }
      }
    }
    throw BandError.packet
  }

  func installGallery(_ photo: GalleryPhoto, fileName: String? = nil) async throws {
    let queryFields = try await ask(39, 8, [1, 0, 2, 0, 3, 0, 4, 0, 8, 0, 9, 0])
    var info = try GalleryAlbumInfo.parse(fields: queryFields)
    let baseIndex: UInt8 = info.backgrounds.first.map { $0.index == 0 ? 0 : 1 } ?? 1
    let targetName = fileName ?? String(format: "bg_%08x.png", UInt32.random(in: 0...UInt32.max))
    var entry = GalleryBackgroundEntry(index: baseIndex, name: targetName)
    if let first = info.backgrounds.first {
      entry.portPositionIndex = first.portPositionIndex
      entry.portraitMode = first.portraitMode
      entry.timeStyleIndex = first.timeStyleIndex
      entry.timeColor = first.timeColor
      entry.backgroundColor = first.backgroundColor
      entry.timeSizeIndex = first.timeSizeIndex
    }
    info.backgrounds = [entry]
    uploading = true
    defer { uploading = false }
    buffered.removeAll()
    try band.send(39, 9, info.encode())

    let deadline = ProcessInfo.processInfo.systemUptime + 600
    var needTransfer: Int?
    var queuedRequest: Bytes?
    while needTransfer == nil {
      let packet = try await read(39, 254, timeout: 20)
      try ensureActive()
      guard let cmd = packet.first, ProcessInfo.processInfo.systemUptime < deadline else {
        throw BandError.packet
      }
      if cmd == 254 {
        let fields = try Wire.fields(Array(packet.dropFirst()))
        if let raw = fields[0x7f], let code = Wire.integer(raw), code != 0 && code != 100_000 {
          throw SyncFailure.declined(code)
        }
        needTransfer = Wire.integer(fields[8]) ?? 0
      } else if cmd == 1 {
        queuedRequest = packet
      }
    }

    let remaining = needTransfer ?? 0
    if remaining == 0 {
      band.progress = label("Uploading", "Yükleniyor") + " · 100%"
      return
    }

    for _ in 0..<remaining {
      let reqPacket: Bytes
      if let queued = queuedRequest {
        queuedRequest = nil
        reqPacket = queued
      } else {
        var found: Bytes?
        while found == nil {
          let packet = try await read(40, 1, timeout: 25)
          try ensureActive()
          guard let cmd = packet.first, ProcessInfo.processInfo.systemUptime < deadline else {
            throw BandError.packet
          }
          if cmd == 1 { found = packet }
        }
        reqPacket = found!
      }
      let fields = try Wire.fields(Array(reqPacket.dropFirst()))
      guard let reqNameBytes = fields[1], !reqNameBytes.isEmpty else { throw BandError.packet }
      let reqType = fields[2]?.last ?? 3
      let reqFormat = fields[5]?.last

      var ack = Wire.tlv(1, reqNameBytes) + Wire.tlv(2, [reqType])
      if let reqFormat { ack += Wire.tlv(5, [reqFormat]) }
      ack += Wire.ok
      try band.send(40, 1, ack)

      let usePNG = reqFormat == 1 || (reqFormat == nil && info.imageType != 2)
      let payload = usePNG ? photo.png : photo.encodeBin(option: info.imageOption)
      var transfer = GalleryFileTransfer(name: reqNameBytes, fileType: reqType, data: payload)
      try band.send(40, 2, transfer.info)

      while !transfer.completed {
        let packet = try await read(40, 0)
        try ensureActive()
        guard let cmd = packet.first, ProcessInfo.processInfo.systemUptime < deadline else {
          throw BandError.packet
        }
        if cmd == 254 || cmd == 255 { continue }
        expected = (40, cmd)
        let replies = try transfer.handle(cmd, Wire.fields(Array(packet.dropFirst())))
        for chunk in replies {
          while band.congested {
            try await Task.sleep(nanoseconds: 20_000_000)
            try ensureActive()
            guard ProcessInfo.processInfo.systemUptime < deadline else { throw BandError.packet }
          }
          try band.send(40, cmd == 5 ? 6 : cmd, chunk, clear: cmd == 5 && transfer.clear)
        }
        let pct = transfer.sent * 98 / max(transfer.data.count, 1)
        band.progress = label("Uploading", "Yükleniyor") + " · \(pct)%"
      }
    }
    band.progress = label("Uploading", "Yükleniyor") + " · 100%"
  }
}
