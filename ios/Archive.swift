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
  static var readableContentTypes: [UTType] { [.json, .commaSeparatedText] }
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
  @State private var format = HealthFile.json
  @State private var encrypt = false
  @State private var password = ""
  @State private var confirmation = ""
  @State private var pending: (HealthFile, Data)?
  @State private var unlock = ""
  @State private var message = ""
  @State private var busy = false

  var body: some View {
    Form {
      Section(label("Import", "İçe aktar")) {
        if let pending {
          SecureField(label("File password", "Dosya şifresi"), text: $unlock)
          Button(label("Unlock and import", "Şifreyi çöz ve içe aktar")) {
            read(pending.0, data: pending.1, secret: unlock)
          }.disabled(unlock.isEmpty)
          Button(label("Cancel", "Vazgeç"), role: .cancel) {
            self.pending = nil
            unlock = ""
            message = ""
          }
        } else {
          Button {
            message = ""
            importing = true
          } label: {
            Label(label("Choose JSON or CSV", "JSON veya CSV seç"), systemImage: "square.and.arrow.down")
          }
        }
      }
      Section {
        Picker(label("Format", "Biçim"), selection: $format) {
          Text("JSON").tag(HealthFile.json)
          Text("CSV").tag(HealthFile.csv)
        }.pickerStyle(.segmented)
        Toggle(label("Protect with password", "Şifreyle koru"), isOn: $encrypt)
          .onChange(of: encrypt) { _ in password = ""; confirmation = "" }
        if encrypt {
          SecureField(label("Password", "Şifre"), text: $password).textContentType(.newPassword)
          SecureField(label("Confirm password", "Şifreyi doğrula"), text: $confirmation)
            .textContentType(.newPassword)
          if !confirmation.isEmpty && password != confirmation {
            Text(label("Passwords do not match", "Şifreler eşleşmiyor")).foregroundStyle(.red)
          }
        }
        Button(action: export) {
          Label(label("Export", "Dışa aktar"), systemImage: "square.and.arrow.up")
        }.disabled(archive.rows.isEmpty || (encrypt && (password.isEmpty || password != confirmation)))
      } header: {
        Text(label("Export", "Dışa aktar"))
      } footer: {
        Text(encrypt
          ? label("Keep your password safe. It cannot be recovered.", "Şifreni sakla. Unutursan kurtarılamaz.")
          : label("The file contains unencrypted health data.", "Dosya şifresiz sağlık verisi içerir."))
      }
      Section {
        Text(label("Maximum file size for imports and exports is 128 MiB.",
          "İçe ve dışa aktarmada dosya boyutu en fazla 128 MiB olabilir."))
          .font(.footnote).foregroundStyle(.secondary)
      }
      if busy { ProgressView() }
      if !message.isEmpty { Text(message) }
    }
    .disabled(busy)
    .navigationTitle(label("Archive", "Arşiv"))
    .scrollDismissesKeyboard(.immediately)
    .fileExporter(isPresented: $exporting, document: document,
      contentType: format == .json ? .json : .commaSeparatedText,
      defaultFilename: (encrypt ? "health-encrypted." : "health.") + format.rawValue
    ) { result in
      document = nil
      if case .failure = result { message = label("Export failed", "Dışa aktarılamadı") }
    }
    .fileImporter(isPresented: $importing, allowedContentTypes: [.json, .commaSeparatedText]) { result in
      guard case .success(let url) = result,
        let type = HealthFile(rawValue: url.pathExtension.lowercased()) else {
        message = label("Cannot open file", "Dosya açılamadı")
        return
      }
      read(type, url: url)
    }
  }

  private func read(_ type: HealthFile, url: URL? = nil, data: Data? = nil, secret: String? = nil) {
    busy = true
    message = ""
    unlock = ""
    Task {
      defer { busy = false }
      do {
        let result = try await Task.detached { () throws -> ([Sample], Data?) in
          if let data { return (try type.decode(data, password: secret), nil) }
          guard let url else { throw BandError.packet }
          let access = url.startAccessingSecurityScopedResource()
          defer { if access { url.stopAccessingSecurityScopedResource() } }
          let bytes = try HealthFile.read(url)
          if try type.encryptedPayload(bytes) != nil { return ([], bytes) }
          return (try type.decode(bytes), nil)
        }.value
        if let bytes = result.1 { pending = (type, bytes); return }
        try await archive.merge(result.0, overwrite: false)
        pending = nil
        message = label("Records read", "Okunan kayıt") + " · \(result.0.count)"
      } catch {
        message = label("Check the file or password", "Dosyayı veya şifreyi kontrol et")
      }
    }
  }

  private func export() {
    let rows = archive.rows
    let type = format
    let secret = encrypt ? password : nil
    busy = true
    message = ""
    Task {
      defer { busy = false }
      do {
        let data = try await Task.detached { try type.encode(rows, password: secret) }.value
        guard data.count <= HealthFile.transferLimit else { throw BandError.packet }
        document = HealthDocument(data)
        password = ""
        confirmation = ""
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
