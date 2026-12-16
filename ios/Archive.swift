import CryptoKit
import Security
import SwiftUI
import UniformTypeIdentifiers

private actor Store {
  private var cache: [Sample]?
  func merge(_ additions: [Sample], overwrite: Bool) throws -> [Sample] {
    let fm = FileManager.default
    var folder = URL.applicationSupportDirectory.appending(
      path: "Health", directoryHint: .isDirectory)
    try fm.createDirectory(at: folder, withIntermediateDirectories: true)
    var attrs = URLResourceValues()
    attrs.isExcludedFromBackup = true
    try folder.setResourceValues(attrs)
    let url = folder.appending(path: "v1.json")
    if cache == nil {
      cache =
        fm.fileExists(atPath: url.path)
        ? try JSONDecoder().decode([Sample].self, from: Data(contentsOf: url)) : []
    }
    if !additions.isEmpty {
      let updated = Sample.merged(cache ?? [], additions, overwrite: overwrite)
      try JSONEncoder().encode(updated).write(
        to: url, options: [.atomic, .completeFileProtectionUntilFirstUserAuthentication])
      cache = updated
    }
    return cache ?? []
  }
}

@MainActor final class HealthArchive: ObservableObject {
  private let store = Store()
  @Published private(set) var rows = [Sample]()
  @Published private(set) var displayRows = [Sample]()
  @Published var error = false
  private var estimateURL: URL {
    URL.applicationSupportDirectory.appending(path: "Health/energy-estimate.json")
  }
  func setEstimate(_ value: EnergyEstimate?) throws {
    let url = estimateURL
    if let value {
      let data = try JSONEncoder().encode(value)
      if (try? Data(contentsOf: url)) == data { return }
      try data.write(to: url, options: [.atomic, .completeFileProtectionUntilFirstUserAuthentication])
    } else if FileManager.default.fileExists(atPath: url.path) {
      try FileManager.default.removeItem(at: url)
    } else { return }
    displayRows = value?.display(rows) ?? rows
  }
  func merge(_ additions: [Sample], overwrite: Bool = true) async throws {
    do {
      rows = try await store.merge(additions, overwrite: overwrite)
      let estimate = try? JSONDecoder().decode(EnergyEstimate.self, from: Data(contentsOf: estimateURL))
      displayRows = estimate?.display(rows) ?? rows
      error = false
    } catch {
      self.error = true
      throw error
    }
  }
}

struct HealthDocument: FileDocument {
  static var readableContentTypes: [UTType] { [.data] }
  let data: Data
  init(_ data: Data) { self.data = data }
  init(configuration: ReadConfiguration) throws {
    data = configuration.file.regularFileContents ?? Data()
  }
  func fileWrapper(configuration: WriteConfiguration) throws -> FileWrapper {
    FileWrapper(regularFileWithContents: data)
  }
}

struct ArchiveView: View {
  @ObservedObject var archive: HealthArchive
  @State private var document: HealthDocument?
  @State private var exporting = false
  @State private var importing = false
  @State private var restoring = false
  @State private var choosingFolder = false
  @AppStorage("automaticFolder") private var folder: Data?
  @State private var filename = ""
  @State private var message = ""
  @FocusState private var enteringKey: Bool
  @State private var key = ""
  @State private var busy = false
  var body: some View {
    Form {
      Section {
        LabeledContent(label("Records", "Kayıtlar"), value: String(archive.rows.count))
        if let first = archive.rows.first, let last = archive.rows.last {
          Text(first.date.formatted() + " – " + last.date.formatted()).font(.footnote)
        }
        Button(label("Import Apple Health XML", "Apple Sağlık XML içe aktar")) {
          choosingFolder = false
          restoring = false
          importing = true
        }
      } footer: {
        Text(
          label(
            "Only supported Huawei records from export.xml. Imported data is shown separately.",
            "export.xml içindeki desteklenen Huawei kayıtları alınır. İçe aktarılan veriler ayrı gösterilir."
          ))
      }
      Section {
        Button(label("Generate recovery key", "Kurtarma anahtarı üret")) {
          key = SymmetricKey(size: .bits256).withUnsafeBytes { Data($0).base64EncodedString() }
        }
        SecureField(label("Recovery key", "Kurtarma anahtarı"), text: $key)
          .focused($enteringKey).submitLabel(.done).onSubmit { enteringKey = false }
          .textInputAutocapitalization(.never).autocorrectionDisabled()
        if let bytes = Data(base64Encoded: key), bytes.count == 32 {
          Button(label("Copy key for 60 seconds", "Anahtarı 60 saniyeliğine kopyala")) {
            UIPasteboard.general.setItems(
              [[UTType.utf8PlainText.identifier: key]],
              options: [.localOnly: true, .expirationDate: Date().addingTimeInterval(60)])
          }
          Button(label("Choose automatic backup folder", "Otomatik yedek klasörü seç")) {
            choosingFolder = true
            importing = true
          }
          Button(label("Encrypted backup", "Şifreli yedek")) { export("band.backup", bytes) }
          Button(label("Restore and merge", "Geri yükle ve birleştir")) {
            choosingFolder = false
            restoring = true
            importing = true
          }
        }
        if folder != nil {
          Button(label("Disable automatic backup", "Otomatik yedeği kapat")) {
            folder = nil
            SecItemDelete(PrivateItem.query("auto") as CFDictionary)
          }
        }
      } header: {
        Text(label("iPhone backup", "iPhone yedeği"))
      } footer: {
        Text(
          label(
            "Choosing a folder stores this key in Keychain and writes a daily encrypted copy after a full sync. Save the key separately. Recovery needs it. Includes health and workouts, excludes GPS and pairing. Existing readings take priority.",
            "Klasör seçilince anahtar Anahtarlık’ta saklanır ve tam eşitlemeden sonra günlük şifreli kopya yazılır. Anahtarı ayrı sakla. Geri yüklemede gerekir. Sağlık ve antrenmanlar dahil, GPS ve eşleşme hariç. Mevcut ölçümler korunur."
          ))
      }
      Section {
        Button(label("Export CSV", "CSV dışa aktar")) { export("health.csv", nil) }
        Button(label("Export JSON", "JSON dışa aktar")) { export("health.json", nil) }
      } footer: {
        Text(
          label(
            "These exports contain unencrypted health data.",
            "Bu dosyalar şifresiz sağlık verisi içerir."))
      }
      if !message.isEmpty { Text(message) }
      if busy { ProgressView() }
    }.disabled(busy).navigationTitle(label("Archive", "Arşiv"))
      .scrollDismissesKeyboard(.immediately)
      .toolbar {
        ToolbarItemGroup(placement: .keyboard) {
          Spacer()
          Button(label("Done", "Bitti")) { enteringKey = false }
        }
      }
      .fileExporter(
        isPresented: $exporting, document: document, contentType: .data, defaultFilename: filename
      ) { result in
        document = nil
        if case .failure = result { message = label("Export failed", "Dışa aktarılamadı") }
      }
      .fileImporter(
        isPresented: $importing,
        allowedContentTypes: choosingFolder ? [.folder] : restoring ? [.data] : [.xml]
      ) { result in
        guard case .success(let url) = result else { return }
        let restore = restoring
        let secret = Data(base64Encoded: key) ?? Data()
        if choosingFolder {
          do {
            try AutomaticBackup.enable(url, key: secret)
            message = label("Automatic backup enabled", "Otomatik yedek açıldı")
          } catch { message = label("Cannot use folder", "Klasör kullanılamadı") }
          return
        }
        busy = true
        Task {
          defer { busy = false }
          do {
            let rows = try await Task.detached {
              let access = url.startAccessingSecurityScopedResource()
              defer { if access { url.stopAccessingSecurityScopedResource() } }
              if restore { return try Backup.open(Data(contentsOf: url), key: secret) }
              guard let parser = XMLParser(contentsOf: url) else { throw BandError.packet }
              return try HuaweiXML.read(parser)
            }.value
            try await archive.merge(rows, overwrite: !restore)
            message = label("Read", "Okunan") + " · \(rows.count)"
          } catch { message = label("Check file or key", "Dosyayı veya anahtarı kontrol et") }
        }
      }
  }

  private func export(_ name: String, _ secret: Data?) {
    let rows = archive.rows
    busy = true
    Task {
      defer { busy = false }
      do {
        let data = try await Task.detached {
          if let secret { return try Backup.seal(rows, key: secret) }
          if name.hasSuffix("json") { return try JSONEncoder().encode(rows) }
          var csv = "metric,start_unix,end_unix,value,imported\n"
          for row in rows {
            csv += "\(row.kind.rawValue),\(row.start),\(row.end),\(row.value),\(row.imported)\n"
          }
          return Data(csv.utf8)
        }.value
        filename = name
        document = HealthDocument(data)
        exporting = true
      } catch { message = label("Export failed", "Dışa aktarılamadı") }
    }
  }
}

// Separate from HiChain. Never include either key in a portable archive.
enum PrivateItem {
  static func read(_ account: String) throws -> Data? {
    var q = query(account)
    q[kSecReturnData as String] = true
    var item: CFTypeRef?
    let status = SecItemCopyMatching(q as CFDictionary, &item)
    if status == errSecItemNotFound { return nil }
    guard status == errSecSuccess, let bytes = item as? Data else { throw BandError.keychain }
    return bytes
  }
  static func save(_ data: Data, account: String) throws {
    var q = query(account)
    let fields = [kSecValueData as String: data] as CFDictionary
    let status = SecItemUpdate(q as CFDictionary, fields)
    if status == errSecSuccess { return }
    guard status == errSecItemNotFound else { throw BandError.keychain }
    q[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
    q[kSecValueData as String] = data
    guard SecItemAdd(q as CFDictionary, nil) == errSecSuccess else { throw BandError.keychain }
  }
  static func query(_ account: String) -> [String: Any] {
    [
      kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: "BandRoute.Archive",
      kSecAttrAccount as String: account,
    ]
  }
}

enum AutomaticBackup {
  static let name = "automaticFolder"
  static func enable(_ folder: URL, key: Data) throws {
    guard key.count == 32, folder.startAccessingSecurityScopedResource() else {
      throw BandError.keychain
    }
    defer { folder.stopAccessingSecurityScopedResource() }
    let bookmark = try folder.bookmarkData(
      options: .minimalBookmark, includingResourceValuesForKeys: nil, relativeTo: nil)
    try PrivateItem.save(key, account: "auto")
    UserDefaults.standard.set(bookmark, forKey: name)
  }
  static func write(_ rows: [Sample]) async throws {
    guard let bookmark = UserDefaults.standard.data(forKey: name), !rows.isEmpty else { return }
    try await Task.detached {
      var stale = false
      let folder = try URL(
        resolvingBookmarkData: bookmark, options: [], relativeTo: nil, bookmarkDataIsStale: &stale)
      guard !stale, folder.startAccessingSecurityScopedResource() else { throw BandError.keychain }
      defer { folder.stopAccessingSecurityScopedResource() }
      guard let key = try PrivateItem.read("auto") else { throw BandError.keychain }
      let day = Date().ISO8601Format().prefix(10)
      let hash = SHA256.hash(data: key).prefix(6).map { String(format: "%02x", $0) }.joined()
      let url = folder.appending(path: "BandRoute-\(day)-\(hash).backup")
      let data = try Backup.seal(rows, key: key)
      try data.write(to: url, options: .atomic)
    }.value
  }
}
