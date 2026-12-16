import BackgroundTasks
import CoreBluetooth
import CoreLocation
import MediaPlayer
import SwiftUI
import UIKit

func label(_ en: String, _ tr: String) -> String {
  let choice = UserDefaults.standard.string(forKey: "language") ?? "system"
  return
    (choice == "tr"
    || (choice == "system" && Locale.preferredLanguages.first?.hasPrefix("tr") == true)) ? tr : en
}

@MainActor
final class RefreshDelegate: NSObject, UIApplicationDelegate {
  static let band = DirectBand()
  private static let identifier = "com.mali.openhuaweiband10.refresh"

  func application(_ application: UIApplication,
    didFinishLaunchingWithOptions options: [UIApplication.LaunchOptionsKey: Any]? = nil
  ) -> Bool {
    BGTaskScheduler.shared.register(forTaskWithIdentifier: Self.identifier, using: .main) { task in
      Task { @MainActor in
        let band = RefreshDelegate.band
        let work = Task { @MainActor in
          if !band.confirmed { band.resumeSavedBand() }
          // A cold launch may need to restore the saved connection first.
          for _ in 0..<40 {
            if band.confirmed || Task.isCancelled { break }
            try? await Task.sleep(nanoseconds: 250_000_000)
          }
          guard !Task.isCancelled else { return false }
          band.checkSchedule()
          while band.confirmed && (band.working || band.weatherBusy || band.pendingSync) {
            do { try await Task.sleep(nanoseconds: 250_000_000) } catch { return false }
            band.checkSchedule()
          }
          await PCSession.refreshArchive(band: band)
          return band.confirmed && !Task.isCancelled
        }
        task.expirationHandler = { work.cancel() }
        let finished = await work.value
        task.setTaskCompleted(success: finished)
      }
    }
    return true
  }

  static func schedule(_ date: Date?) {
    guard let date else {
      BGTaskScheduler.shared.cancel(taskRequestWithIdentifier: identifier)
      return
    }
    let request = BGAppRefreshTaskRequest(identifier: identifier)
    request.earliestBeginDate = date
    try? BGTaskScheduler.shared.submit(request)
  }
}

@main
@MainActor
struct BandRoute: App {
  @UIApplicationDelegateAdaptor(RefreshDelegate.self) private var refreshDelegate
  @StateObject private var pc = PCSession()
  @StateObject private var recorder = Recorder()
  @StateObject private var band = RefreshDelegate.band
  @AppStorage("language") var language = "system"
  @AppStorage("theme") var theme = "system"
  @Environment(\.scenePhase) var phase
  @State private var selected = 0
  @State private var shortcuts = [BandShortcut]()

  var body: some Scene {
    WindowGroup {
      TabView(selection: $selected) {
        NavigationStack {
          Today(band: band, archive: band.archive, selected: $selected)
        }.tabItem { Label(label("Today", "Bugün"), systemImage: "house.fill") }.tag(0)
        NavigationStack {
          History(archive: band.archive, band: band)
        }.tabItem { Label(label("Health", "Sağlık"), systemImage: "heart.fill") }.tag(1)
        NavigationStack {
          List {
            WorkoutList(recorder: recorder, archive: band.archive, band: band)
            GPSSection(recorder: recorder, band: band)
          }.refreshable { await band.refresh([.workouts]) }.navigationTitle(
            label("Workouts", "Antrenmanlar"))
        }.tabItem { Label(label("Workouts", "Antrenmanlar"), systemImage: "figure.run") }.tag(2)
        NavigationStack(path: $shortcuts) {
          Form {
            Section {
              NavigationLink { PCView(session: pc, band: band, recorder: recorder) } label: {
                Label("Linux PC", systemImage: "desktopcomputer")
              }
              if pc.active { Text(pc.note).font(.footnote) }
            }
            DeviceTools(band: band, recording: recorder.running, shortcuts: $shortcuts)
          }.navigationDestination(for: BandShortcut.self) { shortcut in
            switch shortcut {
            case .weather: WeatherScreen(band: band)
            case .faces: FacesScreen(band: band)
            case .alarms: AlarmScreen(band: band)
            }
          }.refreshable { await band.refresh() }.navigationTitle(label("Band", "Bileklik"))
        }.tabItem { Label(label("Band", "Bileklik"), systemImage: "applewatch") }.tag(3)
        NavigationStack { ArchiveView(archive: band.archive) }
          .tabItem { Label(label("Archive", "Arşiv"), systemImage: "archivebox.fill") }.tag(4)
      }.id(language)
        .environment(\.locale, language == "system" ? .current : Locale(identifier: language))
        .preferredColorScheme(theme == "dark" ? .dark : theme == "light" ? .light : nil)
        .task { try? await band.archive.merge([]) }
        .onChange(of: band.working) { busy in
          if !busy && band.context == .sync { pc.requestSync() }
        }
        .onChange(of: phase) {
          if $0 == .active {
            recorder.refreshAccess()
            pc.resume(band: band, recorder: recorder)
            band.resumeSavedBand()
            band.detectMusic()
            band.checkSchedule()
          }
        }
        .onAppear {
          pc.resume(band: band, recorder: recorder)
          band.resumeSavedBand()
          band.captureChanged = { [weak recorder = recorder] state in
            recorder?.follow(state)
          }
          recorder.onLocationEvent = { [weak band = band] event in
            band?.trace.location(event, background: UIApplication.shared.applicationState == .background)
          }
          recorder.onFix = { [weak band = band] p in band?.location(p) }
          recorder.onRecording = { [weak band = band] active in band?.setRecording(active) }
        }
    }
  }
}

struct GPSSection: View {
  @ObservedObject var recorder: Recorder
  @ObservedObject var band: DirectBand
  @State private var deleting = false
  var body: some View {
    Section("GPS") {
      LabeledContent(label("Location access", "Konum izni"), value: recorder.access.title)
      if recorder.access != .always {
        Text(label(
          "Choose Always and Precise Location to let the band start GPS while locked or in another app. Route recording stops when the band ends GPS or disconnects.",
          "Ekran kilitliyken veya başka bir uygulamadayken bileklikten GPS başlatmak için Her Zaman ve Tam Konum’u seç. Bileklik GPS’i sonlandırdığında veya bağlantı kesildiğinde rota kaydı durur."
        )).font(.footnote).foregroundStyle(.secondary)
        switch recorder.access.action(upgradeRequested: recorder.upgradeRequested) {
        case .requestWhenInUse:
          Button(label("Allow location while using the app", "Kullanırken konuma izin ver")) {
            recorder.requestAccess()
          }
        case .requestAlways:
          Button(label("Request Always access", "Her Zaman izni iste")) {
            recorder.requestAccess()
          }
        case .settings:
          Button(label("Open iOS Settings", "iOS Ayarlarını aç")) {
            if let url = URL(string: UIApplication.openSettingsURLString) { UIApplication.shared.open(url) }
          }
        case .none: EmptyView()
        }
      }
      if band.confirmed || !band.trace.lines.isEmpty {
        if !band.gps.isEmpty { Text(band.gps).font(.subheadline) }
        DisclosureGroup(label("GPS connection details", "GPS bağlantı ayrıntıları")) {
          Text(label(
            "BG means background, FG means foreground. FIRST UPDATE marks the first location callback and FIRST FIX the first usable position. Coordinates are omitted.",
            "BG arka planı, FG ön planı gösterir. FIRST UPDATE ilk konum bildirimini, FIRST FIX ilk kullanılabilir konumu işaretler. Koordinatlar gösterilmez."
          )).font(.footnote)
          if !band.trace.lines.isEmpty {
            Text(band.trace.lines.joined(separator: "\n"))
              .font(.caption.monospaced()).textSelection(.enabled)
          }
        }
      }
      if !recorder.error.isEmpty { Text(recorder.error).foregroundStyle(.red) }
      if recorder.count == 0 {
        Text(label("No saved routes", "Kayıtlı rota yok")).foregroundStyle(.secondary)
      } else {
        NavigationLink {
          WorkoutHistory(
            file: recorder.file, starts: recorder.starts, count: recorder.count,
            breaks: Set(recorder.breaks)
          )
          .toolbar {
            Button(role: .destructive) {
              deleting = true
            } label: {
              Label(label("Delete GPS history", "GPS geçmişini sil"), systemImage: "trash")
            }.disabled(recorder.running)
          }.confirmationDialog(
            label("Delete all GPS points?", "Tüm GPS noktaları silinsin mi?"),
            isPresented: $deleting, titleVisibility: .visible
          ) {
            Button(label("Delete", "Sil"), role: .destructive) {
              if !recorder.running { recorder.clear() }
            }
          }
        } label: {
          Label(label("Workout routes", "Antrenman rotaları"), systemImage: "map")
        }
      }
    }
  }
}

private extension WorkoutLocationAccess {
  var title: String {
    switch self {
    case .unknown: return label("Not requested", "İstenmedi")
    case .blocked: return label("Unavailable", "İzin yok")
    case .approximate: return label("Precise Location off", "Tam Konum kapalı")
    case .whenInUse: return label("While Using the App", "Kullanırken")
    case .always: return label("Always · Precise", "Her Zaman · Tam")
    }
  }
}

@MainActor
final class Recorder: NSObject, ObservableObject, @preconcurrency CLLocationManagerDelegate {
  @Published private(set) var access = WorkoutLocationAccess.unknown
  @Published private(set) var upgradeRequested = false
  var onLocationEvent: ((GPSTrace.LocationEvent) -> Void)?
  private var receivedUpdate = false
  private var updating = false

  func refreshAccess() {
    switch manager.authorizationStatus {
    case .notDetermined: access = .unknown
    case .authorizedAlways, .authorizedWhenInUse:
      access = manager.accuracyAuthorization == .fullAccuracy
        ? (manager.authorizationStatus == .authorizedAlways ? .always : .whenInUse)
        : .approximate
    default: access = .blocked
    }
  }

  // Only the foreground GPS button can request an upgrade. iOS can silently
  // ignore a repeat request, so keep a Settings fallback after the first tap.
  func requestAccess() {
    guard UIApplication.shared.applicationState == .active else { return }
    refreshAccess()
    switch access.action(upgradeRequested: upgradeRequested) {
    case .requestWhenInUse: manager.requestWhenInUseAuthorization()
    case .requestAlways:
      upgradeRequested = true
      manager.requestAlwaysAuthorization()
    case .settings, .none: break
    }
  }
  var onFix: ((CLLocation) -> Void)?
  var onRecording: ((Bool) -> Void)?
  private(set) var starts = UserDefaults.standard.array(forKey: "workoutStarts") as? [Int] ?? []
  private(set) var breaks = UserDefaults.standard.array(forKey: "routeBreaks") as? [Int] ?? []
  private var buffer = RouteBuffer()
  private var newRoute = true
  @Published var firstFixSeconds: Double?
  @Published var running = false { didSet { onRecording?(running) } }
  @Published var count = 0
  @Published var start: Date?
  @Published var error = ""
  private let manager = CLLocationManager()
  private var last: CLLocation?
  let file = URL.applicationSupportDirectory.appending(path: "route.bin")

  override init() {
    super.init()
    manager.delegate = self
    refreshAccess()
    manager.activityType = .fitness
    manager.desiredAccuracy = kCLLocationAccuracyBest
    manager.distanceFilter = kCLDistanceFilterNone
    manager.allowsBackgroundLocationUpdates = true
    manager.showsBackgroundLocationIndicator = true
    manager.pausesLocationUpdatesAutomatically = false
    do {
      try FileManager.default.createDirectory(
        at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
      if !FileManager.default.fileExists(atPath: file.path) {
        try Data().write(to: file, options: .completeFileProtectionUntilFirstUserAuthentication)
      }
      var url = file
      var values = URLResourceValues()
      values.isExcludedFromBackup = true
      try url.setResourceValues(values)
      let saved = try Data(contentsOf: file)
      count = saved.count / 12
      try removeShortRoutes(saved)
    } catch { self.error = error.localizedDescription }
  }

  func clear() {
    do {
      try Data().write(to: file)
      starts = []
      breaks = []
      UserDefaults.standard.removeObject(forKey: "routeBreaks")
      UserDefaults.standard.removeObject(forKey: "workoutStarts")
      count = 0
      firstFixSeconds = nil
    } catch { self.error = error.localizedDescription }
  }

  private func removeShortRoutes(_ saved: Data) throws {
    let prefs = UserDefaults.standard
    let journal = file.appendingPathExtension("migration")
    // Recover offsets if the app quit between file replacement and defaults update.
    if FileManager.default.fileExists(atPath: journal.path) {
      let info = try JSONDecoder().decode([[Int]].self, from: Data(contentsOf: journal))
      if info.count == 3 && info[0] == [saved.count] {
        starts = info[1]
        breaks = info[2]
        prefs.set(starts, forKey: "workoutStarts")
        prefs.set(breaks, forKey: "routeBreaks")
        prefs.set(true, forKey: "routeMinuteMigration")
      }
      try FileManager.default.removeItem(at: journal)
    }
    guard !prefs.bool(forKey: "routeMinuteMigration") else { return }
    if let cleaned = RouteCleanup.compact(saved, starts: starts, breaks: breaks),
      cleaned.data.count < saved.count
    {
      try JSONEncoder().encode([[cleaned.data.count], cleaned.starts, cleaned.breaks]).write(
        to: journal, options: [.atomic, .completeFileProtectionUntilFirstUserAuthentication])
      try cleaned.data.write(
        to: file, options: [.atomic, .completeFileProtectionUntilFirstUserAuthentication])
      var url = file
      var values = URLResourceValues()
      values.isExcludedFromBackup = true
      try? url.setResourceValues(values)
      starts = cleaned.starts
      breaks = cleaned.breaks
      count = cleaned.data.count / 12
      prefs.set(starts, forKey: "workoutStarts")
      prefs.set(breaks, forKey: "routeBreaks")
      prefs.set(true, forKey: "routeMinuteMigration")
      try FileManager.default.removeItem(at: journal)
    }
    prefs.set(true, forKey: "routeMinuteMigration")
  }

  func follow(_ state: BandCapture) {
    if (state == .active) != running { toggle() }
  }

  private func persist(_ bytes: Data) throws {
    guard !bytes.isEmpty else { return }
    let handle = try FileHandle(forWritingTo: file)
    defer { try? handle.close() }
    let offset = try handle.seekToEnd()
    guard offset == UInt64(count * 12) else { throw BandError.packet }
    if newRoute {
      if starts.last != count { starts.append(count) }
      UserDefaults.standard.set(starts, forKey: "workoutStarts")
      newRoute = false
    }
    do { try handle.write(contentsOf: bytes) } catch {
      try? handle.truncate(atOffset: offset)
      throw error
    }
    count += bytes.count / 12
  }

  private func toggle() {
    error = ""
    running.toggle()
    last = nil
    if running {
      buffer = RouteBuffer()
      newRoute = true
      firstFixSeconds = nil
      receivedUpdate = false
      start = Date()
      authorize()
    } else {
      if let start {
        let elapsed = Date().timeIntervalSince(start)
        do { try persist(buffer.drain(elapsed: elapsed)) } catch {
          self.error = error.localizedDescription
        }
      }
      buffer = RouteBuffer()
      start = nil
      stopUpdates()
    }
  }

  private func stopUpdates() {
    guard updating else { return }
    updating = false
    manager.stopUpdatingLocation()
    onLocationEvent?(.stop)
  }

  func locationManagerDidChangeAuthorization(_ manager: CLLocationManager) {
    refreshAccess()
    if running { authorize() }
  }

  private func authorize() {
    switch manager.authorizationStatus {
    case .notDetermined: manager.requestWhenInUseAuthorization()
    case .authorizedAlways, .authorizedWhenInUse:
      guard manager.accuracyAuthorization == .fullAccuracy else {
        start = nil
        running = false
        stopUpdates()
        error = label("Enable Precise Location in Settings.", "Ayarlardan Tam Konum’u aç.")
        return
      }
      guard !updating else { return }
      updating = true
      onLocationEvent?(.start)
      manager.startUpdatingLocation()
    default:
      stopUpdates()
      start = nil
      running = false
      error = label("Allow precise location in Settings.", "Ayarlardan tam konum izni ver.")
    }
  }

  func locationManager(_ manager: CLLocationManager, didFailWithError failure: Error) {
    guard running else { return }
    if error.isEmpty { onLocationEvent?(.error) }
    error = failure.localizedDescription
  }

  func locationManager(_ manager: CLLocationManager, didUpdateLocations locations: [CLLocation]) {
    guard running, let start else { return }
    if !receivedUpdate {
      receivedUpdate = true
      onLocationEvent?(.update)
    }
    do {
      for p in locations
      where p.timestamp >= start && p.horizontalAccuracy >= 0 && p.horizontalAccuracy <= 30
        && CLLocationCoordinate2DIsValid(p.coordinate) && abs(p.timestamp.timeIntervalSinceNow) < 60
      {
        if let last {
          let elapsed = p.timestamp.timeIntervalSince(last.timestamp)
          if elapsed < 0.9 || (elapsed <= 60 && p.distance(from: last) > elapsed * 40) { continue }
        }
        let sample = Packets.sample(
          time: p.timestamp.timeIntervalSince1970, latitude: p.coordinate.latitude,
          longitude: p.coordinate.longitude)
        let ready = buffer.append(sample, elapsed: p.timestamp.timeIntervalSince(start))
        try persist(ready)
        if abs(p.timestamp.timeIntervalSinceNow) <= 10 {
          if firstFixSeconds == nil {
            onLocationEvent?(.fix)
            firstFixSeconds = Date().timeIntervalSince(start)
            UINotificationFeedbackGenerator().notificationOccurred(.success)
          }
        }
        onFix?(p)
        last = p
        error = ""
      }
    } catch {
      onLocationEvent?(.storage)
      stopUpdates()
      self.start = nil
      running = false
      self.error = error.localizedDescription
    }
  }
}

private struct PairingProfile: View {
  @State private var height = ""
  @State private var weight = ""
  @State private var birth = Date()
  @State private var gender: UInt8 = 0
  let cancel: () -> Void
  let submit: (BandProfile) -> Void
  let reset: Bool
  var body: some View {
    NavigationStack {
      Form {
        Section {
          TextField(label("Height (cm)", "Boy (cm)"), text: $height).keyboardType(.numberPad)
          TextField(label("Weight (kg)", "Kilo (kg)"), text: $weight).keyboardType(.numberPad)
          DatePicker(label("Birth date", "Doğum tarihi"), selection: $birth, in: ...Date(), displayedComponents: .date)
          Picker(label("Gender", "Cinsiyet"), selection: $gender) {
            Text(label("Choose", "Seç")).tag(UInt8(0))
            Text(label("Male", "Erkek")).tag(UInt8(1))
            Text(label("Female", "Kadın")).tag(UInt8(2))
          }
        } footer: {
          Text(label("Enter 100–230 cm, 30–200 kg and age 5–120. Pairing completes account-free setup right away (clock sync and acceptance of Huawei’s user license, device information management and software update service statements) and sends your profile for calorie estimates.",
                     "Boy 100–230 cm, kilo 30–200 kg, yaş 5–120. Eşleştirme aynı oturumda hesapsız kurulumu tamamlar (saat eşitleme ile Huawei kullanıcı lisansı, cihaz bilgisi yönetimi ve yazılım güncelleme hizmeti beyanlarının kabulü) ve kalori hesabı için profilini gönderir."))
        }
        Text(reset
          ? label("Pair again only after a band reset. Health history is kept and the saved key changes after wrist confirmation.",
                  "Yalnızca bilekliği sıfırladıysan yeniden eşleştir. Sağlık geçmişin korunur ve kayıtlı anahtar bileğinde onayladıktan sonra değişir.")
          : label("A new pairing may replace your existing Linux or phone pairing. Confirm on your wrist only if you want to switch.",
                  "Yeni eşleşme mevcut Linux veya telefon eşleşmesinin yerini alabilir. Yalnızca geçiş yapmak istiyorsan bileğinden onayla."))
        let profile = BandProfile.pairing(height: height, weight: weight, birth: birth, gender: gender)
        Button(label("Pair and set up", "Eşleştir ve kur")) {
          if let profile { submit(profile) }
        }.disabled(profile == nil)
        Button(label("Cancel", "Vazgeç"), role: .cancel, action: cancel)
      }.navigationTitle(label("Personal profile", "Kişisel profil"))
    }.interactiveDismissDisabled()
  }
}

struct DirectSection: View {
  @ObservedObject var band: DirectBand
  let recording: Bool
  @State private var showActivation = false
  @State private var profileOpen = false

  var body: some View {
    Section {
      if band.ready {
        OperationStatus(band: band, scope: .profile)
        LabeledContent("Huawei Band 10") {
          if let battery = band.battery {
            Label("\(battery)%", systemImage: "battery.75percent")
          }
        }
        if band.needsSetup {
          Button(label("Complete account-free setup", "Hesapsız kurulumu tamamla")) {
            showActivation = true
          }.disabled(band.configuring || recording || band.working || band.locating)
            .alert(
              label("Complete setup?", "Kurulum tamamlansın mı?"), isPresented: $showActivation
            ) {
              Button(label("Cancel", "Vazgeç"), role: .cancel) {}
              Button(label("Accept and set up", "Kabul et ve kur")) { band.activate() }
            } message: {
              Text(
                label(
                  "Sync the clock and declare account-free use. This sends acceptance of Huawei’s user license, device information management and software update service statements to the band. Only continue if you agree. No account switch or reset.",
                  "Saat eşitlenir ve hesapsız kullanım bildirilir. Huawei kullanıcı lisansı, cihaz bilgisi yönetimi ve yazılım güncelleme hizmeti beyanlarını kabul ettiğin bilekliğe iletilir. Yalnızca kabul ediyorsan devam et. Hesap değişmez, bileklik sıfırlanmaz."
                ))
            }
        }
        Text(
          band.notificationsAllowed
            ? label(
              "System notification sharing allowed",
              "Sistem bildirimlerini paylaşma izni verildi"
            )
            : label(
              "Allow notification sharing in Bluetooth settings",
              "Bluetooth ayarlarından bildirim paylaşımına izin ver")
        )
        .font(.footnote)
        if !band.musicStatus.isEmpty { Label(band.musicStatus, systemImage: "music.note") }
        if band.volumeWarning {
          Text(
            label(
              "Volume change not confirmed. Check the audio output on your iPhone.",
              "Ses değişikliği doğrulanamadı. iPhone’daki ses çıkışını kontrol et."
            ) + (band.volumeDiagnostic.isEmpty ? "" : " (\(band.volumeDiagnostic))")
          )
          .font(.footnote).foregroundStyle(.secondary)
        }
      } else if !band.busy {
        Toggle(label("Reconnect automatically", "Otomatik yeniden bağlan"), isOn: $band.reconnect)
      }
      if !band.status.isEmpty {
        Label(band.status, systemImage: band.confirmed ? "checkmark.circle.fill" : "info.circle")
          .foregroundStyle(band.confirmed ? Color.green : Color.secondary)
          .font(.subheadline)
      }
      if !band.pairingStages.isEmpty && !band.confirmed {
        Text(band.pairingStages.joined(separator: " · "))
          .font(.footnote.monospaced()).textSelection(.enabled)
      }
      if !band.diagnostic.isEmpty {
        Text(band.diagnostic).font(.footnote.monospaced()).textSelection(.enabled)
      }
      ForEach(band.devices, id: \.identifier) { device in
        Button((device.name ?? "Band 10") + " · " + device.identifier.uuidString.prefix(4)) {
          band.select(device)
        }
      }
      if band.busy {
        Button(label("Disconnect", "Bağlantıyı kes"), role: .destructive) { band.disconnect() }
      } else {
        if band.offerRePair {
          Button {
            profileOpen = true
          } label: {
            Label(
              label("Pair reset band", "Sıfırlanmış bilekliği eşleştir"),
              systemImage: "arrow.triangle.2.circlepath")
          }
        }
        Button {
          band.scan()
        } label: {
          Label(
            label("Find Band 10", "Band 10’u ara"),
            systemImage: "applewatch.radiowaves.left.and.right")
        }
      }
    } header: {
      Text(label("Direct connection", "Doğrudan bağlantı"))
    } footer: {
      if !band.busy {
        Text(
          label(
            "Calls, system notifications and music control are enabled automatically with iOS Bluetooth and media permissions.",
            "Aramalar, sistem bildirimleri ve müzik kontrolü iOS Bluetooth ve medya izinleriyle otomatik olarak etkinleştirilir."
          ))
      }
    }
    .sheet(isPresented: $profileOpen) {
      PairingProfile(cancel: { profileOpen = false }, submit: { profile in
        profileOpen = false
        band.pair(with: profile, reset: true)
      }, reset: true)
    }
    .sheet(isPresented: $band.confirmPair) {
      PairingProfile(cancel: { band.disconnect() }, submit: { profile in
        band.confirmPair = false
        band.pair(with: profile, reset: false)
      }, reset: false)
    }
  }
}

struct RoutePreview: View {
  let points: [CLLocation]
  let breaks: Set<Int>

  var body: some View {
    Canvas { context, size in
      guard let first = points.first else { return }
      let origin = first.coordinate
      let scale = cos(origin.latitude * .pi / 180)
      let coords = points.map { p in
        CGPoint(
          x: (p.coordinate.longitude - origin.longitude) * scale,
          y: origin.latitude - p.coordinate.latitude)
      }
      let xs = coords.map(\.x)
      let ys = coords.map(\.y)
      let x = xs.min() ?? 0
      let y = ys.min() ?? 0
      let w = (xs.max() ?? 0) - x
      let h = (ys.max() ?? 0) - y
      let zoom = min((size.width - 20) / max(w, 0.00001), (size.height - 20) / max(h, 0.00001))
      var line = Path()
      for (i, point) in coords.enumerated() {
        let v = CGPoint(
          x: size.width / 2 + (point.x - x - w / 2) * zoom,
          y: size.height / 2 + (point.y - y - h / 2) * zoom)
        if i == 0 || breaks.contains(i)
          || points[i].timestamp.timeIntervalSince(points[i - 1].timestamp) > 60
        {
          line.move(to: v)
        } else {
          line.addLine(to: v)
        }
        if i == 0 || i == coords.count - 1 {
          context.fill(
            Path(ellipseIn: CGRect(x: v.x - 5, y: v.y - 5, width: 10, height: 10)),
            with: .color(i == 0 ? .green : .orange))
        }
      }
      context.stroke(line, with: .color(.teal), lineWidth: 2)
    }.frame(height: 145)
  }
}

struct WorkoutHistory: View {
  let file: URL
  let starts: [Int]
  let count: Int
  let breaks: Set<Int>
  @State private var data = Data()
  @State private var error = ""

  var body: some View {
    List {
      if !error.isEmpty { Text(error) }
      let limit = min(count, data.count / 12)
      let indices = Set(starts.filter { $0 >= 0 && $0 < limit } + [0, limit]).sorted()
      ForEach(indices.indices.dropLast().reversed(), id: \.self) { i in
        if let point = Packets.decode(data, offset: indices[i] * 12) {
          let date = Date(timeIntervalSince1970: Double(point.time))
          NavigationLink(date.formatted(date: .abbreviated, time: .shortened)) {
            SavedRoute(data: data, range: indices[i]..<indices[i + 1], breaks: breaks)
          }
        }
      }
    }.navigationTitle(label("Workout routes", "Antrenman rotaları"))
      .task {
        do { data = try Data(contentsOf: file, options: .mappedIfSafe) } catch {
          self.error = error.localizedDescription
        }
      }
  }
}

struct SavedRoute: View {
  let data: Data
  let range: Range<Int>
  let breaks: Set<Int>
  @State private var gaps = Set<Int>()
  @State private var paused = 0.0
  @State private var points: [CLLocation] = []
  @State private var meters = 0.0

  var body: some View {
    List {
      if let first = points.first, let last = points.last {
        Text(first.timestamp.formatted())
        RoutePreview(points: points, breaks: gaps)
        LabeledContent(label("Distance", "Mesafe"), value: String(format: "%.2f km", meters / 1000))
        LabeledContent(
          label("Time", "Süre"),
          value: Duration.seconds(
            max(0, last.timestamp.timeIntervalSince(first.timestamp) - paused)
          ).formatted(
            .time(pattern: .hourMinuteSecond)))
        LabeledContent(label("GPS points", "GPS noktaları"), value: String(points.count))
      }
    }.navigationTitle(label("Workout", "Antrenman")).task {
      var locations = [CLLocation]()
      var distance = 0.0
      var skipped = 0.0
      var segments = Set<Int>()
      for i in range {
        guard let sample = Packets.decode(data, offset: i * 12) else { continue }
        let coordinate = CLLocationCoordinate2D(latitude: sample.lat, longitude: sample.lon)
        let point = CLLocation(
          coordinate: coordinate, altitude: 0, horizontalAccuracy: -1,
          verticalAccuracy: -1, timestamp: Date(timeIntervalSince1970: Double(sample.time)))
        if let prev = locations.last {
          let elapsed = point.timestamp.timeIntervalSince(prev.timestamp)
          let d = point.distance(from: prev)
          if breaks.contains(i) {
            segments.insert(locations.count)
            skipped += max(0, elapsed)
          } else if elapsed > 0 && elapsed <= 60 && d <= elapsed * 40 {
            distance += d
          }
        }
        locations.append(point)
      }
      paused = skipped
      gaps = segments
      points = locations
      meters = distance
    }
  }
}
