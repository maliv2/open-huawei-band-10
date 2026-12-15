import ImageIO
import SwiftUI
import UniformTypeIdentifiers

struct FacesScreen: View {
  @ObservedObject var band: DirectBand
  @State private var choose = false
  @State private var confirm = false
  @State private var deleting: Face?
  @State private var package: WatchPackage?
  @State private var error = ""
  @State private var reading = false
  var body: some View {
    List {
      Section {
        Button(label("Read watch faces", "Kadranları oku")) { band.readFaces() }.disabled(
          !band.canSync)
        OperationStatus(band: band, scope: .faces)
        Button(label("Choose .hwt", ".hwt seç")) { choose = true }.disabled(reading || band.working)
        if !error.isEmpty { Text(error) }
        if let package {
          if let bytes = package.cover,
            let source = CGImageSourceCreateWithData(bytes as CFData, nil),
            let image = CGImageSourceCreateThumbnailAtIndex(
              source, 0,
              [
                kCGImageSourceCreateThumbnailFromImageAlways: true,
                kCGImageSourceThumbnailMaxPixelSize: 368,
              ] as CFDictionary)
          {
            Image(decorative: image, scale: 2)
          }
          Text(package.title + " · \(package.data.count) B")
          Button(label("Install and activate", "Yükle ve etkinleştir")) { confirm = true }
            .disabled(!band.canSync)
            .confirmationDialog(
              label(
                "Install this face on your band? Keep the app open.",
                "Bu kadran bilekliğe kurulsun mu? Uygulamayı açık tut."),
              isPresented: $confirm, titleVisibility: .visible
            ) {
              Button(label("Install", "Yükle")) {
                band.run(context: .faces) { job in
                  try await job.install(package)
                  return label("Installed and active", "Yüklendi ve etkin")
                }
              }
            }
        }
      } footer: {
        Text(
          label(
            "Use only trusted Band 10 packages (194 × 368).",
            "Yalnızca güvendiğin Band 10 paketlerini kullan (194 × 368)."))
      }
      ForEach(band.faces) { face in
        VStack(alignment: .leading) {
          Text(face.id)
          Text(face.factory ? label("Factory", "Fabrika") : label("Custom", "Özel")).font(.caption)
          if face.current {
            Label(label("Active", "Etkin"), systemImage: "checkmark.circle.fill")
          } else {
            Button(label("Activate", "Etkinleştir")) { band.readFaces(activate: face) }
            if !face.factory {
              Button(label("Delete", "Sil"), role: .destructive) { deleting = face }
            }
          }
        }.buttonStyle(.borderless).disabled(!band.canSync)
      }
    }.navigationTitle(label("Watch faces", "Kadranlar"))
      .task { await band.openInventory(.faces) }
      .alert(item: $deleting) { face in
        Alert(
          title: Text(label("Delete watch face?", "Kadran silinsin mi?")), message: Text(face.id),
          primaryButton: .destructive(Text(label("Delete", "Sil"))) {
            band.readFaces(activate: face, delete: true)
          },
          secondaryButton: .cancel(Text(label("Cancel", "Vazgeç"))))
      }
      .fileImporter(isPresented: $choose, allowedContentTypes: [.data]) { result in
        guard case .success(let url) = result else { return }
        package = nil
        error = ""
        reading = true
        Task {
          defer { reading = false }
          do {
            package = try await Task.detached {
              let access = url.startAccessingSecurityScopedResource()
              defer { if access { url.stopAccessingSecurityScopedResource() } }
              guard url.pathExtension.lowercased() == "hwt" else { throw BandError.packet }
              let handle = try FileHandle(forReadingFrom: url)
              defer { try? handle.close() }
              guard let bytes = try handle.read(upToCount: 33_554_433) else {
                throw BandError.packet
              }
              return try WatchPackage(bytes)
            }.value
          } catch {
            self.error = label("Invalid or incompatible .hwt", "Geçersiz veya uyumsuz .hwt")
          }
        }
      }
  }
}

extension Zones {
  static var names: [String] {
    [
      label("Warm-up", "Isınma"), label("Fat burning", "Yağ Yakma"), label("Aerobic", "Aerobik"),
      label("Anaerobic", "Anaerobik"), label("Extreme", "Ekstrem"),
    ]
  }
  static func saved(for id: String?) -> Zones? {
    guard let id, let data = UserDefaults.standard.data(forKey: "zones." + id),
      let config = try? JSONDecoder().decode(Zones.self, from: data), config.valid
    else { return nil }
    return config
  }
}
struct ZonesScreen: View {
  @ObservedObject var band: DirectBand
  @State private var zones = Zones()
  @State private var confirm = false
  var body: some View {
    Form {
      OperationStatus(band: band, scope: .zones)
      Toggle(label("High heart rate warning", "Yüksek nabız uyarısı"), isOn: $zones.warning)
      Stepper("\(zones.threshold) bpm", value: $zones.threshold, in: 100...220).disabled(
        !zones.warning)
      ForEach(0..<6, id: \.self) { i in
        let key = i == 5 ? label("Maximum", "Maksimum") : Zones.names[i]
        Stepper(key + " · \(zones.limits[i]) bpm", value: $zones.limits[i], in: 40...220)
      }
      if !zones.valid { Text(label("Values must be increasing.", "Değerler artan sırada olmalı.")) }
      if Zones.saved(for: band.preferenceID) == nil {
        Text(
          label(
            "Edit the example values before sending. These are not your current settings.",
            "Göndermeden önce örnek değerleri düzenle. Mevcut ayarlar okunmadı.")
        ).font(.footnote)
      }
      Button(label("Send to band", "Bilekliğe gönder")) { confirm = true }.disabled(
        !band.canSync || !zones.valid
      )
      .confirmationDialog(
        label("Replace band zones?", "Bileklikteki bölgeler değiştirilsin mi?"),
        isPresented: $confirm, titleVisibility: .visible
      ) {
        Button(label("Apply", "Uygula")) {
          let settings = zones
          band.run(context: .zones) { job in
            let commands = try await job.commands(7, [19, 33])
            let extended = commands.contains(33)
            guard extended || commands.contains(19) else { throw BandError.unsupported }
            let response = try await job.ask(
              7, extended ? 33 : 19, settings.payload(extended: extended))
            if response[127] == nil {
              return label(
                "Zones sent. Confirmation unavailable.", "Bölgeler gönderildi. Onay alınamadı.")
            }
            if let id = band.preferenceID {
              UserDefaults.standard.set(try JSONEncoder().encode(settings), forKey: "zones." + id)
            }
            UserDefaults.standard.set(Data(settings.limits), forKey: "zoneLimits")
            return label("Zones updated", "Bölgeler güncellendi")
          }
        }
      }
    }.navigationTitle(label("Heart rate zones", "Nabız bölgeleri")).task(id: band.preferenceID) {
      zones = Zones.saved(for: band.preferenceID) ?? Zones()
    }
  }
}

struct DeviceBackupView: View {
  @ObservedObject var band: DirectBand
  @State private var snapshot: BandSnapshot?
  @State private var replace = false
  @State private var restore = false
  @State private var message = ""
  var body: some View {
    Form {
      OperationStatus(band: band, scope: .backup)
      if !message.isEmpty { Text(message) }
      Section {
        Button(label("Save band backup", "Bileklik yedeğini kaydet")) {
          if snapshot != nil { replace = true } else { capture() }
        }.disabled(!band.canSync)
          .confirmationDialog(
            label("Replace saved backup?", "Kayıtlı yedek değiştirilsin mi?"),
            isPresented: $replace, titleVisibility: .visible
          ) {
            Button(label("Replace", "Değiştir"), role: .destructive) { capture() }
          }
      } footer: {
        Text(
          label(
            "Stored in this iPhone’s Keychain for this band. Includes alarms, active face and confirmed preferences sent by this app. No pairing keys or personal profile.",
            "Bu bileklik için iPhone Anahtarlığı’na kaydedilir. Alarmlar, etkin kadran ve bu uygulamadan gönderilip doğrulanan tercihler dahildir. Eşleşme anahtarı ve kişisel profil dahil değildir."
          ))
      }
      if let snapshot {
        Text(snapshot.date.formatted())
        LabeledContent(label("Alarms", "Alarmlar"), value: String(snapshot.alarms.count))
        if let name = snapshot.face { LabeledContent(label("Watch face", "Kadran"), value: name) }
        if let goal = snapshot.goal {
          LabeledContent(label("Step goal", "Adım hedefi"), value: String(goal))
        }
        if let zones = snapshot.zones {
          Text(zones.limits.map(String.init).joined(separator: " · ") + " bpm")
        }
        ForEach(BandSetting.all) { item in
          if let on = snapshot.switches[item.id] {
            LabeledContent(item.title, value: on ? label("On", "Açık") : label("Off", "Kapalı"))
          }
        }
        Button(label("Restore shown preferences", "Görünen tercihleri geri yükle")) {
          restore = true
        }
        .disabled(!band.canSync)
        .confirmationDialog(
          label(
            "Apply settings and add missing alarms?",
            "Ayarlar uygulansın ve eksik alarmlar eklensin mi?"), isPresented: $restore,
          titleVisibility: .visible
        ) {
          Button(label("Apply", "Uygula")) { apply(snapshot) }
        }
      }
    }.navigationTitle(label("Band backup", "Bileklik yedeği"))
      .task(id: band.preferenceID) {
        snapshot = nil
        guard let id = band.preferenceID else { return }
        do {
          if let data = try PrivateItem.read("band." + id) {
            snapshot = try JSONDecoder().decode(BandSnapshot.self, from: data)
          }
        } catch { message = label("Backup unavailable", "Yedek açılamadı") }
      }
  }

  private func capture() {
    guard let id = band.preferenceID else { return }
    band.run(context: .backup) { job in
      let alarms = try await job.readAlarms()
      let inventory = try await job.inventory()
      let defaults = UserDefaults.standard
      var switches = [String: Bool]()
      for item in BandSetting.all where item.service != 55 && item.command != 12 {
        switches[item.id] = defaults.object(forKey: "setting." + id + "." + item.id) as? Bool
      }
      let zones = try defaults.data(forKey: "zones." + id).map {
        try JSONDecoder().decode(Zones.self, from: $0)
      }
      let copy = BandSnapshot(
        alarms: alarms, face: inventory.first { $0.current }?.id,
        switches: switches, goal: defaults.object(forKey: "goal." + id) as? Int, zones: zones)
      try PrivateItem.save(JSONEncoder().encode(copy), account: "band." + id)
      snapshot = copy
      return label("Backup saved", "Yedek kaydedildi")
    }
  }

  private func apply(_ snapshot: BandSnapshot) {
    band.run(context: .backup) { job in
      var failed = [String]()
      do {
        let latest = try await job.readAlarms()
        let updated = try snapshot.addingMissing(to: latest)
        if latest != updated {
          try await job.require(8, [1])
          _ = try await job.ask(8, 1, BandAlarm.payload(updated))
          try await job.verifyAlarms(updated)
        }
      } catch { failed.append(label("Alarms", "Alarmlar")) }
      for item in BandSetting.all {
        guard let on = snapshot.switches[item.id], item.service != 55, item.command != 12 else {
          continue
        }
        do {
          try await job.require(item.service, [item.command])
          let result = try await job.ask(item.service, item.command, item.data(on))
          guard result[127] != nil else { throw BandError.packet }
          if let id = band.preferenceID {
            UserDefaults.standard.set(on, forKey: "setting." + id + "." + item.id)
          }
        } catch { failed.append(item.title) }
      }
      if let n = snapshot.goal, (500...50000).contains(n) {
        do {
          try await job.require(7, [1])
          let field: Bytes = [3, 1, 1, 4, 1, 0] + Wire.tlv(5, Wire.big(UInt32(n)))
          guard try await job.ask(7, 1, Wire.tlv(129, Wire.tlv(130, field)))[127] != nil else {
            throw BandError.packet
          }
          UserDefaults.standard.set(n, forKey: "goal")
        } catch { failed.append(label("Goal", "Hedef")) }
      }
      if let zones = snapshot.zones {
        do {
          let commands = try await job.commands(7, [19, 33])
          let ext = commands.contains(33)
          guard ext || commands.contains(19),
            try await job.ask(7, ext ? 33 : 19, zones.payload(extended: ext))[127] != nil
          else { throw BandError.packet }
          if let id = band.preferenceID {
            UserDefaults.standard.set(try JSONEncoder().encode(zones), forKey: "zones." + id)
          }
          UserDefaults.standard.set(Data(zones.limits), forKey: "zoneLimits")
        } catch { failed.append(label("Zones", "Bölgeler")) }
      }
      if let name = snapshot.face {
        do {
          let list = try await job.inventory()
          guard let face = list.first(where: { $0.id == name }) else { throw BandError.packet }
          if !face.current {
            _ = try await job.ask(39, 3, face.activate)
            band.faces = try await job.inventory()
            guard band.faces.contains(where: { $0.id == name && $0.current }) else {
              throw BandError.packet
            }
          }
        } catch { failed.append(label("Watch face", "Kadran")) }
      }
      return failed.isEmpty
        ? label("Restored", "Geri yüklendi")
        : label("Not confirmed", "Doğrulanamadı") + " · " + failed.joined(separator: ", ")
    }
  }
}
