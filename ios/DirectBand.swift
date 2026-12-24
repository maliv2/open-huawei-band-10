import AudioToolbox
import AVFAudio
import Combine
import CoreBluetooth
import CoreLocation
import Foundation
import MediaPlayer
import UIKit

// All delegate callbacks, location fixes and writes are serialized on the main queue.
@MainActor
final class DirectBand: NSObject, ObservableObject, @preconcurrency CBCentralManagerDelegate,
  @preconcurrency CBPeripheralDelegate
{
  @Published var devices: [CBPeripheral] = []
  @Published var busy = false
  @Published var status = ""
  @Published var confirmPair = false
  @Published var offerRePair = false
  @Published var ready = false
  @Published var notificationsAllowed = false
  @Published var battery: UInt8?
  @Published var gps = ""
  @Published var trace = GPSTrace()
  @Published var locating = false
  @Published var ringing = false
  private var alertTimer: Timer?
  private var ringTimer: Timer?
  private var stopAttempts = 0
  private var pendingStop: String? { band.map { "stopAlert." + $0.identifier.uuidString } }
  private var canLocate = false
  @Published var working = false
  @Published var progress = ""
  @Published var context = OperationContext.device
  @Published var syncStatus = ""
  @Published var wristSupported: Bool?
  private var schedule = ConnectionSchedule()
  private(set) var pendingSync = false
  var needsPreferenceSync = true
  func checkSchedule() {
    guard confirmed, !needsSetup else { return }
    if let (target, profile) = pairingProfile {
      guard canSync, target == band?.identifier else { return }
      pairingProfile = nil
      if let payload = try? profile.packet(capabilities: deviceCapabilities) {
        writeSetting(7, 2, payload)
      }
      return
    }
    sendPendingWeatherIssue()
    if schedule.takeDue(at: Date(), available: true) {
      RefreshDelegate.schedule(schedule.next)
      pendingSync = true
      requestBandWeather()
    }
    // A short background window may end before a full archive read finishes.
    if pendingSync, canSync,
      UIApplication.shared.applicationState == .active || !weatherBusy
    {
      pendingSync = false
      sync()
      return
    }
    if needsPreferenceSync, canSync {
      needsPreferenceSync = false
      syncSavedPreferences()
    }
  }
  func openInventory(_ scope: OperationContext) async {
    guard let source = preferenceID else { return }
    while working || configuring || locating {
      if context == scope && working { return }
      do { try await Task.sleep(nanoseconds: 150_000_000) } catch { return }
      guard preferenceID == source else { return }
    }
    guard !Task.isCancelled, canSync else { return }
    if scope == .faces { readFaces() }
    if scope == .alarms { changeAlarm() }
  }
  func refresh() async {
    guard canSync else {
      if !confirmed { syncStatus = label("Connect your band first", "Önce bilekliği bağlayın") }
      return
    }
    await sync()?.value
  }
  @Published var alarms: [BandAlarm]?
  @Published var faces = [Face]()
  var measurementSaved: ((BandSync, Sample, String) -> Void)?
  var operation: BandSync?
  let archive = HealthArchive()
  var canSync: Bool {
    confirmed && ready && !configuring && !recording && !working && !locating
      && capture == .idle
  }

  func interrupt() {
    operation?.cancel()
    operation = nil
    working = false
    progress = ""
    context = .device
  }

  @Published var configuring = false
  @Published var confirmed = false
  @Published var needsSetup = false
  @Published var reconnect = UserDefaults.standard.object(forKey: "automaticBand") as? Bool ?? true
  {
    didSet { UserDefaults.standard.set(reconnect, forKey: "automaticBand") }
  }
  private var manuallyStopped = false
  private var automaticTarget: UUID?
  private var rePairTarget: UUID?
  private var forcePair = false
  func disconnect() {
    manuallyStopped = true
    stop()
  }
  func resumeSavedBand() {
    guard reconnect, !manuallyStopped, !offerRePair, !busy, manager == nil,
      let id = UUID(uuidString: UserDefaults.standard.string(forKey: "band") ?? ""),
      (try? BandIdentity.read(id)) != nil
    else { return }
    scan(target: id)
  }
  @Published private(set) var capture = BandCapture.idle
  var captureChanged: ((BandCapture) -> Void)?

  func cancelCapture() {
    guard capture != .idle else { return }
    capture = .idle
    captureChanged?(.idle)
  }

  private func followBand(_ enabled: Bool) {
    let old = capture
    _ = capture.update(enabled: enabled, confirmed: confirmed && ready)
    guard capture != old else { return }
    captureChanged?(capture)
  }
  @Published private(set) var diagnostic = ""
  private var pendingMode: BandSetup.Mode?
  private var awaitingBond = false
  private var bondTimer: Timer?
  private var renewed = false
  private var setup: BandSetup?
  private var setupTimer: Timer?
  private var offlineKey: String { "offline." + client }

  private let service = CBUUID(string: "FE86")
  private let writeID = CBUUID(string: "FE01")
  private let notifyID = CBUUID(string: "FE02")
  private var manager: CBCentralManager?
  var preferenceID: String? { band?.identifier.uuidString }
  private var band: CBPeripheral?
  private var writer: CBCharacteristic?
  private var queue = [Data]()
  var congested: Bool { queue.count > 12 }
  private var waiting = false
  private var decoder = Wire.Decoder()
  private var slice = 20
  private var watchdog: Timer?
  private var poll: Timer?
  private var phase: UInt8 = 0
  private var gcm = false
  private var client = ""
  private var identity: BandIdentity?
  private var exchange: HiChain?
  private var key = Bytes()
  var gpsSetup = GPSSetup()
  private var closingGPS = false
  private var gpsRequested = false
  private var gpsDeadline: Timer?
  private var recording = false
  private var mask: UInt8?
  private var batch = GPSBatch()
  private var lastFix: CLLocation?
  private var total = 0.0
  private var reconnects = 0
  private var pendingGPS = 0
  private var acknowledged = 0
  private var hostedVolumeView: MPVolumeView?
  private var volumeObserver: NSKeyValueObservation?
  private var audioSessionReady = false
  private var requestedVolume: UInt8?
  private var volumeCheck: Timer?
  @Published private(set) var volumeWarning = false
  @Published private(set) var volumeDiagnostic = ""
  private var musicOpen = false
  private var lastTrack = Bytes()

  func scan(target: UUID? = nil) {
    guard !busy else { return }
    if !forcePair {
      offerRePair = false
      rePairTarget = nil
    }
    pairingStages = []
    manuallyStopped = false
    automaticTarget = target
    diagnostic = ""
    busy = true
    status = label("Searching for Band 10…", "Band 10 aranıyor…")
    manager = CBCentralManager(delegate: self, queue: .main)
    deadline(45)
  }

  private var pairingProfile: (UUID, BandProfile)?
  // A profile storage error must not interrupt the Bluetooth bond after HiChain.
  @Published private(set) var unsavedProfile: (id: String, value: BandProfile)?

  func saveProfile(_ profile: BandProfile, for id: String) throws {
    do {
      try profile.save(for: id)
      unsavedProfile = nil
    } catch {
      unsavedProfile = (id, profile)
      throw error
    }
  }

  func pair(with profile: BandProfile, reset: Bool) {
    try? profile.saveLocal()
    if !reset {
      guard let id = band?.identifier, identity == nil else { return }
      pairingProfile = (id, profile)
      pendingMode = .activate
      connect()
      return
    }
    guard let target = rePairTarget, !busy else { return }
    offerRePair = false
    pairingProfile = (target, profile)
    pendingMode = .activate
    forcePair = true
    scan(target: target)
  }

  private func deadline(_ seconds: Double) {
    watchdog?.invalidate()
    watchdog = mainTimer(withTimeInterval: seconds, repeats: false) { [weak self] _ in
      self?.stop(
        label(
          "Timed out. Check Bluetooth and disconnect the previous host.",
          "Süre doldu. Bluetooth’u kontrol et ve önceki bağlantıyı kapat."))
    }
  }

  private func clearSession() {
    weatherJob?.cancel()
    weatherJob = nil
    weatherBusy = false
    weatherRequested = false
    lastWeatherRequest = nil
    weatherPacketDetails = ""
    weatherCommands = nil
    pendingWeatherIssue = nil
    deviceCapabilities = []
    if locating { try? send(55, 1, Find.payload(false)) }
    alertTimer?.invalidate()
    phoneAlert(false)
    locating = false
    canLocate = false
    cancelCapture()
    interrupt()
    schedule.disconnect()
    pendingSync = false
    needsPreferenceSync = true
    RefreshDelegate.schedule(nil)
    wristSupported = nil
    faces = []
    alarms = nil
    watchdog?.invalidate()
    poll?.invalidate()
    setupTimer?.invalidate()
    bondTimer?.invalidate()
    bondTimer = nil
    awaitingBond = false
    setup = nil
    configuring = false
    confirmed = false
    needsSetup = false
    queue.removeAll()
    waiting = false
    decoder = Wire.Decoder()
    writer = nil
    phase = 0
    slice = 20
    exchange = nil
    key = []
    battery = nil
    ready = false
    notificationsAllowed = false
    gpsDeadline?.invalidate()
    gpsSetup = GPSSetup()
    closingGPS = false
    gpsRequested = false
    mask = nil
    pendingGPS = 0
    gps = ""
    lastFix = nil
    clearVolumeRequest()
    hostedVolumeView?.removeFromSuperview()
    hostedVolumeView = nil
    volumeObserver?.invalidate()
    volumeObserver = nil
    audioSessionReady = false
    musicOpen = false
    lastTrack = []
  }

  func stop(_ message: String = "") {
    automaticTarget = nil
    pendingMode = nil
    renewed = false
    clearSession()
    if manager?.state == .poweredOn { manager?.stopScan() }
    if let band {
      band.delegate = nil
      manager?.cancelPeripheralConnection(band)
    }
    manager?.delegate = nil
    manager = nil
    band = nil
    devices = []
    identity = nil
    client = ""
    confirmPair = false
    pairingProfile = nil
    forcePair = false
    busy = false
    status = message
    reconnects = 0
  }

  func centralManagerDidUpdateState(_ central: CBCentralManager) {
    guard central === manager else { return }
    switch central.state {
    case .poweredOn:
      if let id = automaticTarget {
        if let known = central.retrievePeripherals(withIdentifiers: [id]).first {
          add(known, name: known.name)
        } else {
          central.scanForPeripherals(withServices: nil)
        }
        return
      }
      for device in central.retrieveConnectedPeripherals(withServices: [service]) {
        add(device, name: device.name)
      }
      if let saved = UserDefaults.standard.string(forKey: "band"),
        let uuid = UUID(uuidString: saved)
      {
        for device in central.retrievePeripherals(withIdentifiers: [uuid]) {
          add(device, name: device.name)
        }
      }
      central.scanForPeripherals(withServices: nil)
    case .unknown, .resetting: break
    default:
      stop(label("Allow Bluetooth and switch it on.", "Bluetooth izni ver ve Bluetooth’u aç."))
    }
  }

  private func add(_ device: CBPeripheral, name: String?) {
    if let target = automaticTarget {
      guard band == nil, device.identifier == target else { return }
      select(device)
      return
    }
    guard band == nil, name?.uppercased().contains("BAND 10") == true,
      !devices.contains(where: { $0.identifier == device.identifier })
    else { return }
    devices.append(device)
    status = label("Select your band", "Bilekliğini seç")
  }

  func centralManager(
    _ central: CBCentralManager, didDiscover peripheral: CBPeripheral,
    advertisementData: [String: Any], rssi RSSI: NSNumber
  ) {
    guard central === manager else { return }
    add(
      peripheral,
      name: advertisementData[CBAdvertisementDataLocalNameKey] as? String ?? peripheral.name)
  }

  func select(_ device: CBPeripheral) {
    manager?.stopScan()
    devices = []
    band = device
    do {
      if forcePair {
        identity = nil
        connect()
        return
      }
      identity = try BandIdentity.read(device.identifier)
      if identity == nil {
        if automaticTarget != nil {
          stop(label("Select your band", "Bilekliğini seç"))
          return
        }
        watchdog?.invalidate()
        confirmPair = true
      } else {
        connect()
      }
    } catch { fail(error) }
  }

  private func connect() {
    guard let band else { return }
    if (forcePair || identity == nil) && pairingProfile?.0 != band.identifier {
      stop(label("Enter your profile before pairing.", "Eşleştirmeden önce profilini gir."))
      return
    }
    band.delegate = self
    status = label("Connecting…", "Bağlanıyor…")
    deadline(35)
    manager?.connect(band, options: [CBConnectPeripheralOptionRequiresANCS: true])
  }

  func centralManager(
    _ central: CBCentralManager, didFailToConnect peripheral: CBPeripheral, error: Error?
  ) {
    if central === manager {
      stop(error?.localizedDescription ?? label("Connection failed", "Bağlanamadı"))
    }
  }

  func centralManager(
    _ central: CBCentralManager, didDisconnectPeripheral peripheral: CBPeripheral, error: Error?
  ) {
    guard central === manager, peripheral === band else { return }
    notePairing(awaitingBond ? "SMP ↓" : "↓")
    clearSession()
    if pendingMode != nil && identity != nil {
      connect()
    } else if reconnect && identity != nil && reconnects < 3 {
      reconnects += 1
      connect()
    } else {
      stop(label("Band disconnected", "Bileklik bağlantısı kesildi"))
    }
  }

  func centralManager(_ central: CBCentralManager, didConnect peripheral: CBPeripheral) {
    guard central === manager, peripheral === band else { return }
    trace = GPSTrace()
    notificationsAllowed = peripheral.ancsAuthorized
    peripheral.discoverServices(nil)
  }

  func centralManager(
    _ central: CBCentralManager, didUpdateANCSAuthorizationFor peripheral: CBPeripheral
  ) {
    if peripheral === band { notificationsAllowed = peripheral.ancsAuthorized }
  }

  func peripheral(_ p: CBPeripheral, didDiscoverServices error: Error?) {
    guard p === band else { return }
    guard let services = p.services, let svc = services.first(where: { $0.uuid == service }) else {
      fail(BandError.unsupported)
      return
    }
    p.discoverCharacteristics([writeID, notifyID], for: svc)
  }

  func peripheral(
    _ p: CBPeripheral, didDiscoverCharacteristicsFor service: CBService, error: Error?
  ) {
    guard p === band, service.uuid == self.service else { return }
    guard let tx = service.characteristics?.first(where: { $0.uuid == writeID }),
      tx.properties.contains(.write) || tx.properties.contains(.writeWithoutResponse),
      let rx = service.characteristics?.first(where: { $0.uuid == notifyID })
    else {
      fail(BandError.unsupported)
      return
    }
    writer = tx
    p.setNotifyValue(true, for: rx)
  }

  func peripheral(
    _ p: CBPeripheral, didUpdateNotificationStateFor ch: CBCharacteristic, error: Error?
  ) {
    guard p === band, ch.uuid == notifyID else { return }
    defer { checkSchedule() }
    guard ch.isNotifying else {
      fail(error ?? BandError.unsupported)
      return
    }
    do { try request(1, [1, 0, 2, 0, 3, 0, 4, 0, 0x0d, 0]) } catch { fail(error) }
  }

  private func fail(_ error: Error) {
    switch error {
    case BandError.keychain: stop(label("Keychain unavailable", "Anahtarlığa erişilemedi"))
    case BandError.unsupported:
      stop(label("Unsupported Band 10 protocol", "Bileklik protokolü desteklenmiyor"))
    default:
      let stage = String(format: "%02X", phase)
      stop(label("Band session failed", "Bileklik oturumu açılamadı") + " · " + stage)
    }
  }

  private func pump() {
    guard let p = band, let tx = writer, !waiting else { return }
    let ack = !tx.properties.contains(.writeWithoutResponse) && tx.properties.contains(.write)
    while !queue.isEmpty {
      if !ack && !p.canSendWriteWithoutResponse { return }
      waiting = ack
      p.writeValue(queue.removeFirst(), for: tx, type: ack ? .withResponse : .withoutResponse)
      if ack { return }
    }
  }

  func peripheralIsReady(toSendWriteWithoutResponse peripheral: CBPeripheral) {
    if peripheral === band { pump() }
  }

  func peripheral(_ p: CBPeripheral, didWriteValueFor ch: CBCharacteristic, error: Error?) {
    guard p === band, ch.uuid == writeID else { return }
    if let error {
      fail(error)
      return
    }
    waiting = false
    pump()
  }

  func send(_ service: UInt8, _ command: UInt8, _ data: Bytes, clear: Bool = false) throws {
    guard queue.count < 256 else { throw BandError.packet }
    let payload = key.isEmpty || clear ? data : try Cipher.wrap(data, key: key)
    let frames = try Wire.frames([service, command] + payload, limit: slice)
    queue += frames
    if service == 0x18 || (service == 1 && [0x10, 0x3f].contains(command)) {
      trace.record(
        service, command, outgoing: true, encrypted: !key.isEmpty,
        code: data == Wire.ok ? 100000 : nil,
        firstFrameBytes: frames.first?.count,
        tags: service == 1 && command == 0x10 ? (try? Wire.fields(data).keys.sorted()) ?? [] : [])
    }
    pump()
  }

  private func request(_ command: UInt8, _ data: Bytes, timeout: Double = 15) throws {
    if command != 0x28 { notePairing(String(format: "01/%02X", command)) }
    phase = command
    deadline(timeout)
    try send(1, command, data)
  }

  func peripheral(_ p: CBPeripheral, didUpdateValueFor ch: CBCharacteristic, error: Error?) {
    guard p === band, ch.uuid == notifyID else { return }
    defer { checkSchedule() }
    guard let data = ch.value, error == nil else {
      fail(error ?? BandError.packet)
      return
    }
    do {
      for body in try decoder.receive(data) {
        let service = body[0]
        let cmd = body[1]
        if !ready && (service != 1 || cmd != phase) {
          let outer = try? Wire.fields(Array(body.dropFirst(2)))
          trace.record(service, cmd, outgoing: false, encrypted: outer?[126] != nil, ignored: true)
          continue
        }
        if ready, let operation, operation.expects(service, cmd) {
          do {
            let payload = Array(body.dropFirst(2))
            let plain = try OperationReply.payload(service, cmd, payload, key: key)
            let routed: UInt8 =
              service == 39 && cmd == 5 ? 255 : (service == 39 && cmd == 9 ? 254 : cmd)
            operation.receive(routed, plain)
          } catch { operation.reject(error) }
          continue
        }
        if ready && ![1, 11, 15, 55, 0x18, 0x1a, 0x25].contains(service) { continue }
        if ready {
          let reply = try BandReply.decode(
            body, key: key, setup: setup, awaitingGPS: pendingGPS > 0,
            closingGPS: closingGPS, gpsSetup: gpsSetup)
          if service == 0x18 || (service == 1 && [0x10, 0x3f].contains(cmd)) {
            let outer = try Wire.fields(Array(body.dropFirst(2)))
            var result = Wire.integer(outer[127])
            var tags = [UInt8]()
            if case .fields(let fields) = reply {
              result = Wire.integer(fields[127])
              if result == nil && (service == 0x18 || cmd == 0x10) {
                tags = fields.keys.sorted()
              }
            }
            trace.record(
              service, cmd, outgoing: false, encrypted: outer[126] != nil,
              code: result, ignored: reply == .ignored, tags: tags)
          }
          switch reply {
          case .ignored: continue
          case .expired:
            let stage = String(format: "%02X/%02X · 0x000186A4", service, cmd)
            diagnostic = stage
            guard !renewed, reconnect, setup?.steps.first != .agreement else {
              stop(label("Session rejected", "Oturum reddedildi") + " · " + stage)
              return
            }
            let mode: BandSetup.Mode =
              setup?.mode == .activate && needsSetup
              ? .activate : (needsSetup ? .session : .offline)
            renewed = true
            restart(mode)
            return
          case .fields(let fields):
            try handle(service, cmd, fields)
            if !ready { return }
          }
        } else {
          try authenticate(cmd, Wire.fields(Array(body.dropFirst(2))), p)
        }
      }
    } catch { fail(error) }
  }

  // Only stage names and command numbers, never packet contents or identifiers.
  private func notePairing(_ stage: String) {
    guard pairingProfile != nil else { return }
    pairingStages = Array((pairingStages + [stage]).suffix(24))
  }
  @Published private(set) var pairingStages = [String]()

  private func begin(_ secret: Bytes, first: Bool) throws {
    notePairing(first ? "01/28 P" : "01/28 S")
    let auth = try HiChain(client: client, secret: secret, first: first)
    exchange = auth
    if first { status = label("Confirm on the band", "Bileklikte eşleştirmeyi onayla") }
    try request(0x28, auth.start(), timeout: first ? 90 : 15)
  }

  private func authenticate(_ cmd: UInt8, _ f: Fields, _ p: CBPeripheral) throws {
    switch cmd {
    case 1:
      guard f[5]?.dropFirst().first == 1, f[7] == [4] else { throw BandError.unsupported }
      slice = max(
        20, min(244, Wire.integer(f[2]) ?? 20, p.maximumWriteValueLength(for: .withoutResponse)))
      gcm = f[12] == [1]
      client = try (forcePair ? nil : identity)?.client ?? HiChain.newClient()
      let params = Wire.linkParams(
        client: client, pair: forcePair || identity == nil || pendingMode == .activate,
        model: UIDevice.current.model, gcm: gcm)
      try request(0x33, params)
    case 0x33:
      let method =
        Wire.integer(f[127]) ?? Wire.integer(f[2]).map { f[1] == [4] ? $0 ^ 4 : $0 }
        ?? (f[1] == [1] ? 100000 : -1)
      if let identity, !forcePair {
        guard method == 6 || method == 100000 else {
          rePairTarget = p.identifier
          offerRePair = true
          stop(
            label(
              "Band rejected the saved key. If the band was reset, pair it again.",
              "Bileklik kayıtlı anahtarı reddetti. Bileklik sıfırlandıysa yeniden eşleştir."
            ))
          return
        }
        try begin(identity.token, first: false)
      } else {
        guard method == 5 || method == 100000 else { throw BandError.authentication }
        try request(0x2c, [1, 0], timeout: 35)
      }
    case 0x2c: try begin(Cipher.pin(f, gcm: gcm), first: true)
    case 0x28:
      if awaitingBond {
        if HiChain.bondComplete(f) {
          awaitingBond = false
          notePairing("SMP ✓")
          // Let duplicate SMP notifications drain before renewing HiChain.
          bondTimer?.invalidate()
          bondTimer = mainTimer(withTimeInterval: 1, repeats: false) { [weak self] _ in
            self?.restart(.activate)
          }
        }
        return
      }
      if bondTimer != nil { return }
      guard var auth = exchange else { throw BandError.authentication }
      let next = try auth.advance(f)
      exchange = auth
      switch next {
      case .ignore: break
      case .send(let message): try request(0x28, message)
      case .paired(let saved):
        try saved.save(p.identifier)
        if let (target, profile) = pairingProfile, target == p.identifier {
          try? saveProfile(profile, for: target.uuidString)
        }
        UserDefaults.standard.removeObject(forKey: "profileSent." + p.identifier.uuidString)
        UserDefaults.standard.removeObject(forKey: offlineKey)
        forcePair = false
        rePairTarget = nil
        offerRePair = false
        identity = saved
        exchange = nil
        pendingMode = .activate
        awaitingBond = true
        watchdog?.invalidate()
        status = label("Confirm Bluetooth pairing on iPhone", "iPhone’da Bluetooth eşleştirmesini onayla")
        notePairing("HiChain ✓")
        // ANCS permission does not indicate completion of the Bluetooth bond.
        bondTimer?.invalidate()
        bondTimer = mainTimer(withTimeInterval: 30, repeats: false) { [weak self] _ in
          guard let self, self.awaitingBond else { return }
          self.notePairing("SMP ?")
          self.awaitingBond = false
          self.bondTimer = nil
          self.restart(.activate)
        }
      case .session(let session):
        exchange = nil
        key = session
        watchdog?.invalidate()
        ready = true
        resetGPS()
        phase = 0
        UserDefaults.standard.set(p.identifier.uuidString, forKey: "band")
        needsSetup = !UserDefaults.standard.bool(forKey: offlineKey)
        let mode = pendingMode ?? (needsSetup ? .session : .offline)
        pendingMode = nil
        ticks = 0
        startSetup(mode)
        poll = mainTimer(withTimeInterval: 5, repeats: true) { [weak self] _ in
          self?.tick()
        }
      }
    default: throw BandError.packet
    }
  }

  func activate() {
    guard ready, needsSetup, !configuring, !recording else { return }
    diagnostic = ""
    renewed = false
    restart(.activate)
  }

  // Start activation immediately after HiChain, before regular initialization
  // can consume the short session window on an unconfigured band.
  private func restart(_ mode: BandSetup.Mode) {
    guard let manager, let band, identity != nil else { return }
    pendingMode = mode
    clearSession()
    band.delegate = nil
    status = label("Renewing HiChain…", "HiChain yenileniyor…")
    deadline(15)
    manager.cancelPeripheralConnection(band)
  }

  private func startSetup(_ mode: BandSetup.Mode) {
    confirmed = false
    configuring = true
    setup = BandSetup(mode)
    do { try sendNext() } catch { fail(error) }
  }

  private func endSetup(_ message: String) {
    setupTimer?.invalidate()
    setup = nil
    configuring = false
    status = message
  }

  private func sendNext() throws {
    guard let setup else { return }
    guard let (service, cmd, payload) = setup.packet() else {
      notePairing("✓")
      confirmed = true
      if let config = gpsSetup.start(setup.gpsCommands) {
        try send(0x18, 4, config)
      }
      detectMusic()
      deviceCapabilities = setup.capabilities
      canLocate = setup.supports(79) && setup.supports(83)
      if let pendingStop, UserDefaults.standard.bool(forKey: pendingStop) {
        locating = true
        stopAttempts = 0
        stopAlert()
      }
      reconnects = 0
      endSetup(
        needsSetup
          ? label("Complete account-free setup to finish pairing", "Eşleştirmeyi bitirmek için hesapsız kurulumu tamamla")
          : label("Band confirmed connection status", "Bileklik bağlantı durumunu onayladı"))
      if !needsSetup {
        if gpsRequested && !recording { followBand(true) }
        schedule.connect(at: Date())
        checkSchedule()
      }
      return
    }
    let stage = String(format: "%02X/%02X", service, cmd)
    notePairing(stage)
    status = label("HiChain connected · Setup", "HiChain bağlı · Kurulum") + " " + stage
    if setup.steps.first == .wear {
      // 01/3E has no response. Give the firmware time before querying wear status.
      let name = band?.name ?? "iPhone"
      try send(1, 0x3e, [1, 1, 1] + Wire.tlv(2, Bytes(name.utf8)) + [3, 1, 0])
      setupTimer = mainTimer(withTimeInterval: 0.05, repeats: false) { [weak self] _ in
        do { try self?.sendSetup(service, cmd, payload, stage) } catch { self?.fail(error) }
      }
    } else {
      try sendSetup(service, cmd, payload, stage)
    }
  }

  private func sendSetup(_ service: UInt8, _ cmd: UInt8, _ data: Bytes, _ stage: String) throws {
    try send(service, cmd, data)
    setupTimer = mainTimer(withTimeInterval: 8, repeats: false) { [weak self] _ in
      guard let self else { return }
      self.diagnostic = stage + " · " + label("Timeout", "Zaman aşımı")
      if self.setup?.skipOptionalRead() == true {
        do { try self.sendNext() } catch { self.fail(error) }
      } else {
        self.endSetup(label("No setup response", "Kurulum yanıtı gelmedi") + " · " + stage)
      }
    }
  }

  private var ticks = 0
  private func tick() {
    checkSchedule()
    ticks += 1
    do {
      if !configuring && !needsSetup && ticks % 5 == 0 { try send(1, 8, [1, 0]) }
      if confirmed && !needsSetup && !working { try? track(force: false) }
    } catch { fail(error) }
  }

  private func handle(_ service: UInt8, _ cmd: UInt8, _ f: Fields) throws {
    if var current = setup, let (expected, command, _) = current.packet(),
      expected == service, command == cmd
    {
      setupTimer?.invalidate()
      do {
        let wasAccepted = current.accepted
        try current.advance(f)
        if current.accepted && !wasAccepted {
          UserDefaults.standard.set(true, forKey: offlineKey)
          needsSetup = false
        }
        setup = current
        try sendNext()
      } catch {
        let code = Wire.integer(f[127]).map { String(format: " · 0x%08X", UInt32($0)) } ?? ""
        diagnostic = String(format: "%02X/%02X", service, cmd) + code
        endSetup(
          label("Setup not confirmed", "Kurulum onaylanmadı")
            + String(format: " · %02X/%02X", service, cmd) + code)
      }
    }
    switch (service, cmd) {
    case (11, 1), (55, 1):
      if let start = Find.phone(service, f) {
        phoneAlert(start)
        try send(service, cmd, Wire.ok)
      } else if service == 55 && locating && stopAttempts > 0,
        Wire.integer(f[127]) == 100000 || f[1] == Bytes("findDevice".utf8)
          || f[2] == Bytes("findDevice".utf8)
      {
        alertTimer?.invalidate()
        locating = false
        if let pendingStop { UserDefaults.standard.removeObject(forKey: pendingStop) }
        progress = label("Find alert stopped", "Bulma uyarısı durdu")
      }
    case (1, 8):
      if let result = Wire.integer(f[127]), result != 100000 {
        diagnostic =
          label("Battery query declined", "Pil sorgusu reddedildi")
          + String(format: " · 01/08 · 0x%08X", UInt32(result))
        return
      }
      if let level = (f[1] ?? f[2])?.first, level <= 100 { battery = level }
    case (1, 0x10) where f[127] == nil:
      let reply = Wire.phoneInfo(f, major: ProcessInfo.processInfo.operatingSystemVersion.majorVersion)
      if !reply.isEmpty { try send(1, 0x10, reply) }
    case (15, 4) where confirmed:
      switch WeatherEvent.parse(f) {
      case .refresh:
        try send(15, 4, WeatherEvent.ack)
        requestBandWeather(fromBand: true)
      case .acknowledge:
        try send(15, 4, WeatherEvent.ack)
      case .ignore:
        break
      }
    case (0x18, 4), (0x18, 6), (0x18, 7):
      let coords = (SavedWeather.current?.city ?? SavedWeather.chosen).map {
        ($0.latitude, $0.longitude)
      }
      for (command, payload) in gpsSetup.receive(cmd, f, location: coords) {
        try send(0x18, command, payload)
      }
    case (0x18, 2), (0x18, 8):
      switch GPSControl.parse(cmd, f) {
      case .ignore: return
      case .stop:
        guard gpsRequested else { return }
        closingGPS = pendingGPS > 0
        gpsRequested = false
        resetGPS()
        followBand(false)
      case .start:
        closingGPS = false
        try send(0x18, 2, Wire.ok)
        if gpsRequested && recording { return }
        gpsRequested = true
        resetGPS()
        if recording { try requestGPS() } else { followBand(true) }
      }
    case (0x18, 3) where closingGPS && Wire.integer(f[127]) == 0x1e465:
      closingGPS = false
      gps = label("Band GPS session ended", "Bileklik GPS oturumu sona erdi")
    case (0x18, 1) where gpsRequested && recording:
      gpsDeadline?.invalidate()
      guard let options = try? Wire.fields(f[0x81] ?? []),
        let bits = options[2]?.first, (options[3]?.first ?? 1) <= 2, bits & 0xdf != 0
      else {
        gps = label("Unsupported GPS format", "GPS biçimi desteklenmiyor")
        return
      }
      batch = GPSBatch(options: options)
      mask = bits
      gps = label(
        "Band requested GPS · Waiting for a fix", "Bileklik GPS istedi · Konum bekleniyor")
      if let recentFix { location(recentFix) }
    case (0x18, 3) where mask != nil && pendingGPS > 0:
      pendingGPS -= 1
      if Wire.integer(f[127]) == 100000 {
        acknowledged += 1
        gps = label("GPS packet acknowledged", "GPS paketi onaylandı") + " · \(acknowledged)"
      } else {
        mask = nil
        pendingGPS = 0
        gps = label("Band declined GPS", "Bileklik GPS verisini reddetti")
      }
    case (0x25, 1...3): try media(cmd, f)
    default: break
    }
  }

  private func requestGPS() throws {
    gps = label("Checking band GPS support…", "GPS desteği sorgulanıyor…")
    try send(0x18, 1, [0x81, 0])
    gpsDeadline = mainTimer(withTimeInterval: 10, repeats: false) { [weak self] _ in
      self?.gps = label(
        "No GPS parameters from the band. Recording on iPhone.",
        "Bileklik GPS bilgisi vermedi. Kayıt iPhone’da sürüyor.")
    }
  }

  private func resetGPS() {
    gpsDeadline?.invalidate()
    mask = nil
    pendingGPS = 0
    batch = GPSBatch()
    total = 0
    acknowledged = 0
    lastFix = nil
    gps =
      gpsRequested
      ? label("Start GPS recording", "GPS kaydını başlat")
      : label("Waiting for a band GPS request", "Bileklikten GPS isteği bekleniyor")
  }

  private(set) var deviceCapabilities = Bytes()
  @Published private(set) var weatherBusy = false
  @Published private(set) var weatherNote = ""
  @Published var weatherPacketDetails = ""
  var weatherCommands: Set<UInt8>?
  @Published private(set) var weatherReports = !UserDefaults.standard.bool(forKey: "weatherReportsOff")
  private var weatherJob: Task<Void, Never>?
  private var pendingWeatherIssue: WeatherIssue?

  func setWeatherReports(_ enabled: Bool) {
    guard weatherReports != enabled else { return }
    weatherReports = enabled
    UserDefaults.standard.set(!enabled, forKey: "weatherReportsOff")
    stopPCWeather()
    pendingWeatherIssue = nil
    lastWeatherRequest = nil
    weatherNote = ""
    if enabled {
      refreshWeather(send: confirmed)
    } else if confirmed {
      queueWeatherIssue(.disabled)
    }
  }

  private func queueWeatherIssue(_ issue: WeatherIssue) {
    guard confirmed, !needsSetup else { return }
    pendingWeatherIssue = issue
    sendPendingWeatherIssue()
  }

  private func sendPendingWeatherIssue() {
    guard let issue = pendingWeatherIssue, canSync else { return }
    pendingWeatherIssue = nil
    reportWeatherIssue(issue)
  }

  private var weatherRequested = false
  private var lastWeatherRequest: TimeInterval?
  private func requestBandWeather(fromBand: Bool = false) {
    guard weatherReports else {
      if fromBand { queueWeatherIssue(.disabled) }
      return
    }
    if weatherBusy {
      weatherRequested = true
      return
    }
    let now = ProcessInfo.processInfo.systemUptime
    if !fromBand, let lastWeatherRequest, now - lastWeatherRequest < 30 { return }
    lastWeatherRequest = now
    refreshWeather(send: true)
  }

  func stopPCWeather() {
    weatherJob?.cancel()
    weatherJob = nil
    weatherBusy = false
    weatherRequested = false
    if working && context == .weather { interrupt() }
  }

  func refreshWeather(_ selection: City? = nil, send: Bool) {
    guard weatherReports else {
      weatherNote = label("Weather reports off", "Hava raporları kapalı")
      return
    }
    pendingWeatherIssue = nil
    let defaults = UserDefaults.standard
    let fixed = defaults.bool(forKey: "fixedWeather")
    if fixed, let selection {
      defaults.set(try? JSONEncoder().encode(selection), forKey: "chosenWeatherCity")
    }
    weatherJob?.cancel()
    if working && context == .weather { interrupt() }
    weatherRequested = send || weatherRequested
    weatherBusy = true
    weatherNote = ""
    let source = preferenceID
    weatherJob = Task { @MainActor [weak self] in
      guard let self, !Task.isCancelled else { return }
      let budget = WeatherBudget()
      defer { budget.end() }
      defer {
        if !Task.isCancelled {
          self.weatherBusy = false
          self.weatherRequested = false
          self.weatherJob = nil
          self.checkSchedule()
        }
      }
      @MainActor func notifyFailure(_ issue: WeatherIssue) {
        if !Task.isCancelled, self.weatherRequested, source != nil, self.preferenceID == source {
          self.queueWeatherIssue(issue)
        }
      }
      let city: City
      var locationTime: Date?
      if fixed {
        guard let chosen = SavedWeather.chosen else {
          self.weatherNote = label("Choose a city.", "Bir şehir seçin.")
          notifyFailure(.location)
          return
        }
        city = chosen
      } else {
        let locator = WeatherLocation()
        guard let nearby = await locator.resolve() else {
          if !Task.isCancelled {
            self.weatherNote = label(
              "Location unavailable. Allow location access or choose a fixed city.",
              "Konum alınamadı. Konum izni verin veya sabit şehir seçin.")
            notifyFailure(.location)
          }
          return
        }
        city = nearby
        locationTime = locator.timestamp
        if locator.usedSavedLocation {
          self.weatherNote = label("Forecast for last known location.", "Son bilinen konum için tahmin.")
        }
      }
      guard !Task.isCancelled else { return }
      let item: SavedWeather
      var update: UInt32?
      do {
        var fresh = try await WeatherAPI.fetch(city)
        fresh.locationTime = locationTime
        try Task.checkCancellation()
        UserDefaults.standard.set(try JSONEncoder().encode(fresh), forKey: fixed ? "weather" : "nearbyWeather")
        item = fresh
        update = UInt32(Date().timeIntervalSince1970)
      } catch {
        guard !Task.isCancelled else { return }
        guard self.weatherRequested, let cached = SavedWeather.current, cached.city.matches(city),
          cached.fresh
        else {
          self.weatherNote = label(
            "Weather unavailable. Check your connection.",
            "Hava durumu alınamadı. Bağlantınızı kontrol edin.")
          notifyFailure(.network)
          return
        }
        item = cached
        self.weatherNote = label(
          "Using the last saved forecast.", "Son kaydedilen tahmin kullanılıyor.")
      }
      guard self.weatherRequested, source != nil, self.preferenceID == source else { return }
      while !self.canSync {
        guard !Task.isCancelled, self.confirmed, self.preferenceID == source else { return }
        do { try await Task.sleep(nanoseconds: 250_000_000) } catch { return }
      }
      guard !Task.isCancelled, self.preferenceID == source, item.fresh else { return }
      self.weatherRequested = false
      await self.weather(item.forecast, city: item.city, marine: item.marine, updatedAt: update)?.value
    }
  }

  private var recentFix: CLLocation?
  func setRecording(_ enabled: Bool) {
    recentFix = nil
    if enabled {
      interrupt()
    }
    recording = enabled
    if !enabled && capture == .active { cancelCapture() }
    resetGPS()
    if ready && enabled && gpsRequested {
      do {
        try requestGPS()
      } catch { fail(error) }
    }
  }

  func location(_ p: CLLocation) {
    if recording { recentFix = p }
    guard ready, recording, gpsRequested, let mask, queue.count < 8,
      abs(p.timestamp.timeIntervalSinceNow) <= 10
    else { return }
    let end = UInt32(p.timestamp.timeIntervalSince1970)
    var start = end - 1
    var distance = 0.0
    if let lastFix {
      let elapsed = p.timestamp.timeIntervalSince(lastFix.timestamp)
      guard elapsed >= 1 else { return }
      if elapsed <= 60 {
        distance = p.distance(from: lastFix)
        guard distance <= 40 * elapsed else { return }
        start = UInt32(lastFix.timestamp.timeIntervalSince1970)
      }
    }
    total += distance
    lastFix = p
    let fix = Wire.Fix(
      time: end, latitude: p.coordinate.latitude, longitude: p.coordinate.longitude,
      altitude: p.verticalAccuracy >= 0 ? p.altitude : .nan,
      speed: p.speed, bearing: p.course, accuracy: p.horizontalAccuracy)
    do {
      let point = Wire.gps(fix, since: start, distance: distance, total: total, mask: mask)
      guard let packet = try batch.add(point) else {
        gps =
          label("Collecting GPS points", "GPS noktaları toplanıyor")
          + " · \(batch.count)/\(batch.limit)"
        return
      }
      try send(0x18, 3, packet)
      pendingGPS += 1
      if acknowledged == 0 {
        gps = label("GPS sent · awaiting reply", "GPS gönderildi · yanıt bekleniyor")
      }
    } catch { fail(error) }
  }

  func detectMusic() {
    guard confirmed else { return }
    if MPMediaLibrary.authorizationStatus() == .notDetermined {
      MPMediaLibrary.requestAuthorization { [weak self] _ in
        Task { @MainActor in
          guard self?.confirmed == true else { return }
          try? self?.track(force: false)
        }
      }
    } else {
      try? track(force: false)
    }
  }

  // Use ambient+mixWithOthers so Apple Music keeps playing while iOS reports
  // the real outputVolume instead of 0.0 (which would disable Volume Down on the band).
  private func ensureVolumeSession() {
    let session = AVAudioSession.sharedInstance()
    if !audioSessionReady {
      do {
        try session.setCategory(.ambient, options: [.mixWithOthers])
        try session.setActive(true)
        audioSessionReady = true
      } catch {
        audioSessionReady = false
      }
    }
    if volumeObserver == nil {
      volumeObserver = session.observe(\.outputVolume, options: [.new]) { [weak self] _, _ in
        Task { @MainActor [weak self] in
          guard let self, self.confirmed, self.musicOpen else { return }
          if let target = self.requestedVolume {
            let actual = BandVolume.level(AVAudioSession.sharedInstance().outputVolume)
            if BandVolume.confirmed(actual: actual, target: target) {
              self.clearVolumeRequest()
              try? self.track(force: false)
            }
            return
          }
          try? self.track(force: false)
        }
      }
    }
  }

  private func ensureVolumeView() -> MPVolumeView? {
    if let existing = hostedVolumeView, existing.window != nil {
      return existing
    }
    let window = UIApplication.shared.connectedScenes
      .compactMap { $0 as? UIWindowScene }
      .flatMap { $0.windows }
      .first { $0.isKeyWindow }
      ?? UIApplication.shared.connectedScenes
        .compactMap { $0 as? UIWindowScene }
        .flatMap { $0.windows }
        .first
    guard let window else { return hostedVolumeView }
    let view = hostedVolumeView ?? MPVolumeView(frame: CGRect(x: -1000, y: -1000, width: 240, height: 40))
    view.frame = CGRect(x: -1000, y: -1000, width: 240, height: 40)
    view.showsVolumeSlider = true
    view.alpha = 0.01
    view.isUserInteractionEnabled = false
    view.accessibilityElementsHidden = true
    if view.superview !== window {
      view.removeFromSuperview()
      window.addSubview(view)
    }
    view.setNeedsLayout()
    view.layoutIfNeeded()
    hostedVolumeView = view
    return view
  }

  private var volumeSlider: UISlider? {
    guard let view = ensureVolumeView(), view.window != nil else { return nil }
    view.layoutIfNeeded()
    func findSlider(_ root: UIView) -> UISlider? {
      if let slider = root as? UISlider { return slider }
      for child in root.subviews {
        if let slider = findSlider(child) { return slider }
      }
      return nil
    }
    return findSlider(view)
  }

  private var outputLevel: UInt8 {
    ensureVolumeSession()
    let sliderValue = volumeSlider.flatMap { $0.isEnabled ? $0.value : nil }
    return BandVolume.resolve(
      session: AVAudioSession.sharedInstance().outputVolume,
      sessionActive: audioSessionReady,
      slider: sliderValue
    )
  }

  private func clearVolumeRequest() {
    volumeCheck?.invalidate()
    volumeCheck = nil
    requestedVolume = nil
    volumeWarning = false
    volumeDiagnostic = ""
  }

  // Host MPVolumeView directly on the key UIWindow and drive the full control
  // sequence (touchDown -> setValue -> valueChanged -> touchUpInside) so
  // MPVolumeSlider commits the new volume to mediaserverd.
  private func changeVolume(_ target: UInt8) {
    clearVolumeRequest()
    ensureVolumeSession()
    guard let slider = volumeSlider, slider.isEnabled else {
      volumeWarning = true
      volumeDiagnostic = label("No active volume slider", "Etkin ses kaydırıcısı bulunamadı")
      return
    }
    requestedVolume = target
    let level = Float(target) / Float(BandVolume.maximum)
    DispatchQueue.main.async { [weak slider] in
      guard let slider, slider.isEnabled else { return }
      slider.sendActions(for: .touchDown)
      slider.setValue(level, animated: false)
      slider.sendActions(for: .valueChanged)
      slider.sendActions(for: .touchUpInside)
    }
    // Accumulate quick taps until the output route reports its real level.
    volumeCheck = mainTimer(withTimeInterval: 1.0, repeats: false) { [weak self] _ in
      guard let self else { return }
      let actual = self.outputLevel
      self.requestedVolume = nil
      let ok = BandVolume.confirmed(actual: actual, target: target)
      self.volumeWarning = !ok
      self.volumeDiagnostic = ok ? "" : "\(target) → iOS \(actual)"
      if self.confirmed && self.musicOpen { try? self.track(force: false) }
    }
  }

  private func media(_ cmd: UInt8, _ fields: Fields) throws {
    guard cmd != 2 else { return }
    try send(0x25, cmd, Wire.ok)
    if cmd == 3, fields[1]?.last == 100 {
      clearVolumeRequest()
      musicOpen = false
      return
    }
    let player = MPMusicPlayerController.systemMusicPlayer
    let appleMusicActive =
      MPMediaLibrary.authorizationStatus() == .authorized
      && player.nowPlayingItem != nil
      && (player.playbackState == .playing || player.playbackState == .paused)
    // When iOS system sharing (ANCS/AMS) is authorized and Apple Music is not
    // the active player, do not hijack YouTube/Spotify by waking Apple Music.
    if notificationsAllowed && !appleMusicActive {
      return
    }
    guard MPMediaLibrary.authorizationStatus() == .authorized else {
      return
    }
    musicOpen = true
    if cmd == 3 {
      if appleMusicActive {
        switch fields[1]?.last {
        case 1: player.play()
        case 2: player.pause()
        case 3: player.skipToPreviousItem()
        case 4: player.skipToNextItem()
        default: break
        }
      }
      if let target = BandVolume.target(fields, current: requestedVolume ?? outputLevel) {
        changeVolume(target)
      }
    }
    try track(force: true)
  }

  private func track(force: Bool) throws {
    guard MPMediaLibrary.authorizationStatus() == .authorized else {
      return
    }
    let player = MPMusicPlayerController.systemMusicPlayer
    let item = player.nowPlayingItem
    let active = item != nil && (player.playbackState == .playing || player.playbackState == .paused)
    if !active {
      return
    }
    guard let item, let title = item.title, !title.isEmpty else {
      return
    }
    var info = Wire.tlv(1, Bytes((item.artist ?? "").prefix(48).utf8))
    info += Wire.tlv(2, Bytes(title.prefix(80).utf8))
    let state: UInt8 =
      player.playbackState == .playing ? 3 : (player.playbackState == .paused ? 2 : 1)
    info += [3, 1, state]
    info += BandVolume.metadata(requestedVolume ?? outputLevel)
    if force || info != lastTrack {
      try send(0x25, 2, info)
      lastTrack = info
    }
  }
}

@MainActor func mainTimer(
  withTimeInterval interval: Double, repeats: Bool, block: @escaping @MainActor (Timer) -> Void
) -> Timer {
  Timer.scheduledTimer(withTimeInterval: interval, repeats: repeats) { timer in
    MainActor.assumeIsolated { block(timer) }
  }
}

extension DirectBand {
  func phoneAlert(_ start: Bool, notifyBand: Bool = false) {
    ringTimer?.invalidate()
    ringTimer = nil
    let wasRinging = ringing
    ringing = start
    if !start {
      if notifyBand && wasRinging && ready {
        try? send(11, 1, [1, 1, 2])
      }
      try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
      return
    }
    let session = AVAudioSession.sharedInstance()
    try? session.setCategory(.playback, mode: .default, options: [.duckOthers])
    try? session.setActive(true)
    AudioServicesPlayAlertSound(1005)
    AudioServicesPlaySystemSound(kSystemSoundID_Vibrate)
    let deadline = Date().addingTimeInterval(20)
    ringTimer = mainTimer(withTimeInterval: 1.5, repeats: true) { [weak self] timer in
      guard Date() < deadline else {
        self?.phoneAlert(false)
        timer.invalidate()
        return
      }
      AudioServicesPlayAlertSound(1005)
      AudioServicesPlaySystemSound(kSystemSoundID_Vibrate)
    }
  }
  func findBand() {
    guard canSync, let pendingStop else { return }
    context = .find
    progress = ""
    guard canLocate else {
      progress = label("Find not supported", "Bulma desteklenmiyor")
      return
    }
    guard !UserDefaults.standard.bool(forKey: pendingStop) else {
      locating = true
      stopAttempts = 0
      stopAlert()
      return
    }
    UserDefaults.standard.set(true, forKey: pendingStop)
    locating = true
    stopAttempts = 0
    do {
      try send(55, 1, Find.payload(true))
      alertTimer = mainTimer(withTimeInterval: 5, repeats: false) { [weak self] _ in
        self?.stopAlert()
      }
    } catch { stopAlert() }
  }
  func stopAlert() {
    guard locating, ready else { return }
    context = .find
    alertTimer?.invalidate()
    guard stopAttempts < 3 else {
      locating = false
      progress = label(
        "Stop unconfirmed. Will retry stop on reconnect.",
        "Durdurma doğrulanmadı. Yeniden bağlanınca durdurma tekrar denenecek.")
      return
    }
    stopAttempts += 1
    try? send(55, 1, Find.payload(false))
    alertTimer = mainTimer(withTimeInterval: 2, repeats: false) { [weak self] _ in self?.stopAlert()
    }
  }
}

// Keep an in-flight Bluetooth refresh alive briefly when the screen locks.
@MainActor
private final class WeatherBudget {
  private var token: UIBackgroundTaskIdentifier = .invalid
  init() {
    token = UIApplication.shared.beginBackgroundTask(withName: "Band weather") { [weak self] in
      self?.end()
    }
  }
  func end() {
    guard token != .invalid else { return }
    UIApplication.shared.endBackgroundTask(token)
    token = .invalid
  }
}

// One fix per refresh. Never subscribe to route updates or write to the workout archive.
@MainActor
private final class WeatherLocation: NSObject, @preconcurrency CLLocationManagerDelegate {
  private let manager = CLLocationManager()
  private(set) var timestamp: Date?
  private(set) var usedSavedLocation = false
  private var result: City?
  private var failed = false

  func resolve() async -> City? {
    manager.delegate = self
    manager.desiredAccuracy = kCLLocationAccuracyKilometer
    defer { manager.stopUpdatingLocation(); manager.delegate = nil }
    if UIApplication.shared.applicationState == .background {
      switch manager.authorizationStatus {
      case .authorizedAlways, .authorizedWhenInUse:
        if let fix = manager.location, fix.horizontalAccuracy >= 0,
          abs(fix.timestamp.timeIntervalSinceNow) < 900 {
          locationManager(manager, didUpdateLocations: [fix])
        } else if let cached = SavedWeather.current, cached.city.id == -1,
          let lastFix = cached.locationTime, City.canReuseLocation(lastFix, now: Date()) {
          timestamp = lastFix
          usedSavedLocation = true
          return cached.city
        }
      default: return nil
      }
    }
    if manager.authorizationStatus == .notDetermined { manager.requestWhenInUseAuthorization() }
    var requested = result != nil
    for _ in 0..<120 {
      guard !Task.isCancelled, !failed else { return nil }
      switch manager.authorizationStatus {
      case .authorizedAlways, .authorizedWhenInUse:
        if !requested { requested = true; manager.requestLocation() }
      case .notDetermined: break
      default: return nil
      }
      if let result {
        let point = CLLocation(latitude: result.latitude, longitude: result.longitude)
        let geocoder = CLGeocoder()
        let timeout = Task { @MainActor in
          do { try await Task.sleep(nanoseconds: 4_000_000_000) } catch { return }
          geocoder.cancelGeocode()
        }
        defer { timeout.cancel() }
        let place = try? await geocoder.reverseGeocodeLocation(point).first
        guard !Task.isCancelled else { return nil }
        let previous = SavedWeather.current?.city
        let fallback = previous?.matches(result) == true ? previous?.name : nil
        return result.named([place?.subAdministrativeArea, place?.locality,
                             place?.subLocality, place?.administrativeArea, fallback])
      }
      do { try await Task.sleep(nanoseconds: 250_000_000) } catch { return nil }
    }
    return nil
  }

  func locationManager(_ manager: CLLocationManager, didUpdateLocations locations: [CLLocation]) {
    guard let fix = locations.last, fix.horizontalAccuracy >= 0,
      abs(fix.timestamp.timeIntervalSinceNow) < 900 else { failed = true; return }
    timestamp = fix.timestamp
    result = City.nearby(latitude: fix.coordinate.latitude, longitude: fix.coordinate.longitude)
  }

  func locationManager(_ manager: CLLocationManager, didFailWithError error: Error) { failed = true }
}

struct SavedWeather: Codable {
  let city: City
  let forecast: Forecast
  var locationTime: Date?
  var marine: MarineReport?
  var fresh: Bool {
    forecast.valid && abs(Date().timeIntervalSince1970 - Double(forecast.current.time)) <= 7200
  }
  static var current: SavedWeather? {
    read(UserDefaults.standard.bool(forKey: "fixedWeather") ? "weather" : "nearbyWeather")
  }
  static var chosen: City? {
    if let data = UserDefaults.standard.data(forKey: "chosenWeatherCity"),
       let city = try? JSONDecoder().decode(City.self, from: data) { return city }
    return read("weather")?.city
  }
  private static func read(_ key: String) -> SavedWeather? {
    guard let data = UserDefaults.standard.data(forKey: key) else { return nil }
    return try? JSONDecoder().decode(SavedWeather.self, from: data)
  }
}

enum WeatherAPI {
  struct Results: Decodable { let results: [City]? }
  struct AirReport: Decodable { let current: Forecast.Air }
  static func request<T: Decodable>(
    _ type: T.Type, host: String, path: String, params: [String: String]
  ) async throws -> T {
    var parts = URLComponents()
    parts.scheme = "https"
    parts.host = host
    parts.path = path
    parts.queryItems = params.map { URLQueryItem(name: $0.key, value: $0.value) }
    guard let url = parts.url else { throw BandError.packet }
    let session = URLSession(configuration: .ephemeral)
    defer { session.finishTasksAndInvalidate() }
    let (data, response) = try await session.data(for: URLRequest(url: url, timeoutInterval: 10))
    guard (response as? HTTPURLResponse)?.statusCode == 200 else { throw BandError.packet }
    return try JSONDecoder().decode(type, from: data)
  }
  static func search(_ name: String) async throws -> [City] {
    try await request(
      Results.self, host: "geocoding-api.open-meteo.com", path: "/v1/search",
      params: ["name": name, "language": label("en", "tr"), "count": "8"]
    ).results ?? []
  }
  static func marine(_ city: City) async throws -> MarineReport {
    try await request(
      MarineReport.self, host: "marine-api.open-meteo.com", path: "/v1/marine",
      params: [
        "latitude": String(city.latitude), "longitude": String(city.longitude),
        "hourly": "sea_level_height_msl", "cell_selection": "sea", "timeformat": "unixtime",
        "timezone": "auto", "past_days": "1", "forecast_days": "7",
      ])
  }

  static func fetch(_ city: City) async throws -> SavedWeather {
    let coords = [
      "latitude": String(city.latitude), "longitude": String(city.longitude),
      "timeformat": "unixtime", "timezone": "auto",
    ]
    var weather = coords
    weather["forecast_days"] = "8"
    weather["current"] =
      "temperature_2m,weather_code,apparent_temperature,relative_humidity_2m,wind_speed_10m,wind_direction_10m"
    weather["hourly"] = "temperature_2m,weather_code,precipitation_probability,uv_index"
    weather["daily"] = "temperature_2m_min,temperature_2m_max,weather_code,sunrise,sunset"
    let air = coords.merging(["current": "pm2_5,european_aqi"]) { _, v in v }
    async let extra = try? request(
      AirReport.self, host: "air-quality-api.open-meteo.com", path: "/v1/air-quality", params: air)
    async let coastal = try? marine(city)
    var forecast = try await request(
      Forecast.self, host: "api.open-meteo.com", path: "/v1/forecast", params: weather)
    guard forecast.valid else { throw BandError.packet }
    forecast.air = await extra?.current
    return SavedWeather(city: city, forecast: forecast, marine: await coastal)
  }
}
