import Foundation

func label(_ english: String, _ turkish: String) -> String { english }
extension Metric { func display(_ n: Int) -> String { String(n) } }

@MainActor private var expectedTimeouts = 0
@MainActor func mainTimer(
  withTimeInterval interval: Double, repeats: Bool, block: @escaping @MainActor (Timer) -> Void
) -> Timer {
  precondition(expectedTimeouts > 0 && !repeats && interval > 0 && interval <= 15)
  expectedTimeouts -= 1
  let timer = Timer(timeInterval: interval, repeats: false) { _ in }
  Task { @MainActor in block(timer) }
  return timer
}

@MainActor final class DirectBand {
  var measurementSaved: ((BandSync, Sample, String) -> Void)?
  var operation: BandSync?
  var preferenceID: String?
  var deviceCapabilities = Bytes()
  var gpsSetup = GPSSetup()
  var weatherPacketDetails = ""
  var weatherCommands: Set<UInt8>?
  var wristSupported: Bool?
  var needsPreferenceSync = false
  var ready = true
  func checkSchedule() {}
  var congested = false
  var working = false
  var progress = ""
  var context = OperationContext.device
  var syncStatus = ""
  var faces = [Face]()
  var alarms: [BandAlarm]?
  var archive = MemoryArchive()
  var canSync: Bool { ready && !working }
  var sent = [(UInt8, UInt8, Bytes)]()
  var respond: (UInt8, UInt8, Bytes) throws -> [(UInt8, Bytes)] = { _, _, _ in
    throw BandError.packet
  }
  var respondFramed: ((UInt8, UInt8, Bytes) throws -> [(UInt8, UInt8, Bytes)])?

  func send(_ service: UInt8, _ cmd: UInt8, _ data: Bytes, clear: Bool = false) throws {
    sent.append((service, cmd, data))
    if let respondFramed {
      for (replyService, command, reply) in try respondFramed(service, cmd, data) {
        guard let operation, operation.expects(replyService, command) else { throw BandError.packet }
        let routed: UInt8 =
          replyService == 39 && command == 5 ? 255 : (replyService == 39 && command == 9 ? 254 : command)
        operation.receive(routed, reply)
      }
      return
    }
    for (command, reply) in try respond(service, cmd, data) {
      guard let operation, operation.expects(service, command) else { throw BandError.packet }
      operation.receive(command, reply)
    }
  }
}
@MainActor final class MemoryArchive {
  var samples = [Sample]()
  var rows: [Sample] { samples }
  func merge(_ additions: [Sample]) async throws { samples = Sample.merged(samples, additions) }
}

@MainActor func simulatedSync() async throws {
  let band = DirectBand()
  let now = UInt32(Date().timeIntervalSince1970) - 120
  let sample = Wire.tlv(132, [5, 1, 0, 6, 3, 2, 0, 42])
  let minute = Wire.tlv(129, [2, 2, 0, 0] + Wire.tlv(3, Wire.big(now)) + sample)
  let summary = Wire.tlv(
    129, Wire.tlv(4, Wire.big(now)) + Wire.tlv(5, Wire.big(now + 60)) + [20, 1, 2])
  let stage = Wire.tlv(131, [4, 1, 7] + Wire.tlv(5, Wire.big(now) + [0, 1]))
  var file = Bytes(repeating: 0, count: 114)
  file[11] = 3
  file.replaceSubrange(48..<56, with: Wire.big(now) + Wire.big(now + 60))
  file[60] = 31
  band.respond = { service, cmd, data in
    switch (service, cmd) {
    case (1, 3):
      let fields = try Wire.fields(Wire.fields(data)[129]!)
      let flags = Bytes(repeating: 1, count: fields[3]!.count)
      return [(3, Wire.tlv(129, [2, 1, fields[2]![0]] + Wire.tlv(4, flags)))]
    case (7, 10), (7, 12): return [(cmd, Wire.tlv(129, [2, 2, 0, 1]))]
    case (7, 11): return [(cmd, minute)]
    case (7, 13): return [(cmd, Wire.tlv(129, [2, 2, 0, 0] + stage))]
    case (23, 7): return [(cmd, Wire.tlv(129, [2, 2, 0, 1, 133, 4, 6, 2, 0, 8]))]
    case (23, 8):
      check(data == [129, 4, 2, 2, 0, 8])
      return [(cmd, summary)]
    case (1, 49): return [(cmd, [2, 1, 0])]  // optional TruSleep unsupported
    case (1, 53): return [(cmd, Wire.ok)]
    case (44, 1): return [(1, Wire.ok), (7, [3, 1, 8, 4, 4, 0, 0, 0, 114])]
    case (44, 3): return [(cmd, [4, 2, 1, 0])]
    case (44, 4):
      return [
        (5, [8, 0, 0, 0, 0, 0] + file.prefix(50)), (5, [8, 0, 0, 0, 50, 0] + file.dropFirst(50)),
      ]
    case (44, 6), (44, 7): return []
    case (25, 1):
      if data == [1, 1, 4] { return [] }
      return [
        (
          5,
          Wire.tlv(
            130, Array(repeating: Bytes([131, 7, 4, 2, 3, 32, 5, 1, 1]), count: 20).flatMap { $0 })
        )
      ]
    default: throw BandError.packet
    }
  }
  check(Category.allCases == [.activity, .sleep, .trueSleep, .stress, .workouts])
  check(!BandSetting.all.contains { $0.service == 55 })
  await band.sync()?.value
  check(!band.working && band.progress == "Read · 4" && !band.progress.contains("Unavailable"))
  check(!band.sent.contains { $0.0 == 52 })
  check(band.wristSupported == true)
  check(Set(band.archive.samples.map(\.kind)) == [.steps, .workout, .stress, .sleep])
  band.sent.removeAll()
  await band.sync()?.value
  for (service, command): (UInt8, UInt8) in [(7, 11), (7, 13), (1, 49), (44, 4), (23, 8)] {
    check(band.sent.contains { $0.0 == service && $0.1 == command })
  }
  check(band.archive.samples.count == 4)
  let job = BandSync(band)
  band.operation = job
  check(try await job.measure(stress: false) == 75)
  check(band.sent.last?.2 == [1, 1, 4])
  let base = band.respond
  band.respond = { service, cmd, data in
    if service == 25 && cmd == 1 && data == [1, 1, 3] {
      let beat = Wire.tlv(131, [4, 2, 3, 132, 5, 1, 1])
      let packet = Wire.tlv(130, Array(repeating: beat, count: 10).flatMap { $0 })
      return [(1, Wire.ok), (5, packet), (5, packet), (5, packet), (5, packet)]
    }
    return try base(service, cmd, data)
  }
  check(try await job.measure(stress: true) > 0)
  check(band.sent.last?.2 == [1, 1, 4])
  let oldCount = band.sent.filter { $0.0 == 25 && $0.2 == [1, 1, 3] }.count
  band.respond = { service, cmd, data in
    if service == 25 && data == [1, 1, 3] { return [(1, Wire.tlv(127, Wire.big(UInt32(125002))))] }
    return try base(service, cmd, data)
  }
  do {
    _ = try await job.measure(stress: false)
    preconditionFailure()
  } catch SyncFailure.declined(125002) {}
  check(band.sent.filter { $0.0 == 25 && $0.2 == [1, 1, 3] }.count == oldCount + 1)
  check(band.sent.last?.2 == [1, 1, 4])
  var starts = 0
  band.respond = { service, cmd, data in
    if service == 25 && data == [1, 1, 3] {
      starts += 1
      if starts == 1 { return [(1, Wire.ok)] }
    }
    return try base(service, cmd, data)
  }
  expectedTimeouts = 1
  check(try await job.measure(stress: false) == 75)
  check(starts == 2 && expectedTimeouts == 0)
  check(band.sent.suffix(4).map { $0.2 } == [[1, 1, 3], [1, 1, 4], [1, 1, 3], [1, 1, 4]])
  job.cancel()
  band.operation = nil
  band.respond = { service, cmd, data in
    if service == 12 && cmd == 1 { return [(1, [])] }
    if service == 1 && cmd == 26 { return [(26, Wire.ok)] }
    if service == 25 && data == [1, 1, 3] { return [(1, Wire.tlv(127, Wire.big(UInt32(125002))))] }
    return try base(service, cmd, data)
  }
  band.writeSetting(12, 1, [1, 2, 116, 114])
  for _ in 0..<100 where band.working { await Task.yield() }
  check(band.progress == "Sent to band")
  band.writeSetting(1, 26, [1, 1, 1])
  for _ in 0..<100 where band.working { await Task.yield() }
  check(band.progress == "Confirmed by band")
  var delivered = [Sample]()
  band.measurementSaved = { _, sample, _ in delivered.append(sample) }
  band.measure(stress: false)
  for _ in 0..<100 where band.working { await Task.yield() }
  check(band.progress == "Please put on your band." && delivered.isEmpty)
  band.respond = base
  band.measure(stress: false)
  for _ in 0..<100 where band.working { await Task.yield() }
  check(delivered.count == 1 && delivered[0].kind == .pulse && delivered[0].value == 75)
  check(delivered[0].details[200] == 1 && band.archive.rows.contains(delivered[0]))
  band.respond = { service, cmd, data in
    if service == 25 && cmd == 1 && data == [1, 1, 3] {
      let beat = Wire.tlv(131, [4, 2, 3, 132, 5, 1, 1])
      let packet = Wire.tlv(130, Array(repeating: beat, count: 10).flatMap { $0 })
      return [(1, Wire.ok), (5, packet), (5, packet), (5, packet), (5, packet)]
    }
    return try base(service, cmd, data)
  }
  band.sent.removeAll()
  band.measure(stress: true)
  for _ in 0..<100 where band.working { await Task.yield() }
  check(delivered.count == 2 && delivered[1].kind == .stress && delivered[1].value > 0)
  check(!band.sent.contains { $0.0 == 32 && $0.1 == 9 })
  if let id = band.preferenceID {
    UserDefaults.standard.set(true, forKey: "setting." + id + ".32/9")
    defer { UserDefaults.standard.removeObject(forKey: "setting." + id + ".32/9") }
    band.sent.removeAll()
    band.measure(stress: true)
    for _ in 0..<100 where band.working { await Task.yield() }
    let calib = band.sent.last { $0.0 == 32 && $0.1 == 9 }
    check(calib != nil)
    if let calib, let raw = try? Wire.fields(calib.2)[3], raw.count == 48 {
      let bits =
        (UInt32(raw[20]) << 24) | (UInt32(raw[21]) << 16) | (UInt32(raw[22]) << 8) | UInt32(raw[23])
      let meanRR = Float(bitPattern: bits)
      check(meanRR == 900)
    } else {
      check(false)
    }
  }
  band.measurementSaved = nil
  band.respond = { service, cmd, data in
    if service == 12 { return [(1, Wire.tlv(127, Wire.big(UInt32(100005))))] }
    if service == 7 && cmd == 22 { return [(22, [])] }
    return try base(service, cmd, data)
  }
  band.writeSetting(12, 1, [1, 2, 116, 114])
  for _ in 0..<100 where band.working { await Task.yield() }
  check(band.progress.contains("Declined"))
  band.apply(BandSetting.all[0], on: true)
  for _ in 0..<100 where band.working { await Task.yield() }
  check(band.progress == "TruSleep · Sent to band")
  check((try? await job.download(.activity)) == nil)
  let key = Bytes(repeating: 8, count: 16)
  var alarmList = [BandAlarm(id: 1, hour: 7, minute: 30, days: 1, enabled: true, name: "Wake")]
  let face = Wire.tlv(129, Wire.tlv(130, Wire.tlv(3, Bytes("test".utf8)) + [5, 1, 3]))
  let stress = BandSetting.all.first { $0.service == 32 }!
  band.respond = { service, cmd, data in
    if service == 32 { return [(cmd, Wire.tlv(127, Wire.big(UInt32(100005))))] }
    if service == 8 && cmd == 3 { return [(3, BandAlarm.payload(alarmList))] }
    if service == 8 && cmd == 1 {
      alarmList = try BandAlarm.list(Wire.fields(data)[129]!)
      alarmList[0].days |= 128
      return [(1, [])]
    }
    if service == 39 && cmd == 2 { return [(2, face)] }
    if service == 39 && cmd == 6 {
      let key = Wire.tlv(4, Bytes("test".utf8))
      check(data == [1, 1, 1] + Wire.tlv(130, Wire.tlv(131, key)))
      return [(6, Wire.tlv(130, Wire.tlv(131, key + Wire.tlv(5, Bytes("Ocean".utf8)))))]
    }
    return try base(service, cmd, data)
  }
  band.apply(stress, on: true)
  for _ in 0..<100 where band.working { await Task.yield() }
  check(band.context.requestedValue(for: stress.id) == true && band.progress.contains("20/09"))
  check(band.context.requestedValue(for: "7/22") == nil)
  band.changeAlarm()
  for _ in 0..<100 where band.working { await Task.yield() }
  check(band.context == .alarms && band.alarms == alarmList && !band.progress.contains("20/09"))
  var changed = alarmList[0]
  changed.minute = 32
  band.changeAlarm(changed)
  for _ in 0..<100 where band.working { await Task.yield() }
  check(band.alarms?.first?.minute == 32 && band.progress.contains("Alarms"))
  band.readFaces()
  for _ in 0..<100 where band.working { await Task.yield() }
  check(
    band.faces.first?.displayName == "Ocean" && band.context == .faces && band.faces.first?.current == true && !band.progress.contains("Alarms")
  )
  // An unsupported name lookup must not discard the installed faces.
  band.respond = { service, cmd, _ in
    if service == 39 && cmd == 2 { return [(2, face)] }
    if service == 39 && cmd == 6 { return [(6, Wire.tlv(127, Wire.big(UInt32(100005))))] }
    throw BandError.packet
  }
  band.readFaces()
  for _ in 0..<100 where band.working { await Task.yield() }
  check(band.faces.first?.id == "test" && band.faces.first?.title == nil)
  check(band.progress.contains("Watch faces"))
  band.respond = { service, cmd, data in
    if service == 1 && cmd == 3 { return try base(service, cmd, data) }
    return [(cmd, try OperationReply.payload(service, cmd, Wire.ok, key: key))]
  }
  check(BandSetting.notifications.data(true) == [129, 6, 2, 1, 1, 3, 1, 1])
  check(BandSetting.notifications.data(false) == [129, 6, 2, 1, 0, 3, 1, 0])
  check(MonitorAlert.highPulse.selectionText(nil) == "100 bpm (default)")
  check(MonitorAlert.lowPulse.selectionText(nil) == "60 bpm (default)")
  check(MonitorAlert.lowOxygen.selectionText(nil) == "92% (default)")
  for alert in MonitorAlert.allCases {
    check(alert.choices.contains(alert.defaultValue))
    check(alert.selectionText(999) == alert.selectionText(nil))
    check(alert.selectionText(0) == "Off")
    for value in alert.choices {
      check(alert.selectionText(value) == alert.display(value))
      band.sent = []
      await band.setMonitorAlert(alert, value: value)?.value
      check(band.sent.count == 2 && band.sent[1].0 == 7 && band.sent[1].1 == alert.rawValue)
      let expected: Bytes = value == 0 ? [1, 1, 0] : [1, 1, 1, 2, 1, UInt8(value)]
      check(band.sent[1].2 == expected && band.progress.contains("Sent"))
    }
    band.sent = []
    await band.setMonitorAlert(alert, value: 999)?.value
    check(band.sent.isEmpty)
  }
  let acceptAlert = band.respond
  let testID = UUID().uuidString
  band.preferenceID = testID
  for alert in [MonitorAlert.lowPulse, .lowOxygen] {
    let preference = "alert.\(testID).\(alert.rawValue)"
    defer { UserDefaults.standard.removeObject(forKey: preference) }
    UserDefaults.standard.set(0, forKey: preference)
    for (reply, message) in [(Wire.tlv(127, Wire.big(UInt32(100001))), "Declined"),
                             (Wire.tlv(1, [1]), "Unexpected reply")] {
      band.respond = { service, cmd, data in
        if service == 1 { return try base(service, cmd, data) }
        return [(cmd, reply)]
      }
      await band.setMonitorAlert(alert, value: alert.defaultValue)?.value
      check(band.progress.contains(message))
      check(UserDefaults.standard.object(forKey: preference) as? Int == 0)
    }
    band.respond = acceptAlert
    await band.setMonitorAlert(alert, value: alert.defaultValue)?.value
    check(UserDefaults.standard.integer(forKey: preference) == alert.defaultValue)
  }
  band.preferenceID = nil
  for issue in [WeatherIssue.network, .location, .disabled] {
    band.sent = []
    await band.reportWeatherIssue(issue)?.value
    check(band.sent.count == 2 && band.sent[1].0 == 15 && band.sent[1].1 == 12)
    check(band.sent[1].2 == [129, 3, 2, 1, issue.rawValue])
    check(try Wire.frames([15, 12] + Cipher.wrap(issue.payload, key: key), limit: 244)[0].count == 52)
  }
  let supportedReply = band.respond
  band.respond = { service, cmd, data in
    check(service == 1 && cmd == 3)
    let query = try Wire.fields(Wire.fields(data)[129]!)
    return [(3, Wire.tlv(129, [2, 1, query[2]![0], 4, 1, 0]))]
  }
  band.sent = []
  await band.reportWeatherIssue(.disabled)?.value
  await band.setMonitorAlert(.highPulse, value: 120)?.value
  check(band.sent.count == 2 && band.progress.contains("Not supported"))
  band.respond = supportedReply
  for setting in BandSetting.all + [.notifications] {
    for value in [true, false] {
      band.apply(setting, on: value)
      for _ in 0..<100 where band.working { await Task.yield() }
      check(!band.working && band.context.requestedValue(for: setting.id) == value)
      check(band.progress == setting.title + " · Sent to band")
      check(band.sent.last?.2 == setting.data(value) || setting.service == 32)
    }
  }
  expectedTimeouts = 1
  band.respond = { service, cmd, data in
    if service == 32 { return [] }
    return try base(service, cmd, data)
  }
  band.apply(stress, on: true)
  for _ in 0..<100 where band.working { await Task.yield() }
  check(expectedTimeouts == 0 && band.progress.contains("No confirmation"))
  print("Isolated device results, alarm readback, faces and all switch directions passed")
}

enum AutomaticBackup { static func write(_ rows: [Sample]) async throws {} }

@MainActor enum PrivateItem {
  private static var items = [String: Data]()
  static func save(_ data: Data, account: String) throws { items[account] = data }
  static func read(_ account: String) throws -> Data? { items[account] }
}
