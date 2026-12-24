import ImageIO
import PhotosUI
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
  @State private var pickedPhoto: PhotosPickerItem?
  @State private var loadingPhoto = false
  @State private var photoError = ""
  @State private var editingPhoto: GallerySourceImage?
  var body: some View {
    List {
      Section {
        OperationStatus(band: band, scope: .faces)
        PhotosPicker(selection: $pickedPhoto, matching: .images) {
          HStack {
            Label(label("Choose photo…", "Fotoğraf seç…"), systemImage: "photo.on.rectangle")
            Spacer()
            if loadingPhoto { ProgressView() }
          }
        }.disabled(loadingPhoto || band.working)
        if !photoError.isEmpty { Text(photoError).foregroundStyle(.secondary) }
      } header: {
        Text(label("Gallery wallpaper", "Galeri duvar kağıdı"))
      } footer: {
        Text(
          label(
            "Replace the built-in Gallery watch face with your own photo (194 × 368).",
            "Bileklikteki yerleşik Galeri kadranını kendi fotoğrafınla değiştir (194 × 368)."))
      }
      Section {
        Button(label("Read watch faces", "Kadranları oku")) { band.readFaces() }.disabled(
          !band.canSync)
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
          Text(face.displayName)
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
          title: Text(label("Delete watch face?", "Kadran silinsin mi?")), message: Text(face.displayName),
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
      .onChange(of: pickedPhoto) { item in
        guard let item else { return }
        photoError = ""
        loadingPhoto = true
        Task {
          defer {
            loadingPhoto = false
            pickedPhoto = nil
          }
          do {
            guard let data = try await item.loadTransferable(type: Data.self) else {
              throw BandError.packet
            }
            let title = label("Adjust photo", "Fotoğrafı ayarla")
            editingPhoto = try await Task.detached {
              try GallerySourceImage(data: data, title: title)
            }.value
          } catch {
            photoError = label("Could not load photo.", "Fotoğraf açılamadı.")
          }
        }
      }
      .sheet(item: $editingPhoto) { source in
        GalleryCropSheet(band: band, source: source) { photo in
          editingPhoto = nil
          band.run(context: .faces) { job in
            try await job.installGallery(photo)
            return label("Wallpaper uploaded", "Duvar kağıdı yüklendi")
          }
        }
      }
  }
}

private struct GalleryCropSheet: View {
  @ObservedObject var band: DirectBand
  let source: GallerySourceImage
  let onUpload: (GalleryPhoto) -> Void
  @Environment(\.dismiss) private var dismiss
  @State private var crop = GalleryCrop()
  @State private var dragStart: GalleryCrop?
  @State private var zoomStart: Double?
  @State private var preparing = false
  @State private var error = ""

  var body: some View {
    NavigationStack {
      VStack(spacing: 16) {
        GeometryReader { geo in
          let maxW = min(geo.size.width, 220)
          let maxH = min(geo.size.height, 368)
          let aspect: CGFloat = 194.0 / 368.0
          let viewH = min(maxH, maxW / aspect)
          let viewW = viewH * aspect
          Canvas { context, size in
            let sw = source.cgImage.width
            let sh = source.cgImage.height
            let rect = crop.cropRect(imageWidth: sw, imageHeight: sh)
            let sx = Double(size.width) / rect.width
            let sy = Double(size.height) / rect.height
            let drawRect = CGRect(
              x: -rect.x * sx,
              y: -rect.y * sy,
              width: Double(sw) * sx,
              height: Double(sh) * sy
            )
            context.draw(Image(decorative: source.cgImage, scale: 1), in: drawRect)
          }
          .frame(width: viewW, height: viewH)
          .background(Color.black)
          .clipShape(RoundedRectangle(cornerRadius: 28, style: .continuous))
          .overlay(
            RoundedRectangle(cornerRadius: 28, style: .continuous)
              .stroke(Color.secondary.opacity(0.45), lineWidth: 1.5)
          )
          .contentShape(Rectangle())
          .gesture(
            DragGesture(minimumDistance: 0)
              .onChanged { value in
                let base = dragStart ?? crop
                if dragStart == nil { dragStart = base }
                var next = base
                next.applyDrag(
                  dx: Double(value.translation.width),
                  dy: Double(value.translation.height),
                  viewWidth: Double(viewW),
                  viewHeight: Double(viewH),
                  imageWidth: source.cgImage.width,
                  imageHeight: source.cgImage.height
                )
                crop = next
              }
              .onEnded { _ in dragStart = nil }
          )
          .simultaneousGesture(
            MagnificationGesture()
              .onChanged { scale in
                let base = zoomStart ?? crop.zoom
                if zoomStart == nil { zoomStart = base }
                var next = crop
                next.zoom = base * Double(scale)
                crop = next.clamped()
              }
              .onEnded { _ in zoomStart = nil }
          )
          .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
        .frame(maxHeight: 380)

        HStack(spacing: 12) {
          Text(label("Zoom", "Yakınlaştır"))
            .font(.subheadline)
            .foregroundStyle(.secondary)
          Slider(value: $crop.zoom, in: 1.0...4.0, step: 0.02)
          Button(label("Center", "Ortala")) {
            crop = GalleryCrop()
          }
          .buttonStyle(.bordered)
        }

        Text(
          label(
            "194 × 368 · Drag to pan, pinch or slide to zoom.",
            "194 × 368 · Sürükleyerek kaydır, kıstırarak veya çubukla yakınlaştır.")
        )
        .font(.footnote)
        .foregroundStyle(.secondary)
        .multilineTextAlignment(.center)

        if !error.isEmpty {
          Text(error).font(.footnote).foregroundStyle(.red)
        } else if !band.canSync {
          Text(
            label(
              "Connect to your band to upload.",
              "Yüklemek için bilekliğe bağlan.")
          )
          .font(.footnote)
          .foregroundStyle(.secondary)
        }

        Button {
          preparing = true
          error = ""
          let currentCrop = crop
          Task {
            defer { preparing = false }
            do {
              let rendered = try await Task.detached {
                try source.render(crop: currentCrop)
              }.value
              onUpload(rendered)
            } catch {
              self.error = label("Could not prepare photo.", "Fotoğraf hazırlanamadı.")
            }
          }
        } label: {
          HStack {
            if preparing { ProgressView().tint(.white) }
            Text(label("Upload wallpaper", "Duvar kağıdını yükle"))
              .frame(maxWidth: .infinity)
          }
          .padding(.vertical, 6)
        }
        .buttonStyle(.borderedProminent)
        .disabled(!band.canSync || preparing)
      }
      .padding()
      .navigationTitle(source.title)
      .navigationBarTitleDisplayMode(.inline)
      .toolbar {
        ToolbarItem(placement: .cancellationAction) {
          Button(label("Cancel", "Vazgeç")) { dismiss() }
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
}

struct ZonesScreen: View {
  @ObservedObject var band: DirectBand
  @State private var custom = false
  @State private var zones = Zones()
  @State private var confirm = false
  private var profileID: String? {
    band.preferenceID ?? UserDefaults.standard.string(forKey: "band")
  }

  private func zoneRange(_ i: Int) -> String {
    i < 5
      ? "\(zones.limits[i])–\(max(Int(zones.limits[i]), Int(zones.limits[i + 1]) - (i == 4 ? 0 : 1))) bpm"
      : "\(zones.limits[i]) bpm"
  }

  var body: some View {
    Form {
      OperationStatus(band: band, scope: .zones)
      Section {
        Toggle(label("Edit manually", "Elle düzenle"), isOn: $custom)
          .onChange(of: custom) { enabled in
            if !enabled {
              zones = Zones.forAge(Zones.ageFromProfile(for: profileID) ?? 30)
              if let id = profileID {
                UserDefaults.standard.set(false, forKey: "zonesCustom." + id)
              }
            }
          }
      } footer: {
        Text(label(
          "By default, zones are calculated from your profile age and sent automatically on every sync. Enable manual editing to customize thresholds.",
          "Varsayılan olarak bölgeler profil yaşına göre hesaplanır ve her eşitlemede otomatik gönderilir. Sınırları değiştirmek için elle düzenlemeyi aç."
        ))
      }
      if custom {
        Section(label("High heart rate warning", "Yüksek nabız uyarısı")) {
          Toggle(label("Warning enabled", "Uyarı açık"), isOn: $zones.warning)
          Stepper(
            label("Threshold", "Eşik") + " · \(zones.threshold) bpm",
            value: $zones.threshold, in: 100...220
          ).disabled(!zones.warning)
        }
        Section(label("Workout zones", "Antrenman bölgeleri")) {
          ForEach(0..<6, id: \.self) { i in
            let title = i == 5 ? label("Maximum", "Maksimum") : Zones.names[i]
            Stepper(value: $zones.limits[i], in: 40...220) {
              VStack(alignment: .leading, spacing: 2) {
                Text(title)
                Text(zoneRange(i)).font(.caption).foregroundStyle(.secondary)
              }
            }
          }
          if !zones.valid {
            Text(label("Values must increase in order (40 ≤ Z1 < Z2 < Z3 < Z4 < Z5 < Max ≤ 220).",
                       "Değerler artan sırada olmalı (40 ≤ B1 < B2 < B3 < B4 < B5 < Maks ≤ 220)."))
              .font(.footnote).foregroundStyle(.red)
          }
        }
        Section {
          Button(label("Calculate from profile age", "Profil yaşına göre hesapla")) {
            zones = Zones.forAge(Zones.ageFromProfile(for: profileID) ?? 30)
          }
          Button(label("Send to band", "Bilekliğe gönder")) { confirm = true }
            .disabled(!band.canSync || !zones.valid)
            .confirmationDialog(
              label("Send heart rate zones to the band?", "Nabız bölgeleri bilekliğe gönderilsin mi?"),
              isPresented: $confirm, titleVisibility: .visible
            ) {
              Button(label("Send", "Gönder")) { band.applyZones(zones, custom: true) }
            }
        }
      } else {
        Section(label("Automatic zones", "Otomatik bölgeler")) {
          LabeledContent(
            label("High heart rate warning", "Yüksek nabız uyarısı"),
            value: "\(zones.threshold) bpm")
          ForEach(0..<6, id: \.self) { i in
            LabeledContent(
              i == 5 ? label("Maximum", "Maksimum") : Zones.names[i],
              value: zoneRange(i))
          }
        }
        Section {
          Button(label("Send to band now", "Şimdi bilekliğe gönder")) {
            band.applyZones(zones, custom: false)
          }.disabled(!band.canSync || !zones.valid)
        }
      }
    }
    .navigationTitle(label("Heart rate zones", "Nabız bölgeleri"))
    .task(id: profileID) {
      custom = Zones.isCustom(for: profileID)
      zones = Zones.effective(for: profileID)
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
        if let name = snapshot.face { LabeledContent(label("Watch face", "Kadran"), value: snapshot.faceTitle ?? name) }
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
        faceTitle: inventory.first { $0.current }?.displayName,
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
          try await band.sendZones(zones, using: job, id: band.preferenceID, custom: true)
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
