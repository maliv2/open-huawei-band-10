import Foundation

#if canImport(CryptoKit)
  import CryptoKit
#else
  import Crypto
#endif

struct PCInvite {
  let host: String
  let port: UInt16
  let key: SymmetricKey
  let hello: Data

  init(_ text: String) throws {
    let parts = text.trimmingCharacters(in: .whitespacesAndNewlines)
      .split(separator: ":", omittingEmptySubsequences: false)
    guard parts.count == 4, parts[0] == "BR2", let port = UInt16(parts[2]), port > 0,
      parts[3].utf8.count == 64
    else { throw BandError.packet }
    let ip = parts[1].split(separator: ".", omittingEmptySubsequences: false).compactMap {
      UInt8($0)
    }
    guard ip.count == 4, ip.map({ String($0) }).joined(separator: ".") == parts[1],
      ip[0] == 10 || (ip[0] == 172 && (16...31).contains(ip[1]))
        || (ip[0] == 192 && ip[1] == 168)
    else { throw BandError.packet }
    var secret = Data()
    var hex = parts[3]
    while !hex.isEmpty {
      guard let byte = UInt8(hex.prefix(2), radix: 16) else { throw BandError.packet }
      secret.append(byte)
      hex = hex.dropFirst(2)
    }
    guard secret.count == 32 else { throw BandError.packet }
    self.host = String(parts[1])
    self.port = port
    self.key = SymmetricKey(data: secret)
    let route = SHA256.hash(data: secret).prefix(16).map { String(format: "%02x", $0) }.joined()
    self.hello = Data("BR2 \(route)\n".utf8)
  }
}

struct PCPair: Codable {
  let code: String
  let client: UUID
}

struct PCSchedule {
  private var next = Date.distantPast
  mutating func take(_ now: Date, forced: Bool) -> Bool {
    guard forced || now >= next else { return false }
    next = now.addingTimeInterval(15 * 60)
    return true
  }
}

struct PCRequest: Codable {
  var remember: Bool? = true
  var background: Bool?
  let client: String
  var from = 0
  var to = 0
  var rows: [Sample] = []
  var gps: Data?
  var battery: UInt8?
  var connected = false
  var control = false
  var settings = false
  var close = false
  var done = 0
  var message = ""
  var options: [String: Bool]?
  var liveReading: Bool?
}
extension PCRequest {
  // Use the existing encrypted archive protocol, scoped to this one saved measurement.
  mutating func includeReading(_ sample: Sample) {
    from = sample.start
    to = sample.start + 1
    rows = [sample]
  }
}

struct PCReply: Codable {
  var estimates: [EnergyEstimate]? = nil
  let rows: [Sample]
  let added: Int
  let id: Int
  let action: String
  let expires: Int
  let remembered: Bool?
}

enum PCWire {
  static let limit = 16 * 1024 * 1024
  static func seal(_ input: PCRequest, key: SymmetricKey, challenge: Data) throws -> Data {
    let json = try JSONEncoder().encode(input)
    guard challenge.count == 16, json.count <= limit - 28,
      let data = try AES.GCM.seal(json, using: key, authenticating: challenge + Data([0])).combined
    else { throw BandError.packet }
    return Data(Wire.big(UInt32(data.count))) + data
  }
  static func open(_ data: Data, key: SymmetricKey, challenge: Data) throws -> PCReply {
    let json = try AES.GCM.open(
      AES.GCM.SealedBox(combined: data), using: key,
      authenticating: challenge + Data([1]))
    return try JSONDecoder().decode(PCReply.self, from: json)
  }
}

#if os(iOS)
  import Security
  import Network
  import SwiftUI
  import VisionKit
  import Vision

  private enum PCTransport {
    static func read(_ link: NWConnection, _ count: Int) async throws -> Data {
      var data = Data()
      while data.count < count {
        let remaining = count - data.count
        let part: Data = try await withCheckedThrowingContinuation { c in
          link.receive(minimumIncompleteLength: 1, maximumLength: remaining) { data, _, _, error in
            if let data, !data.isEmpty {
              c.resume(returning: data)
            } else {
              c.resume(throwing: error ?? BandError.packet)
            }
          }
        }
        data += part
      }
      return data
    }
    static func exchange(_ input: PCRequest, with peer: PCInvite) async throws -> PCReply {
      guard let port = NWEndpoint.Port(rawValue: peer.port) else { throw BandError.packet }
      let params = NWParameters.tcp
      params.prohibitedInterfaceTypes = [.cellular]
      let link = NWConnection(host: NWEndpoint.Host(peer.host), port: port, using: params)
      let deadline = Task {
        do { try await Task.sleep(nanoseconds: 15_000_000_000) } catch { return }
        link.cancel()
      }
      defer {
        deadline.cancel()
        link.cancel()
      }
      return try await withTaskCancellationHandler(
        operation: {
          link.start(queue: .global(qos: .utility))
          try await withCheckedThrowingContinuation { (c: CheckedContinuation<Void, Error>) in
            link.send(
              content: peer.hello,
              completion: .contentProcessed { error in
                if let error { c.resume(throwing: error) } else { c.resume() }
              })
          }
          let challenge = try await read(link, 16)
          let frame = try PCWire.seal(input, key: peer.key, challenge: challenge)
          try await withCheckedThrowingContinuation { (c: CheckedContinuation<Void, Error>) in
            link.send(
              content: frame,
              completion: .contentProcessed { error in
                if let error { c.resume(throwing: error) } else { c.resume() }
              })
          }
          let size = try await read(link, 4).reduce(0) { ($0 << 8) | Int($1) }
          guard (28...PCWire.limit).contains(size) else { throw BandError.packet }
          return try PCWire.open(await read(link, size), key: peer.key, challenge: challenge)
        }, onCancel: { link.cancel() })
    }
  }

  @MainActor final class PCSession: ObservableObject {
    @Published var active = false
    private let days = 30
    @Published var note = ""
    @Published var result = ""
    private var pending = false
    private var invite: PCInvite?
    private var loop: Task<Void, Never>?
    private var liveReading = false
    private var savedReadings = [Sample]()
    private var idleWait: Task<Void, Never>?
    private var remoteJob: BandSync?
    private weak var band: DirectBand?
    private var command = 0
    private var done = 0
    private var outcome = ""
    private var generation = UUID()
    private var lastID = 0
    private var remoteAction = ""

    private static let account = "linux-pair-v1"
    private var clientID = UUID()
    private var saved = false

    private static func merge(_ reply: PCReply, input: PCRequest, band: DirectBand) async throws {
      if let estimates = reply.estimates, estimates.count <= 1 {
        try band.archive.setEstimate(estimates.first)
      }
      guard !reply.rows.isEmpty else { return }
      guard reply.rows.allSatisfy({
        !$0.imported && $0.start >= input.from && $0.start < input.to
          && $0.end >= $0.start && $0.end <= $0.start + 604800
          && (0...Int(UInt32.max)).contains($0.value)
          && $0.details.values.allSatisfy({ (0...Int(UInt32.max)).contains($0) })
      }) else { throw BandError.packet }
      try await band.archive.merge(reply.rows, overwrite: false)
    }

    // Use one bounded data exchange during an iOS refresh. No remote commands.
    static func refreshArchive(band: DirectBand) async {
      guard !Task.isCancelled, UIApplication.shared.applicationState == .background,
        let data = try? PrivateItem.read(account),
        let pair = try? JSONDecoder().decode(PCPair.self, from: data),
        let peer = try? PCInvite(pair.code) else { return }
      do {
        try await band.archive.merge([])
        let end = Int(Date().timeIntervalSince1970) + 1
        var request = PCRequest(background: true, client: pair.client.uuidString, from: end - 86400, to: end)
        request.rows = band.archive.rows.filter {
          !$0.imported && $0.kind != .emotion && $0.start >= end - 86400 && $0.start < end
        }
        guard !Task.isCancelled, UIApplication.shared.applicationState == .background else { return }
        let reply = try await PCTransport.exchange(request, with: peer)
        guard !Task.isCancelled, try PrivateItem.read(account) == data else { return }
        try await merge(reply, input: request, band: band)
      } catch {
        // A missing PC must not invalidate the band refresh or the saved pairing.
      }
    }

    func requestSync() {
      if active { pending = true }
    }

    func resume(band: DirectBand, recorder: Recorder) {
      if active { requestSync(); return }
      guard let data = try? PrivateItem.read(Self.account),
        let pair = try? JSONDecoder().decode(PCPair.self, from: data) else { return }
      start(pair.code, band: band, recorder: recorder, restored: pair.client)
    }

    func stop() {
      let status = SecItemDelete(PrivateItem.query(Self.account) as CFDictionary)
      guard status == errSecSuccess || status == errSecItemNotFound else {
        note = label("Could not forget PC", "PC eşleşmesi silinemedi")
        return
      }
      saved = false
      if let invite {
        let goodbye = PCRequest(client: clientID.uuidString, close: true)
        Task { _ = try? await PCTransport.exchange(goodbye, with: invite) }
        self.invite = nil
      }
      generation = UUID()
      idleWait?.cancel()
      savedReadings.removeAll()
      loop?.cancel()
      loop = nil
      cancelCommand()
      active = false
      note = ""
      result = ""
      pending = false
    }
    private func cancelCommand() {
      if let band, command > 0 {
        if let job = remoteJob, band.operation === job { band.interrupt() }
        if remoteAction == "find" && band.locating { band.stopAlert() }
        if remoteAction == "weather" { band.stopPCWeather() }
      }
      command = 0
      remoteJob = nil
      remoteAction = ""
    }
    private func respond(_ id: Int, _ message: String) {
      done = id
      outcome = message
      result = message
      command = 0
      remoteJob = nil
      remoteAction = ""
    }

    private func process(_ reply: PCReply, band: DirectBand) {
      let now = Int(Date().timeIntervalSince1970)
      if command > 0 {
        if reply.id != command || now >= reply.expires || !band.confirmed {
          cancelCommand()
        } else if !band.working && !band.locating && !band.weatherBusy {
          let message: String
          liveReading = remoteJob?.liveReadingSaved == true
          if remoteAction == "sync" || remoteAction.hasPrefix("sync:") {
            message = band.syncStatus
          } else if remoteAction == "weather" && !band.weatherNote.isEmpty {
            message = band.weatherNote
          } else {
            message = band.progress
          }
          respond(command, message.isEmpty ? label("No confirmation", "Onay alınamadı") : message)
          pending = true
        }
        return
      }
      guard reply.id > lastID, band.confirmed,
        UIApplication.shared.applicationState == .active
      else { return }
      guard now < reply.expires && reply.expires <= now + 120 else {
        lastID = reply.id
        respond(reply.id, label("Check device clocks", "Cihaz saatlerini kontrol et"))
        return
      }
      guard band.canSync, !band.weatherBusy else { return }
      lastID = reply.id
      liveReading = false
      command = reply.id
      remoteAction = reply.action
      result = label("PC request in progress", "PC isteği işleniyor")
      switch reply.action {
      case "pulse", "stress": band.measure(stress: reply.action == "stress")
      case "sync": band.sync()
      case "clock": band.syncClock()
      case "find": band.findBand()
      case "weather": band.refreshWeather(send: true)
      default:
        let parts = reply.action.split(separator: ":", omittingEmptySubsequences: false)
        if parts.count == 2, parts[0] == "sync", Category(rawValue: String(parts[1])) != nil {
          // Older PC clients still request individual categories.
          band.sync()
        } else if parts.count == 3, parts[0] == "set", ["0", "1"].contains(parts[2]),
          let setting = BandSetting.all.first(where: { $0.id == parts[1] })
        {
          band.apply(setting, on: parts[2] == "1")
        } else {
          respond(
            reply.id,
            label("Unsupported request or permission denied", "Desteklenmeyen istek veya izin yok"))
        }
      }
      remoteJob = band.operation
    }

    func start(_ code: String, band: DirectBand, recorder: Recorder, restored: UUID? = nil) {
      guard !active else { return }
      guard let peer = try? PCInvite(code) else {
        note = label("Invalid session code", "Geçersiz oturum kodu")
        return
      }
      clientID = restored ?? UUID()
      saved = restored != nil
      self.band = band
      band.measurementSaved = { [weak self] job, sample, message in
        guard let self, self.active else { return }
        if self.command > 0 && self.remoteJob === job {
          self.liveReading = true
          self.respond(self.command, message)
        }
        self.savedReadings.append(sample)
        self.idleWait?.cancel()
      }
      invite = peer
      active = true
      pending = true
      done = 0
      lastID = 0
      outcome = ""
      note = label("Connecting…", "Bağlanıyor…")
      let token = UUID()
      generation = token
      loop = Task { @MainActor in
        let client = clientID.uuidString
        var upper = 0
        var lower = 0
        var schedule = PCSchedule()
        var failures = 0
        var gpsOffset = 0
        var gpsEnd = 0
        var full = true
        while !Task.isCancelled && self.generation == token {
          do {
            if UIApplication.shared.applicationState != .active {
              try await Task.sleep(nanoseconds: 1_000_000_000)
              continue
            }
            if self.command > 0 && !band.confirmed { self.cancelCommand() }
            if self.savedReadings.isEmpty && upper == 0 && self.command == 0 && schedule.take(Date(), forced: self.pending) {
              try await band.archive.merge([])
              upper = Int(Date().timeIntervalSince1970) + 1
              lower = upper - (full || self.pending ? self.days : 1) * 86400
              self.pending = false
              full = false
              if !recorder.running {
                gpsEnd = recorder.count * 12
                if gpsEnd < gpsOffset { gpsOffset = 0 }
              }
            }
            var input = PCRequest(
              client: client, battery: band.battery, connected: band.confirmed,
              control: true, settings: true, done: self.done, message: self.outcome
            )
            input.liveReading = self.liveReading
            if band.confirmed, let id = band.preferenceID {
              var options = [String: Bool]()
              for setting in BandSetting.all {
                options[setting.id] = UserDefaults.standard.object(
                  forKey: "setting." + id + "." + setting.id) as? Bool
              }
              input.options = options
            }
            let reading = self.savedReadings.first
            if let reading {
              input.includeReading(reading)
            } else if upper > 0 {
              let from = max(lower, upper - 7 * 86400)
              input.from = from
              input.to = upper
              input.rows = band.archive.rows.filter {
                !$0.imported && $0.kind != .emotion && $0.start >= from && $0.start < upper
              }
            }
            if reading == nil && gpsOffset < gpsEnd && !recorder.running {
              let file = try FileHandle(forReadingFrom: recorder.file)
              defer { try? file.close() }
              try file.seek(toOffset: UInt64(gpsOffset))
              input.gps = try file.read(upToCount: min(1_200_000, gpsEnd - gpsOffset))
              if input.gps?.isEmpty != false {
                gpsEnd = 0
                gpsOffset = 0
                input.gps = nil
              }
            }
            let reply = try await PCTransport.exchange(input, with: peer)
            guard !Task.isCancelled && self.generation == token else { return }
            if !self.saved && reply.remembered == true {
              let pair = PCPair(code: code, client: self.clientID)
              do {
                try PrivateItem.save(JSONEncoder().encode(pair), account: Self.account)
                self.saved = true
              } catch {
                self.result = label("Could not save PC in Keychain", "PC anahtarlığa kaydedilemedi")
              }
            }
            try await Self.merge(reply, input: input, band: band)
            guard self.generation == token else { return }
            guard self.generation == token, !Task.isCancelled else { return }
            if failures > 0 && input.to == 0 { self.pending = true }
            failures = 0
            gpsOffset += input.gps?.count ?? 0
            if reading != nil {
              // Keep the history cursor intact, including when a result preempts a long sync.
              self.savedReadings.removeFirst()
            } else {
              upper = input.from > lower ? input.from : 0
            }
            self.note = upper == 0 ? label("Connected", "Bağlı") : label("Syncing…", "Eşitleniyor…")
            if !self.saved { self.note = label("Connected · pairing not saved", "Bağlı · eşleşme kaydedilmedi") }
            self.process(reply, band: band)
            if self.savedReadings.isEmpty && upper == 0 && (gpsOffset >= gpsEnd || recorder.running) {
              let wait = Task<Void, Never> { try? await Task.sleep(nanoseconds: 2_000_000_000) }
              self.idleWait = wait
              await wait.value
              self.idleWait = nil
            }
          } catch {
            guard !Task.isCancelled && self.generation == token else { return }
            failures += 1
            let problem =
              error is CryptoKitError
              ? label(
                "Session code changed. Scan the new QR code.",
                "Oturum kodu değişti. Yeni QR kodunu okut.")
              : label(
                "No reply on port \(peer.port). Check Local Network permission and the PC session.",
                "\(peer.port) portundan yanıt alınamadı. Yerel Ağ iznini ve PC oturumunu kontrol et."
              )
            if self.saved {
              self.note = label("Waiting for PC · retrying", "PC bekleniyor · tekrar deneniyor")
              self.pending = true
              try? await Task.sleep(nanoseconds: failures < 4 ? 2_000_000_000 : 10_000_000_000)
              continue
            }
            self.note = problem + " (\(failures)/4)"
            if failures >= 4 {
              self.stop()
              self.note = problem
              return
            }
            try? await Task.sleep(nanoseconds: 2_000_000_000)
          }
        }
      }
    }
  }

  struct PCView: View {
    @ObservedObject var session: PCSession
    @ObservedObject var band: DirectBand
    @ObservedObject var recorder: Recorder
    @State private var code = ""
    @State private var scanning = false
    @FocusState private var typing: Bool
    var body: some View {
      List {
        Section {
          VStack(spacing: 16) {
            Image(systemName: session.active ? "desktopcomputer" : "qrcode.viewfinder")
              .font(.system(size: 54, weight: .light)).foregroundStyle(.blue)
            Text(session.active ? session.note : label("Connect to Linux", "Linux’a bağlan"))
              .font(.title3.bold())
            if !session.active {
              Text(
                label(
                  "On your PC, open Band → iPhone · Wi-Fi and start a session.",
                  "PC’de Bileklik → iPhone · Wi-Fi bölümünden oturum başlat.")
              )
              .foregroundStyle(.secondary)
              if !session.note.isEmpty {
                Text(session.note).font(.callout).foregroundStyle(.orange)
              }
              if DataScannerViewController.isSupported && DataScannerViewController.isAvailable {
                Button {
                  typing = false
                  scanning = true
                } label: {
                  Label(label("Scan QR code", "QR kodunu okut"), systemImage: "qrcode.viewfinder")
                    .frame(maxWidth: .infinity)
                }.buttonStyle(.borderedProminent).controlSize(.large)
              }
            } else if !session.result.isEmpty {
              Text(session.result).font(.callout)
            }
          }.multilineTextAlignment(.center).frame(maxWidth: .infinity).padding(.vertical, 16)
        } footer: {
          Text(
            label(
              "This PC reconnects automatically until forgotten. Only pair your own PC. Connecting shares band history and saved routes and allows band control and settings changes.",
              "Eşleşmeyi silene kadar otomatik bağlanır. Yalnızca kendi PC’ne bağlan. Bağlanınca bileklik geçmişi ve kayıtlı rotalar paylaşılır, PC bilekliği ve ayarlarını yönetebilir."
            ))
        }
        if session.active {
          Button(label("Forget PC", "PC’yi unut"), role: .destructive) { session.stop() }
        } else {
          DisclosureGroup(label("Enter code manually", "Kodu elle gir")) {
            SecureField(label("Session code", "Oturum kodu"), text: $code)
              .textInputAutocapitalization(.never).autocorrectionDisabled().focused($typing)
              .submitLabel(.done).onSubmit { typing = false }
            Button(label("Connect", "Bağlan")) { connect(code) }.disabled(code.isEmpty)
          }
        }
      }.navigationTitle("Linux PC").scrollDismissesKeyboard(.immediately)
        .sheet(isPresented: $scanning) {
          VStack {
            Button(label("Cancel", "Vazgeç")) { scanning = false }
            PCScanner { value in
              scanning = false
              connect(value)
            }
          }.padding(.top)
        }
    }
    func connect(_ value: String) {
      typing = false
      session.start(value, band: band, recorder: recorder)
      code = ""
    }
  }

  private struct PCScanner: UIViewControllerRepresentable {
    let found: (String) -> Void
    @MainActor final class Coordinator: NSObject, DataScannerViewControllerDelegate {
      var found: ((String) -> Void)?
      func dataScanner(
        _ dataScanner: DataScannerViewController, didAdd addedItems: [RecognizedItem],
        allItems: [RecognizedItem]
      ) {
        for item in addedItems {
          if case .barcode(let code) = item, let text = code.payloadStringValue,
            text.hasPrefix("BR2:")
          {
            dataScanner.stopScanning()
            found?(text)
            found = nil
            return
          }
        }
      }
    }
    func makeCoordinator() -> Coordinator { Coordinator() }
    func makeUIViewController(context: Context) -> DataScannerViewController {
      let scanner = DataScannerViewController(
        recognizedDataTypes: [.barcode(symbologies: [.qr])], recognizesMultipleItems: false)
      context.coordinator.found = found
      scanner.delegate = context.coordinator
      DispatchQueue.main.async { try? scanner.startScanning() }
      return scanner
    }
    func updateUIViewController(_ controller: DataScannerViewController, context: Context) {}
  }
#endif
