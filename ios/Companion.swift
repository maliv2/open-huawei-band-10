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
  let route: String
  let hello: Data
  private let secretHex: String

  static let bonjourType = "_openband10._tcp"

  static func isPrivateIPv4(_ host: String) -> Bool {
    let ip = host.split(separator: ".", omittingEmptySubsequences: false).compactMap {
      UInt8($0)
    }
    guard ip.count == 4, ip.map({ String($0) }).joined(separator: ".") == host else {
      return false
    }
    return ip[0] == 10 || (ip[0] == 172 && (16...31).contains(ip[1]))
      || (ip[0] == 192 && ip[1] == 168)
  }

  var code: String { "BR2:\(host):\(port):\(secretHex)" }
  var bonjourName: String { "br2-\(route)" }
  var discoveryProbe: Data { Data("BR2? \(route)\n".utf8) }
  var discoveryReply: Data { Data("BR2! \(route)\n".utf8) }

  func withHost(_ newHost: String) -> PCInvite? {
    guard Self.isPrivateIPv4(newHost) else { return nil }
    return try? PCInvite("BR2:\(newHost):\(port):\(secretHex)")
  }

  init(_ text: String) throws {
    let parts = text.trimmingCharacters(in: .whitespacesAndNewlines)
      .split(separator: ":", omittingEmptySubsequences: false)
    guard parts.count == 4, parts[0] == "BR2", let port = UInt16(parts[2]), port > 0,
      parts[3].utf8.count == 64
    else { throw BandError.packet }
    let host = String(parts[1])
    guard Self.isPrivateIPv4(host) else { throw BandError.packet }
    var secret = Data()
    var hex = parts[3]
    while !hex.isEmpty {
      guard let byte = UInt8(hex.prefix(2), radix: 16) else { throw BandError.packet }
      secret.append(byte)
      hex = hex.dropFirst(2)
    }
    guard secret.count == 32 else { throw BandError.packet }
    self.host = host
    self.port = port
    self.key = SymmetricKey(data: secret)
    self.secretHex = String(parts[3]).lowercased()
    let route = SHA256.hash(data: secret).prefix(16).map { String(format: "%02x", $0) }.joined()
    self.route = route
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
  import Darwin
  import Security
  import Network
  import SwiftUI
  import VisionKit
  import Vision

  private enum PCTarget: Sendable {
    case host(String)
    case bonjour(NWEndpoint)
  }

  private final class OnceBox<T>: @unchecked Sendable {
    private let lock = NSLock()
    private var continuation: CheckedContinuation<T, Never>?
    init(_ continuation: CheckedContinuation<T, Never>) {
      self.continuation = continuation
    }
    func finish(_ value: T) {
      lock.lock()
      let c = continuation
      continuation = nil
      lock.unlock()
      c?.resume(returning: value)
    }
  }

  private enum PCTransport {
    private static func resolvedIPv4(from endpoint: NWEndpoint?) -> String? {
      guard case .hostPort(let host, _) = endpoint, case .ipv4(let addr) = host,
        addr.rawValue.count == 4
      else { return nil }
      let bytes = [UInt8](addr.rawValue)
      let text = "\(bytes[0]).\(bytes[1]).\(bytes[2]).\(bytes[3])"
      return PCInvite.isPrivateIPv4(text) ? text : nil
    }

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

    static func exchange(
      _ input: PCRequest, with peer: PCInvite, target: PCTarget? = nil, timeoutSeconds: UInt64 = 15
    ) async throws -> (PCReply, String?) {
      guard let port = NWEndpoint.Port(rawValue: peer.port) else { throw BandError.packet }
      let params = NWParameters.tcp
      params.prohibitedInterfaceTypes = [.cellular]
      let link: NWConnection
      switch target {
      case .bonjour(let endpoint):
        link = NWConnection(to: endpoint, using: params)
      case .host(let host):
        link = NWConnection(host: NWEndpoint.Host(host), port: port, using: params)
      case nil:
        link = NWConnection(host: NWEndpoint.Host(peer.host), port: port, using: params)
      }
      let deadline = Task {
        do { try await Task.sleep(nanoseconds: timeoutSeconds * 1_000_000_000) } catch { return }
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
          let reply = try PCWire.open(await read(link, size), key: peer.key, challenge: challenge)
          let fallback: String?
          if case .host(let h) = target { fallback = h } else { fallback = nil }
          let resolved = resolvedIPv4(from: link.currentPath?.remoteEndpoint) ?? fallback
          return (reply, resolved)
        }, onCancel: { link.cancel() })
    }

    static func discover(peer: PCInvite) async -> PCTarget? {
      await withTaskGroup(of: PCTarget?.self) { group in
        group.addTask { await discoverBonjour(peer: peer) }
        group.addTask { await discoverSubnet(peer: peer) }
        for await result in group {
          if let found = result {
            group.cancelAll()
            return found
          }
        }
        return nil
      }
    }

    private static func discoverBonjour(peer: PCInvite) async -> PCTarget? {
      let params = NWParameters.tcp
      params.prohibitedInterfaceTypes = [.cellular]
      let browser = NWBrowser(
        for: .bonjour(type: PCInvite.bonjourType, domain: "local."), using: params)
      let wanted = peer.bonjourName
      return await withTaskCancellationHandler(
        operation: {
          await withCheckedContinuation { (c: CheckedContinuation<PCTarget?, Never>) in
            let box = OnceBox(c)
            let queue = DispatchQueue(label: "openband10.bonjour")
            browser.browseResultsChangedHandler = { results, _ in
              for result in results {
                if case .service(let name, _, _, _) = result.endpoint, name == wanted {
                  browser.cancel()
                  box.finish(.bonjour(result.endpoint))
                  return
                }
              }
            }
            browser.stateUpdateHandler = { state in
              if case .failed = state {
                browser.cancel()
                box.finish(nil)
              }
            }
            browser.start(queue: queue)
            queue.asyncAfter(deadline: .now() + 2.5) {
              browser.cancel()
              box.finish(nil)
            }
          }
        },
        onCancel: { browser.cancel() })
    }

    private static func localPrivateSubnets() -> [(UInt8, UInt8, UInt8, UInt8)] {
      var addrs: UnsafeMutablePointer<ifaddrs>?
      guard getifaddrs(&addrs) == 0, let first = addrs else { return [] }
      defer { freeifaddrs(first) }
      var seen = Set<UInt32>()
      var result = [(UInt8, UInt8, UInt8, UInt8)]()
      var cursor: UnsafeMutablePointer<ifaddrs>? = first
      while let ptr = cursor {
        defer { cursor = ptr.pointee.ifa_next }
        let flags = ptr.pointee.ifa_flags
        guard (flags & UInt32(IFF_UP)) != 0,
          (flags & UInt32(IFF_RUNNING)) != 0,
          (flags & UInt32(IFF_LOOPBACK)) == 0,
          let sa = ptr.pointee.ifa_addr,
          sa.pointee.sa_family == UInt8(AF_INET)
        else { continue }
        let name = String(cString: ptr.pointee.ifa_name)
        if name.hasPrefix("pdp_ip") { continue }
        let ip = sa.withMemoryRebound(to: sockaddr_in.self, capacity: 1) {
          UInt32(bigEndian: $0.pointee.sin_addr.s_addr)
        }
        let b0 = UInt8((ip >> 24) & 0xff)
        let b1 = UInt8((ip >> 16) & 0xff)
        let b2 = UInt8((ip >> 8) & 0xff)
        let b3 = UInt8(ip & 0xff)
        let isPrivate = b0 == 10 || (b0 == 172 && (16...31).contains(b1))
          || (b0 == 192 && b1 == 168)
        guard isPrivate else { continue }
        let prefix = ip & 0xffff_ff00
        if seen.insert(prefix).inserted {
          result.append((b0, b1, b2, b3))
        }
      }
      return result
    }

    private static func discoverSubnet(peer: PCInvite) async -> PCTarget? {
      await Task.detached(priority: .utility) {
        let subnets = localPrivateSubnets()
        guard !subnets.isEmpty else { return nil }
        let fd = Darwin.socket(AF_INET, SOCK_DGRAM, IPPROTO_UDP)
        guard fd >= 0 else { return nil }
        defer { Darwin.close(fd) }
        var local = sockaddr_in()
        local.sin_len = UInt8(MemoryLayout<sockaddr_in>.size)
        local.sin_family = sa_family_t(AF_INET)
        local.sin_port = 0
        local.sin_addr = in_addr(s_addr: INADDR_ANY)
        let bound = withUnsafePointer(to: &local) { ptr in
          ptr.withMemoryRebound(to: sockaddr.self, capacity: 1) {
            Darwin.bind(fd, $0, socklen_t(MemoryLayout<sockaddr_in>.size))
          }
        }
        guard bound == 0 else { return nil }
        let probe = [UInt8](peer.discoveryProbe)
        let expected = peer.discoveryReply
        func sendProbes() {
          var dst = sockaddr_in()
          dst.sin_len = UInt8(MemoryLayout<sockaddr_in>.size)
          dst.sin_family = sa_family_t(AF_INET)
          dst.sin_port = peer.port.bigEndian
          for (b0, b1, b2, selfHost) in subnets {
            for host in UInt8(1)...UInt8(254) {
              if host == selfHost { continue }
              if Task.isCancelled { return }
              let addr = (UInt32(b0) << 24) | (UInt32(b1) << 16) | (UInt32(b2) << 8) | UInt32(host)
              dst.sin_addr = in_addr(s_addr: addr.bigEndian)
              _ = probe.withUnsafeBytes { bytes in
                withUnsafePointer(to: &dst) { ptr in
                  ptr.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                    Darwin.sendto(
                      fd, bytes.baseAddress, bytes.count, 0, $0,
                      socklen_t(MemoryLayout<sockaddr_in>.size))
                  }
                }
              }
            }
          }
        }
        sendProbes()
        var buf = [UInt8](repeating: 0, count: 64)
        for tick in 0..<15 {
          if Task.isCancelled { return nil }
          if tick == 5 { sendProbes() }
          var pfd = pollfd(fd: fd, events: Int16(POLLIN), revents: 0)
          let ready = Darwin.poll(&pfd, 1, 100)
          if ready > 0 && (pfd.revents & Int16(POLLIN)) != 0 {
            var from = sockaddr_in()
            var fromLen = socklen_t(MemoryLayout<sockaddr_in>.size)
            let count = withUnsafeMutablePointer(to: &from) { ptr in
              ptr.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                Darwin.recvfrom(fd, &buf, buf.count, 0, $0, &fromLen)
              }
            }
            if count == expected.count && Data(buf.prefix(count)) == expected {
              let raw = UInt32(bigEndian: from.sin_addr.s_addr)
              let ip =
                "\((raw >> 24) & 0xff).\((raw >> 16) & 0xff).\((raw >> 8) & 0xff).\(raw & 0xff)"
              if PCInvite.isPrivateIPv4(ip) {
                return PCTarget.host(ip)
              }
            }
          }
        }
        return nil
      }.value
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
        let reply: PCReply
        let resolvedHost: String?
        do {
          (reply, resolvedHost) = try await PCTransport.exchange(request, with: peer, timeoutSeconds: 5)
        } catch where !(error is CryptoKitError) {
          guard !Task.isCancelled, UIApplication.shared.applicationState == .background,
            let target = await PCTransport.discover(peer: peer)
          else { return }
          (reply, resolvedHost) = try await PCTransport.exchange(
            request, with: peer, target: target, timeoutSeconds: 8)
        }
        guard !Task.isCancelled, try PrivateItem.read(account) == data else { return }
        if let resolvedHost, resolvedHost != peer.host, let updated = peer.withHost(resolvedHost) {
          let newPair = PCPair(code: updated.code, client: pair.client)
          try? PrivateItem.save(JSONEncoder().encode(newPair), account: account)
        }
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
        var currentPeer = peer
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
            let reply: PCReply
            let resolvedHost: String?
            do {
              (reply, resolvedHost) = try await PCTransport.exchange(
                input, with: currentPeer, timeoutSeconds: failures > 0 ? 5 : 15)
            } catch where !(error is CryptoKitError) {
              if let target = await PCTransport.discover(peer: currentPeer) {
                (reply, resolvedHost) = try await PCTransport.exchange(
                  input, with: currentPeer, target: target, timeoutSeconds: 10)
              } else {
                throw error
              }
            }
            guard !Task.isCancelled && self.generation == token else { return }
            let hostChanged: Bool
            if let resolvedHost, resolvedHost != currentPeer.host,
              let updated = currentPeer.withHost(resolvedHost)
            {
              currentPeer = updated
              self.invite = updated
              hostChanged = true
            } else {
              hostChanged = false
            }
            if (!self.saved && reply.remembered == true) || (self.saved && hostChanged) {
              let pair = PCPair(code: currentPeer.code, client: self.clientID)
              do {
                try PrivateItem.save(JSONEncoder().encode(pair), account: Self.account)
                self.saved = true
              } catch {
                if !self.saved {
                  self.result = label("Could not save PC in Keychain", "PC anahtarlığa kaydedilemedi")
                }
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
            Text(session.active ? session.note : label("Connect to computer", "Bilgisayara bağlan"))
              .font(.title3.bold())
            if !session.active {
              Text(
                label(
                  "On your computer, open Band → Phone · Wi-Fi and start a session.",
                  "Bilgisayarda Bileklik → Telefon · Wi-Fi bölümünden oturum başlat.")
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
      }.navigationTitle(label("Computer", "Bilgisayar")).scrollDismissesKeyboard(.immediately)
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
