import Foundation

struct LocaleInfo: Identifiable, Hashable {
  let code: String
  let name: String
  let englishName: String
  let direction: String
  var id: String { code }
}

private struct LocaleFile: Decodable {
  struct Meta: Decodable {
    let code: String
    let name: String
    let english_name: String
    let direction: String?
  }
  let _meta: Meta
  let strings: [String: String]
}

enum Localization {
  private static let registry: (languages: [LocaleInfo], catalogs: [String: [String: String]]) = load()

  private static func load() -> ([LocaleInfo], [String: [String: String]]) {
    var candidates: [URL] = []
    if let res = Bundle.main.resourceURL {
      candidates.append(res.appendingPathComponent("locales"))
    }
    let cwd = URL(fileURLWithPath: FileManager.default.currentDirectoryPath)
    candidates.append(cwd.appendingPathComponent("locales"))
    candidates.append(cwd.appendingPathComponent("../../locales"))

    var urls: [URL] = []
    for dir in candidates {
      if let found = try? FileManager.default.contentsOfDirectory(
        at: dir, includingPropertiesForKeys: nil
      ).filter({ $0.pathExtension == "json" }), !found.isEmpty {
        urls = found
        break
      }
    }

    var languages: [LocaleInfo] = []
    var catalogs: [String: [String: String]] = [:]
    let decoder = JSONDecoder()

    for url in urls {
      guard let data = try? Data(contentsOf: url),
            let parsed = try? decoder.decode(LocaleFile.self, from: data)
      else { continue }
      let info = LocaleInfo(
        code: parsed._meta.code,
        name: parsed._meta.name,
        englishName: parsed._meta.english_name,
        direction: parsed._meta.direction ?? "ltr"
      )
      catalogs[info.code] = parsed.strings
      languages.append(info)
    }

    languages.sort { a, b in
      if a.code == "en" { return true }
      if b.code == "en" { return false }
      return a.code < b.code
    }

    if languages.isEmpty {
      languages = [LocaleInfo(code: "en", name: "English", englishName: "English", direction: "ltr")]
    }
    return (languages, catalogs)
  }

  static var availableLanguages: [LocaleInfo] {
    registry.languages
  }

  static var currentCode: String {
    let choice = UserDefaults.standard.string(forKey: "language") ?? "system"
    if choice != "system", registry.catalogs[choice] != nil {
      return choice
    }
    for preferred in Locale.preferredLanguages {
      if registry.catalogs[preferred] != nil {
        return preferred
      }
      let base = preferred.split(whereSeparator: { $0 == "-" || $0 == "_" }).first.map(String.init) ?? preferred
      if registry.catalogs[base] != nil {
        return base
      }
    }
    return "en"
  }

  static func translate(_ key: String) -> String {
    let code = currentCode
    if let val = registry.catalogs[code]?[key], !val.isEmpty {
      return val
    }
    if code != "en", let val = registry.catalogs["en"]?[key], !val.isEmpty {
      return val
    }
    return key
  }

  static func format(_ key: String, _ args: [Any]) -> String {
    var result = translate(key)
    for (idx, arg) in args.enumerated() {
      result = result.replacingOccurrences(of: "{\(idx)}", with: String(describing: arg))
    }
    return result
  }
}

func label(_ key: String) -> String {
  Localization.translate(key)
}

func label(_ key: String, _ args: Any...) -> String {
  Localization.format(key, args)
}
