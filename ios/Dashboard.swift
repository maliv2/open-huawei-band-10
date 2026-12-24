import Charts
import CoreLocation
import SwiftUI

extension Metric {
  var title: String {
    switch self {
    case .emotion: return label("Emotions", "Duygular")
    case .resting: return label("Resting heart rate", "Dinlenme nabzı")
    case .sleepHeart: return label("Sleep heart rate", "Uykuda nabız")
    case .sleepOxygen: return label("Sleep SpO₂", "Uykuda SpO₂")
    case .latency: return label("Sleep latency · raw", "Uykuya dalma · ham")
    case .hrvMin: return label("HRV baseline min", "HRV referans alt sınırı")
    case .hrvMax: return label("HRV baseline max", "HRV referans üst sınırı")
    case .hrvChange: return label("HRV change · raw", "HRV değişimi · ham")
    case .steps: return label("Steps", "Adım")
    case .energy: return label("Active calories", "Aktif kalori")
    case .distance: return label("Distance", "Mesafe")
    case .pulse: return label("Heart rate", "Nabız")
    case .oxygen: return label("Blood oxygen", "Kan oksijeni")
    case .sleep, .stages: return label("Sleep", "Uyku")
    case .stress: return label("Stress", "Stres")
    case .score: return label("Sleep score", "Uyku puanı")
    case .hrv: return "HRV"
    case .breathing: return label("Breathing rate", "Solunum hızı")
    case .efficiency: return label("Sleep efficiency", "Uyku verimliliği")
    case .wakes: return label("Wake count", "Uyanma sayısı")
    case .workout: return label("Workouts", "Antrenmanlar")
    }
  }
  var color: Color {
    switch self {
    case .pulse: return .pink
    case .stress, .energy: return .orange
    case .sleep, .stages, .score: return .indigo
    case .steps, .distance: return .teal
    default: return .blue
    }
  }
  var icon: String {
    switch self {
    case .resting: return "heart.circle.fill"
    case .pulse: return "heart.fill"
    case .stress: return "waveform.path.ecg"
    case .energy: return "flame.fill"
    case .sleep, .stages: return "moon.stars.fill"
    case .steps: return "figure.walk"
    case .distance: return "map.fill"
    case .oxygen: return "drop.fill"
    case .workout: return "figure.run"
    default: return "chart.bar.fill"
    }
  }
  func display(_ n: Int) -> String {
    switch self {
    case .emotion:
      return [
        1: label("Unpleasant", "Olumsuz"), 2: label("Calm", "Sakin"),
        3: label("Pleasant", "Olumlu"),
      ][n] ?? "#\(n)"
    case .pulse, .resting, .sleepHeart: return "\(n) bpm"
    case .energy: return String(format: "%.1f kcal", Double(n) / 1000)
    case .distance: return String(format: "%.2f km", Double(n) / 1000)
    case .oxygen, .sleepOxygen, .efficiency: return "\(n)%"
    case .hrv, .hrvMin, .hrvMax: return "\(n) ms"
    case .sleep, .stages: return String(format: "%d:%02d", n / 3600, n / 60 % 60)
    default: return String(n)
    }
  }
  func subset(_ rows: [Sample]) -> [Sample] {
    rows.filter { $0.kind == self || (self == .sleep && $0.kind == .stages) }
  }
  func summary(_ rows: [Sample]) -> String {
    let data = subset(rows)
    guard let last = data.last else { return "—" }
    if self == .sleep {
      let seconds = Sample.asleep(data)
      return seconds == 0 ? "—" : display(seconds)
    }
    if self == .workout { return String(data.count) }
    let result = display(cumulative ? data.reduce(0) { $0 + $1.value } : last.value)
    return data.contains(where: { $0.estimated == true })
      ? label("Estimated ", "Tahmini ") + result : result
  }
}

struct BatteryIcon: View {
  let level: UInt8

  private var info: BatteryLevel { BatteryLevel(level) }

  private var fillColor: Color {
    switch info.tone {
    case .critical: return .red
    case .low: return .yellow
    case .normal: return .green
    }
  }

  var body: some View {
    HStack(spacing: 1.5) {
      ZStack(alignment: .leading) {
        RoundedRectangle(cornerRadius: 3.5, style: .continuous)
          .strokeBorder(lineWidth: 1.25)
          .opacity(0.65)
        let width = info.fillWidth(maxWidth: 21, minimum: 2)
        if width > 0 {
          RoundedRectangle(cornerRadius: 1.5, style: .continuous)
            .fill(fillColor)
            .frame(width: CGFloat(width), height: 9)
            .padding(.leading, 2.5)
        }
      }
      .frame(width: 26, height: 14)

      RoundedRectangle(cornerRadius: 1, style: .continuous)
        .frame(width: 2, height: 5)
        .opacity(0.65)
    }
    .accessibilityHidden(true)
  }
}

struct BatteryBadge: View {
  let level: UInt8

  var body: some View {
    HStack(spacing: 6) {
      BatteryIcon(level: level)
      Text("\(BatteryLevel(level).percent)%").monospacedDigit()
    }
    .accessibilityElement(children: .combine)
  }
}

struct SyncControls: View {
  @ObservedObject var band: DirectBand
  var body: some View {
    if band.context == .sync && band.working {
      ProgressView(band.progress)
    } else if !band.syncStatus.isEmpty {
      Text(band.syncStatus).font(.footnote).textSelection(.enabled)
    }
  }
}

struct Today: View {
  @ObservedObject var band: DirectBand
  @ObservedObject var archive: HealthArchive
  @Binding var selected: Int
  @State private var settings = false
  @AppStorage("goal") var goal = 10000
  var body: some View {
    TimelineView(.periodic(from: .now, by: 60)) { time in
      let rows = Sample.today(archive.displayRows.filter { !$0.imported }, day: time.date)
      ScrollView {
        VStack(alignment: .leading, spacing: 14) {
          Button {
            selected = 3
          } label: {
            HStack {
              Image(systemName: "applewatch").font(.title)
              VStack(alignment: .leading) {
                Text("Huawei Band 10").bold()
                Text(
                  band.confirmed
                    ? label("Connected", "Bağlı") : label("Band settings", "Bileklik ayarları")
                ).font(.caption)
              }
              Spacer()
              if let n = band.battery { BatteryBadge(level: n) }
              Image(systemName: "chevron.right")
            }
          }
          SyncControls(band: band)
          if band.confirmed && !band.needsSetup, let id = band.preferenceID,
            band.unsavedProfile?.id == id || !UserDefaults.standard.bool(forKey: "profileSent." + id) {
            NavigationLink {
              ProfileScreen(band: band)
            } label: {
              Label(label("Check your profile for calorie estimates", "Kalori hesabı için profilini kontrol et"),
                    systemImage: "person.crop.circle")
            }
          }
          if band.context == .measurement && !band.progress.isEmpty {
            VStack(alignment: .leading, spacing: 6) {
              if band.working {
                HStack {
                  ProgressView()
                  Text(band.progress)
                  Spacer()
                  Button(label("Stop", "Durdur")) { band.interrupt() }
                }
              } else {
                Text(band.progress).font(.headline)
              }

            }
          }
          if archive.error {
            Text(label("Archive unavailable", "Arşiv açılamadı")).foregroundStyle(.red)
          }
          if rows.isEmpty {
            Text(
              label(
                "Connect your band and sync to see today’s readings.",
                "Bugünün ölçümleri için bilekliği bağlayıp eşitle.")
            ).foregroundStyle(.secondary)
          }
          LazyVGrid(columns: [GridItem(.adaptive(minimum: 145))], spacing: 10) {
            ForEach(
              [
                Metric.pulse, .stress, .oxygen, .sleep, .steps, .energy, .distance, .resting,
              ], id: \.self
            ) { kind in
              let latest = Sample.latest(kind, rows: archive.displayRows, now: time.date)
              let previous = kind.subset(rows).isEmpty ? latest : nil
              Button {
                detail = kind
              } label: {
                VStack(alignment: .leading, spacing: 10) {
                  HStack(spacing: 6) {
                    if kind == .pulse || kind == .stress {
                      Color.clear.frame(width: 34, height: 24)
                    } else {
                      Image(systemName: kind.icon)
                    }
                    Text(kind.title)
                  }.foregroundStyle(kind.color).font(.subheadline)
                  Text(previous.map { kind.display($0.value) } ?? kind.summary(rows)).font(
                    .title2.bold()
                  ).minimumScaleFactor(0.65).lineLimit(1)
                  if let previous {
                    Text(
                      label("Last", "Son") + " · "
                        + previous.date.formatted(date: .abbreviated, time: .shortened)
                    )
                    .font(.caption2).foregroundStyle(.secondary)
                  } else if let latest {
                    Text(latest.date, style: .time).font(.caption2).foregroundStyle(.secondary)
                  }
                }.frame(maxWidth: .infinity, minHeight: 76, alignment: .leading)
                  .padding(12).background(
                    Color(uiColor: .secondarySystemGroupedBackground),
                    in: RoundedRectangle(cornerRadius: 16))
              }.buttonStyle(.plain)
                .overlay(alignment: .topLeading) {
                  if kind == .pulse || kind == .stress {
                    Button {
                      band.measure(stress: kind == .stress)
                    } label: {
                      Image(systemName: kind.icon).font(.title3.bold()).foregroundStyle(kind.color)
                        .frame(width: 34, height: 34).background(
                          kind.color.opacity(0.14), in: Circle()
                        )
                        .frame(width: 46, height: 46).contentShape(Rectangle())
                    }.padding(.leading, 6).buttonStyle(.plain).disabled(!band.canSync)
                      .accessibilityLabel(
                        kind == .pulse
                          ? label("Measure heart rate", "Nabız ölç")
                          : label("Estimate stress", "Stres ölç"))
                  }
                }
            }
          }
          Button {
            selected = 2
          } label: {
            HStack {
              Label(Metric.workout.title, systemImage: Metric.workout.icon).foregroundStyle(
                Metric.workout.color)
              Spacer()
              Text(Metric.workout.summary(rows)).bold()
              Image(systemName: "chevron.right").font(.caption).foregroundStyle(.secondary)
            }.padding().background(
              Color(uiColor: .secondarySystemGroupedBackground),
              in: RoundedRectangle(cornerRadius: 16))
          }.buttonStyle(.plain)
          let steps = rows.filter { $0.kind == .steps }.reduce(0) { $0 + $1.value }
          ProgressView(value: Double(min(goal, steps)), total: Double(goal)) {
            Text(label("Step goal", "Adım hedefi") + " · \(steps) / \(goal)")
          }.tint(.teal)
          SleepChart(rows: Metric.sleep.subset(rows), summaries: rows)
          if Metric.sleep.subset(rows).isEmpty {
            Text(
              label(
                "No recognized sleep stages. Sync your band for the nightly report.",
                "Tanınan uyku evresi yok. Gece raporu için bilekliği eşitle.")
            ).font(.footnote).foregroundStyle(.secondary)
          }
        }.padding()
      }.refreshable { await band.refresh() }.background(Color(uiColor: .systemGroupedBackground))
    }.navigationTitle(label("Today", "Bugün"))
      .toolbar {
        Button {
          settings = true
        } label: {
          Label(label("Settings", "Ayarlar"), systemImage: "gearshape")
        }
      }
      .sheet(isPresented: $settings) { Preferences() }
      .sheet(item: $detail) { metric in
        NavigationStack {
          let last = Sample.latest(metric, rows: archive.displayRows, now: Date())
          History(
            archive: archive, band: band, focus: metric, date: last?.date ?? Date(),
            imported: last?.imported ?? false)
        }
      }
  }
  @State private var detail: Metric?
}
extension Metric: Identifiable { var id: String { rawValue } }

struct Preferences: View {
  @AppStorage("language") var language = "system"
  @AppStorage("theme") var theme = "system"
  @AppStorage("goal") var goal = 10000
  @Environment(\.dismiss) var dismiss
  var body: some View {
    NavigationStack {
      Form {
        Picker(label("Language", "Dil"), selection: $language) {
          Text(label("System", "Sistem")).tag("system")
          Text("Türkçe").tag("tr")
          Text("English").tag("en")
        }
        Picker(label("Theme", "Tema"), selection: $theme) {
          Text(label("System", "Sistem")).tag("system")
          Text(label("Light", "Açık")).tag("light")
          Text(label("Dark", "Koyu")).tag("dark")
        }
        Stepper(
          label("Step goal", "Adım hedefi") + " · \(goal)", value: $goal, in: 500...50000, step: 500
        )
        LabeledContent(label("Automatic sync", "Otomatik eşitleme"),
                       value: label("Every 15 min", "15 dakikada bir"))
        RoutePreferences()
      }.navigationTitle(label("Settings", "Ayarlar")).toolbar {
        Button(label("Done", "Bitti")) { dismiss() }
      }
    }
  }
}

extension Sample {
  var stage: String {
    switch (kind, value) {
    case (.sleep, 6), (.stages, 1): return label("Light", "Hafif")
    case (.sleep, 7), (.stages, 3): return label("Deep", "Derin")
    case (.stages, 2): return "REM"
    case (.stages, 4): return label("Awake", "Uyanık")
    case (.stages, 5): return imported ? label("Asleep", "Uykuda") : label("Nap", "Şekerleme")
    default: return "#\(value)"
    }
  }
  var workoutIcon: String {
    switch value {
    case 1, 4: return "figure.run"
    case 2: return "figure.walk"
    case 3: return "figure.outdoor.cycle"
    case 5: return "figure.indoor.cycle"
    case 6: return "figure.pool.swim"
    case 7: return "figure.open.water.swim"
    case 11: return "figure.hiking"
    case 16: return "figure.mixed.cardio"
    case 20: return "figure.elliptical"
    case 21: return "figure.rower"
    default: return "figure.cooldown"
    }
  }
  var workoutColor: Color {
    switch value {
    case 1, 4: return .orange
    case 2, 11: return .teal
    case 3, 5: return .indigo
    case 6, 7, 21: return .blue
    default: return .purple
    }
  }
  var workoutName: String {
    [
      1: label("Outdoor run", "Açık alan koşusu"), 2: label("Walk", "Yürüyüş"),
      3: label("Cycling", "Bisiklet"),
      4: label("Treadmill", "Koşu bandı"), 5: label("Indoor cycling", "İç mekan bisikleti"),
      6: label("Pool swim", "Havuz yüzmesi"), 7: label("Open water", "Açık su"),
      11: label("Hike", "Doğa yürüyüşü"),
      16: label("Free training", "Serbest antrenman"), 20: label("Elliptical", "Eliptik"),
      21: label("Rowing", "Kürek"),
    ][value]
      ?? label("Workout", "Antrenman")
  }
}

struct SleepChart: View {
  let rows: [Sample]
  let summaries: [Sample]
  @State private var focus: Date?
  private var stages: [String] {
    [
      label("Awake", "Uyanık"), "REM", label("Light", "Hafif"), label("Deep", "Derin"),
      label("Nap", "Şekerleme"), label("Asleep", "Uykuda"),
    ].filter { stage in rows.contains { $0.stage == stage } }
  }
  var body: some View {
    if !rows.isEmpty {
      HStack {
        Text(label("Sleep stages", "Uyku evreleri")).font(.headline)
        Spacer()
        Button {
          var lines = [Metric.sleep.title + " · " + Metric.sleep.summary(rows)]
          for stage in Set(rows.map(\.stage)).sorted() {
            let total = rows.filter { $0.stage == stage }.reduce(0) { $0 + $1.end - $1.start }
            lines.append(stage + " · " + Metric.sleep.display(total))
          }
          UIPasteboard.general.setItems(
            [["public.utf8-plain-text": lines.joined(separator: "\n")]],
            options: [.localOnly: true, .expirationDate: Date().addingTimeInterval(60)])
        } label: {
          Label(label("Copy sleep summary", "Uyku özetini kopyala"), systemImage: "doc.on.doc")
            .labelStyle(.iconOnly)
        }
      }
      StageTimeline(rows: rows, stages: stages, focus: $focus)
      if let focus,
        let point = rows.first(where: {
          $0.date <= focus && Double($0.end) > focus.timeIntervalSince1970
        })
      {
        Text(
          point.stage + " · " + point.date.formatted(date: .omitted, time: .shortened) + " – "
            + Date(timeIntervalSince1970: Double(point.end)).formatted(
              date: .omitted, time: .shortened)
        ).font(.caption)
      }
      ForEach(stages, id: \.self) { stage in
        let seconds = rows.filter { $0.stage == stage }.reduce(0) { $0 + $1.end - $1.start }
        HStack {
          Circle().fill(StageTimeline.color(stage)).frame(width: 9, height: 9)
          LabeledContent(stage, value: Metric.sleep.display(seconds))
        }
      }
    }
    ForEach(Metric.overnight) {
      kind in
      if let sample = summaries.last(where: { $0.kind == kind }) {
        LabeledContent(kind.title, value: kind.display(sample.value))
      }
    }
  }
}

struct History: View {
  @ObservedObject var archive: HealthArchive
  @ObservedObject var band: DirectBand
  var focus: Metric?
  @State var date = Date()
  @State var imported = false

  var body: some View {
    let rows = Sample.daily(archive.displayRows.filter { $0.imported == imported }, day: date)
    let available = Set(rows.map { $0.kind == .stages ? Metric.sleep : $0.kind })
    let missing = Metric.healthOrder.filter { !available.contains($0) }
    ScrollViewReader { proxy in
      List {
        Section {
          SyncControls(band: band)
          DatePicker(label("Date", "Tarih"), selection: $date, in: ...Date(), displayedComponents: .date)
          if archive.displayRows.contains(where: { $0.imported }) {
            Toggle(label("Apple Health import", "Apple Sağlık kayıtları"), isOn: $imported)
          }
        }
        let summaries = Metric.summaries.filter { available.contains($0) }
        if !summaries.isEmpty {
          Section(label("Sleep and rest", "Uyku ve dinlenme")) {
            ForEach(summaries) { metric in
              NavigationLink {
                Trends(archive: archive, metric: metric, imported: imported, date: date)
              } label: {
                LabeledContent {
                  Text(metric.summary(rows)).font(.headline.monospacedDigit())
                } label: {
                  Label(metric.title, systemImage: metric.icon).foregroundStyle(metric.color)
                }
              }.id(metric)
            }
          }
        }
        ForEach(Metric.charts.filter { available.contains($0) }) { metric in
          Section {
            DailyMetric(metric: metric, rows: rows)
            NavigationLink(label("Trends", "Eğilimler")) {
              Trends(archive: archive, metric: metric, imported: imported, date: date)
            }.font(.subheadline)
          } header: {
            HStack {
              Label(metric.title, systemImage: metric.icon)
              Spacer()
              Text(metric.summary(rows)).monospacedDigit()
            }.font(.headline).foregroundStyle(metric.color).textCase(nil)
          }.id(metric)
        }
        if !missing.isEmpty {
          Section(label("No readings on this date", "Bu tarihte kayıt yok")) {
            ForEach(missing) { metric in
              NavigationLink {
                Trends(archive: archive, metric: metric, imported: imported, date: date)
              } label: {
                Label(metric.title, systemImage: metric.icon)
              }.foregroundStyle(.secondary).id(metric)
            }
          }
        }
      }.onAppear { if let focus { proxy.scrollTo(focus, anchor: .top) } }
        .refreshable { await band.refresh() }
        .navigationTitle(label("Health", "Sağlık"))
    }
  }
}

private struct DailyMetric: View {
  let metric: Metric
  let rows: [Sample]

  var body: some View {
    let data = metric.subset(rows)
    if metric == .sleep {
      SleepChart(rows: data, summaries: [])
    } else if metric.cumulative {
      Chart(data) { row in
        let value = Double(row.value) / (metric == .steps ? 1 : 1000)
        BarMark(x: .value("Time", row.date, unit: .hour), y: .value(metric.title, value))
          .foregroundStyle(metric.color.gradient).cornerRadius(3)
      }.frame(height: 155)
    } else if data.count > 1 {
      ReadingChart(rows: data, metric: metric)
      ReadingSummary(rows: data)
    } else if let last = data.last {
      LabeledContent(metric.display(last.value)) { Text(last.date, style: .time) }
    }
  }
}

private struct ReadingSummary: View {
  let rows: [Sample]
  var body: some View {
    let values = rows.map(\.value)
    LabeledContent(label("Min / Avg / Max", "En az / Ort. / En çok"),
      value: "\(values.min() ?? 0) / \(values.reduce(0,+)/max(1,values.count)) / \(values.max() ?? 0)")
      .font(.subheadline.monospacedDigit())
  }
}

struct WorkoutList: View {
  @ObservedObject var recorder: Recorder
  @ObservedObject var archive: HealthArchive
  @ObservedObject var band: DirectBand
  var body: some View {
    let workouts = archive.displayRows.filter { $0.kind == .workout }.reversed()
    if band.context == .sync && band.working {
      ProgressView(band.progress)
    } else if !band.syncStatus.isEmpty {
      Text(band.syncStatus).font(.caption).foregroundStyle(.secondary)
    }
    if recorder.running {
      Label(label("Recording route", "Rota kaydediliyor"), systemImage: "location.fill")
        .foregroundStyle(.teal)
    }
    if !recorder.error.isEmpty { Text(recorder.error).foregroundStyle(.red) }
    if workouts.isEmpty {
      VStack(spacing: 12) {
        Image(systemName: "figure.walk").font(.largeTitle).foregroundStyle(.teal)
        Text(label("No workouts yet", "Henüz antrenman yok")).font(.headline)
        Text(label("Finish a workout on your band, then pull down to sync.",
                   "Bileklikte antrenmanı bitirdikten sonra eşitlemek için aşağı çek."))
          .font(.subheadline).foregroundStyle(.secondary).multilineTextAlignment(.center)
      }.padding(.vertical, 32).frame(maxWidth: .infinity)
    }
    ForEach(workouts) { row in
      NavigationLink {
        WorkoutDetail(row: row, archive: archive, recorder: recorder, band: band)
      } label: {
        HStack(spacing: 14) {
          Image(systemName: row.workoutIcon).font(.title2.weight(.medium))
            .foregroundStyle(row.workoutColor).frame(width: 48, height: 48)
            .background(row.workoutColor.opacity(0.13), in: Circle())
          VStack(alignment: .leading, spacing: 5) {
            Text(row.workoutName).font(.headline)
            Text(row.date.formatted(date: .abbreviated, time: .shortened)
                 + (row.imported ? " · Apple Health" : ""))
              .font(.caption).foregroundStyle(.secondary)
            HStack {
              Label(Duration.seconds(row.workoutSeconds).formatted(.time(pattern: .hourMinuteSecond)),
                    systemImage: "timer")
              if let meters = row.details[7], meters > 0 {
                Text(Metric.distance.display(meters))
              }
            }.font(.subheadline.weight(.semibold)).monospacedDigit().foregroundStyle(row.workoutColor)
          }
        }.padding(.vertical, 6).accessibilityElement(children: .combine)
      }
    }
  }
}

struct WorkoutDetail: View {
  let row: Sample
  @ObservedObject var archive: HealthArchive
  @ObservedObject var recorder: Recorder
  @ObservedObject var band: DirectBand
  var body: some View {
    let d = row.details
    let seconds = row.workoutSeconds
    let readings = row.workoutReadings(archive.displayRows)
    List {
      Label(row.date.formatted(), systemImage: row.workoutIcon)
        .font(.headline).foregroundStyle(row.workoutColor)
      LabeledContent(
        label("Duration", "Süre"),
        value: Duration.seconds(seconds).formatted(.time(pattern: .hourMinuteSecond)))
      if let m = d[7], m > 0 {
        LabeledContent(Metric.distance.title, value: Metric.distance.display(m))
        let pace = seconds * 1000 / m
        LabeledContent(
          label("Pace", "Tempo"), value: String(format: "%d:%02d / km", pace / 60, pace % 60))
      }
      if let kcal = d[6] { LabeledContent(row.estimated == true ? label("Estimated workout calories", "Tahmini antrenman kalorisi") : label("Workout calories", "Antrenman kalorisi"), value: "\(kcal) kcal") }
      if let low = d[101], let high = d[102] {
        LabeledContent(Metric.pulse.title, value: "\(low)–\(high) bpm")
      }
      if let load = d[13] { LabeledContent(label("Load", "Yük"), value: String(load)) }
      if let recovery = d[17], recovery > 0 {
        LabeledContent(label("Recovery", "Toparlanma"), value: "\(recovery) " + label("min", "dk"))
        TimelineView(.periodic(from: .now, by: 60)) { timer in
          let finish = Date(timeIntervalSince1970: Double(row.workoutWindow.upperBound + recovery * 60))
          ProgressView(
            value: 1 - min(1, max(0, finish.timeIntervalSince(timer.date) / Double(recovery * 60))))
          Text(finish.formatted()).font(.caption)
        }
      }
      if !row.imported {
        WorkoutRoute(row: row, file: recorder.file, starts: recorder.starts, breaks: Set(recorder.breaks))
          .id(row.id)
      }
      WorkoutMetrics(
        row: row, readings: readings,
        saved: Zones.effective(for: band.preferenceID ?? UserDefaults.standard.string(forKey: "band")))
    }.navigationTitle(row.workoutName)
  }
}

enum BandShortcut: Hashable { case weather, faces, alarms }

struct OperationStatus: View {
  @ObservedObject var band: DirectBand
  let scope: OperationContext
  var body: some View {
    if band.context == scope && !band.progress.isEmpty {
      HStack(spacing: 8) {
        if band.working { ProgressView().controlSize(.small) }
        Text(band.progress).font(.footnote).textSelection(.enabled)
      }
    }
  }
}

private struct BandArtwork: View {
  private static let artwork: UIImage? = {
    if let path = Bundle.main.path(forResource: "BandDevice", ofType: "png"),
      let image = UIImage(contentsOfFile: path)
    {
      return image
    }
    return UIImage(named: "BandDevice")
  }()
  var body: some View {
    Group {
      if let art = Self.artwork {
        Image(uiImage: art).renderingMode(.original).resizable().scaledToFit()
      } else {
        Image(systemName: "applewatch").font(.system(size: 50)).foregroundStyle(.cyan)
      }
    }.frame(width: 78, height: 106).padding(.vertical, 5).padding(.horizontal, 7)
      .background(Color(red: 0.83, green: 0.93, blue: 1), in: RoundedRectangle(cornerRadius: 20))
      .accessibilityHidden(true)
  }
}
struct DeviceTools: View {
  @ObservedObject var band: DirectBand
  let recording: Bool
  @Binding var shortcuts: [BandShortcut]
  var body: some View {
    Section {
      NavigationLink {
        DirectSection(band: band, recording: recording)
          .navigationTitle(label("Connection", "Bağlantı"))
      } label: {
        HStack(spacing: 16) {
          BandArtwork()
          VStack(alignment: .leading, spacing: 8) {
            Text("Huawei Band 10").font(.title3.bold())
            HStack(spacing: 6) {
              Circle().fill(band.confirmed ? Color.green : .orange).frame(width: 8, height: 8)
              Text(
                band.confirmed
                  ? label("Connected", "Bağlı")
                  : band.busy ? label("Connecting…", "Bağlanıyor…") : label("Connect", "Bağlan")
              ).font(.subheadline)
            }
            if let n = band.battery {
              let tone = BatteryLevel(n).tone
              BatteryBadge(level: n).foregroundStyle(
                tone == .critical ? Color.red : (tone == .low ? .yellow : .green)
              ).font(.headline.monospacedDigit())
            }
          }
        }.padding(.vertical, 6)
      }
      if band.needsSetup || band.confirmPair || !band.devices.isEmpty {
        Text(
          label(
            "Open Connection above to finish setup.",
            "Kurulumu tamamlamak için üstteki bağlantı kartını açın.")
        ).font(.footnote)
      }
    }.listRowBackground(
      LinearGradient(
        colors: [Color.cyan.opacity(0.16), Color.indigo.opacity(0.1)], startPoint: .topLeading,
        endPoint: .bottomTrailing))
    Section {
      HStack(spacing: 10) {
        Button {
          shortcuts.append(.weather)
        } label: {
          tile(label("Weather", "Hava durumu"), "cloud.sun.fill", .cyan)
        }
        Button {
          shortcuts.append(.faces)
        } label: {
          tile(label("Watch faces", "Kadranlar"), "applewatch.watchface", .indigo)
        }
        Button {
          shortcuts.append(.alarms)
        } label: {
          tile(label("Alarms", "Alarmlar"), "alarm.fill", .orange)
        }
      }.buttonStyle(.plain).listRowInsets(EdgeInsets()).listRowBackground(Color.clear)
        .listRowSeparator(.hidden)
    }
    Section {
      Button {
        if band.locating { band.stopAlert() } else { band.findBand() }
      } label: {
        Label(
          band.locating
            ? label("Stop", "Durdur") : label("Find my band · 5 s", "Bilekliği bul · 5 sn"),
          systemImage: "dot.radiowaves.left.and.right")
      }.disabled(!band.canSync && !band.locating)
      if band.ringing {
        Button(label("Silence iPhone", "iPhone’u sustur")) { band.phoneAlert(false, notifyBand: true) }
      }
      OperationStatus(band: band, scope: .find)
      if band.working && band.context == .sync { ProgressView(band.progress) }
    }
    Section(label("Personalize", "Kişiselleştir")) {
      NavigationLink {
        DisplayScreen(band: band)
      } label: {
        item(label("Display and language", "Ekran ve dil"), "textformat.size", .blue)
      }
      NavigationLink {
        NotificationScreen(band: band)
      } label: {
        item(label("Notifications", "Bildirimler"), "bell.fill", .red)
      }
      NavigationLink {
        ProfileScreen(band: band)
      } label: {
        item(label("Profile and goals", "Profil ve hedefler"), "person.fill", .teal)
      }
      NavigationLink {
        ZonesScreen(band: band)
      } label: {
        item(label("Heart rate zones", "Nabız bölgeleri"), "heart.fill", .pink)
      }
    }
    settings(label("Health monitoring", "Sağlık takibi"), health: true)
    MonitorAlertsSection(band: band)
    settings(label("Daily use", "Günlük kullanım"), health: false)
    Section {
      Button {
        band.syncClock()
      } label: {
        Label(label("Sync clock", "Saati eşitle"), systemImage: "clock.arrow.circlepath")
      }.disabled(!band.canSync)
      OperationStatus(band: band, scope: .clock)
      NavigationLink {
        DeviceBackupView(band: band)
      } label: {
        item(label("Band backup", "Bileklik yedeği"), "externaldrive.fill", .gray)
      }
    }
  }
  private func item(_ title: String, _ icon: String, _ color: Color) -> some View {
    Label {
      Text(title)
    } icon: {
      Image(systemName: icon).font(.subheadline.bold()).foregroundStyle(.white)
        .frame(width: 28, height: 28).background(color, in: RoundedRectangle(cornerRadius: 8))
    }
  }
  private func tile(_ title: String, _ icon: String, _ color: Color) -> some View {
    VStack(spacing: 10) {
      Image(systemName: icon).font(.title2).symbolRenderingMode(.multicolor).foregroundStyle(color)
      Text(title).font(.caption.bold()).lineLimit(2).multilineTextAlignment(.center)
        .minimumScaleFactor(0.8)
    }.frame(maxWidth: .infinity, minHeight: 90).background(
      Color(uiColor: .secondarySystemGroupedBackground), in: RoundedRectangle(cornerRadius: 16))
  }
  private func settings(_ title: String, health: Bool) -> some View {
    Section {
      ForEach(
        BandSetting.all.filter { (["7/22", "7/23", "32/9", "7/36"].contains($0.id)) == health }
      ) { setting in
        SettingToggle(band: band, setting: setting)
      }
    } header: {
      Text(title)
    } footer: {
      if health {
        Text(
          label(
            "Switches show this phone’s last selection. A dash means it hasn’t been set here.",
            "Anahtarlar bu telefonun son seçimini gösterir. Çizgi, burada henüz seçim yapılmadığını belirtir."
          ))
      }
    }
  }
}

private struct MonitorAlertsSection: View {
  @ObservedObject var band: DirectBand

  var body: some View {
    Section {
      DisclosureGroup(label("Heart rate and SpO₂ alerts", "Nabız ve SpO₂ uyarıları")) {
        ForEach(MonitorAlert.allCases, id: \.rawValue) { alert in
          let selected = band.preferenceID.flatMap {
            UserDefaults.standard.object(forKey: "alert.\($0).\(alert.rawValue)") as? Int
          }
          let current = selected.flatMap { alert.choices.contains($0) ? $0 : nil } ?? alert.defaultValue
          Menu {
            ForEach(alert.choices, id: \.self) { value in
              Button {
                band.setMonitorAlert(alert, value: value)
              } label: {
                if value == current {
                  Label(alert.display(value), systemImage: "checkmark")
                } else {
                  Text(alert.display(value))
                }
              }
            }
          } label: {
            HStack {
              Text(alert.title).foregroundStyle(.primary)
              Spacer()
              Text(alert.selectionText(selected)).multilineTextAlignment(.trailing)
              Image(systemName: "chevron.up.chevron.down").font(.caption)
            }
          }.disabled(!band.canSync)
          if band.context.requestedValue(for: "alert.\(alert.rawValue)") != nil {
            Text(band.progress).font(.caption).foregroundStyle(.secondary)
          }
        }
        Text(label(
          "Defaults are shown for adults and haven’t been sent to the band. Enable automatic measurement above, then select a value to send it. This phone shows your last selection and can’t read back the band’s settings.",
          "Yetişkinler için gösterilen varsayılanlar bilekliğe gönderilmedi. Önce yukarıdan otomatik ölçümü aç, sonra göndermek istediğin değeri seç. Bu telefon son seçimini gösterir, bileklikteki ayarları okuyamaz."
        )).font(.footnote).foregroundStyle(.secondary)
      }
    }
  }
}

private struct SettingToggle: View {
  @ObservedObject var band: DirectBand
  let setting: BandSetting
  var body: some View {
    let key = "setting." + (band.preferenceID ?? "") + "." + setting.id
    let saved = UserDefaults.standard.object(forKey: key) as? Bool
    let requested = band.context.requestedValue(for: setting.id)
    let pending = band.working ? requested : nil
    VStack(alignment: .leading, spacing: 5) {
      HStack {
        if saved == nil && pending == nil {
          Menu {
            Button(label("Enable", "Aç")) { band.apply(setting, on: true) }
            Button(label("Disable", "Kapat")) { band.apply(setting, on: false) }
          } label: {
            Image(systemName: "minus.circle").foregroundStyle(.secondary).frame(
              width: 28, height: 32)
          }.buttonStyle(.borderless).accessibilityLabel(
            label("Choose initial state", "İlk durumu seç"))
        }
        Toggle(
          isOn: Binding(get: { pending ?? saved ?? false }, set: { band.apply(setting, on: $0) })
        ) {
          HStack {
            Text(setting.title)
            if pending != nil { ProgressView().controlSize(.small) }
          }
        }.toggleStyle(.switch)
      }.disabled(!band.canSync)
      if requested != nil && !band.working && !band.progress.isEmpty {
        Text(band.progress).font(.caption).foregroundStyle(.secondary)
      }
    }
  }
}

struct AlarmScreen: View {
  @ObservedObject var band: DirectBand
  @State private var editing: BandAlarm?
  var body: some View {
    List {
      Button(label("Read alarms", "Alarmları oku")) { band.changeAlarm() }
      OperationStatus(band: band, scope: .alarms)
      if let alarms = band.alarms {
        ForEach(alarms) { alarm in
          Button {
            editing = alarm
          } label: {
            Label(
              String(format: "%02d:%02d · %@", alarm.hour, alarm.minute, alarm.name),
              systemImage: alarm.enabled ? "alarm.fill" : "alarm")
          }
        }
        if alarms.count < 5 { Button(label("Add alarm", "Alarm ekle")) { editing = BandAlarm() } }
      }
    }.disabled(!band.canSync).navigationTitle(label("Alarms", "Alarmlar"))
      .task { await band.openInventory(.alarms) }
      .sheet(item: $editing) { alarm in AlarmEditor(band: band, alarm: alarm) }
  }
}

struct AlarmEditor: View {
  @ObservedObject var band: DirectBand
  @State var alarm: BandAlarm
  @State private var deleting = false
  @Environment(\.dismiss) var dismiss
  var body: some View {
    NavigationStack {
      Form {
        TextField(label("Name", "Ad"), text: $alarm.name)
        Toggle(label("Enabled", "Etkin"), isOn: $alarm.enabled)
        DatePicker(
          label("Time", "Saat"),
          selection: Binding(
            get: {
              Calendar.current.date(
                from: DateComponents(hour: Int(alarm.hour), minute: Int(alarm.minute))) ?? Date()
            },
            set: { date in
              alarm.hour = UInt8(Calendar.current.component(.hour, from: date))
              alarm.minute = UInt8(Calendar.current.component(.minute, from: date))
            }), displayedComponents: .hourAndMinute)
        Section(label("Repeat · none for once", "Tekrar · tek sefer için boş bırak")) {
          ForEach(0..<7, id: \.self) { i in
            let bit = UInt8(1 << i)
            Toggle(
              Calendar.current.weekdaySymbols[(i + 1) % 7],
              isOn: Binding(
                get: { alarm.days & bit != 0 },
                set: { on in
                  if on { alarm.days |= bit } else { alarm.days &= ~bit }
                }))
          }
        }
        Button(label("Save", "Kaydet")) {
          band.changeAlarm(alarm)
          dismiss()
        }
        .disabled(alarm.name.utf8.count > 24 || !band.canSync)
        if alarm.id != 0 {
          Button(label("Delete", "Sil"), role: .destructive) { deleting = true }
            .disabled(!band.canSync)
            .confirmationDialog(
              label("Delete alarm?", "Alarm silinsin mi?"), isPresented: $deleting
            ) {
              Button(label("Delete", "Sil"), role: .destructive) {
                band.changeAlarm(alarm, delete: true)
                dismiss()
              }
            }
        }
      }.navigationTitle("Alarm")
    }
  }
}

struct DisplayScreen: View {
  @ObservedObject var band: DirectBand
  @State private var language = "tr-TR"
  @State private var imperial = false
  @State private var date: UInt8 = 3
  @State private var hours = true
  var body: some View {
    Form {
      OperationStatus(band: band, scope: .display)
      Section(label("Band language", "Bileklik dili")) {
        Picker(label("Language", "Dil"), selection: $language) {
          ForEach(
            [
              "tr-TR", "en-GB", "de-DE", "fr-FR", "es-ES", "it-IT", "pt-PT", "ru-RU", "ar-SA",
              "zh-CN", "ja-JP",
            ], id: \.self
          ) { code in
            Text(Locale.current.localizedString(forIdentifier: code) ?? code).tag(code)
          }
        }
        Toggle(label("Imperial units", "İngiliz ölçü birimleri"), isOn: $imperial)
        Button(label("Apply language and units", "Dili ve birimleri uygula")) {
          band.writeSetting(12, 1, Wire.tlv(1, Bytes(language.utf8)) + [2, 1, imperial ? 1 : 0])
        }
      }
      Section {
        Picker(label("Date", "Tarih"), selection: $date) {
          Text("2026/12/15").tag(UInt8(1))
          Text("12/15/2026").tag(UInt8(2))
          Text("15/12/2026").tag(UInt8(3))
        }
        Toggle(label("24-hour clock", "24 saat"), isOn: $hours)
        Button(label("Apply date and time format", "Tarih ve saat biçimini uygula")) {
          band.writeSetting(1, 4, Wire.tlv(129, [2, 1, date, 3, 1, hours ? 2 : 1]))
        }
      }
      if band.wristSupported == true {
        Section {
          let key = "leftWrist." + (band.preferenceID ?? "")
          let left = UserDefaults.standard.object(forKey: key) as? Bool
          Picker(
            label("Wrist", "Takılan bilek"),
            selection: Binding<Int>(
              get: { left.map { $0 ? 1 : 0 } ?? -1 },
              set: { value in if value >= 0 { band.writeSetting(1, 26, [1, 1, UInt8(value)]) } })
          ) {
            if left == nil { Text(label("Choose", "Seç")).tag(-1) }
            Text(label("Left wrist", "Sol bilek")).tag(1)
            Text(label("Right wrist", "Sağ bilek")).tag(0)
          }
        } footer: {
          Text(
            label(
              "Wrist selection tells the band which arm you wear it on. The current setting cannot be read back.",
              "Bu seçim bilekliğe hangi kolunuza taktığınızı bildirir. Mevcut ayar bileklikten okunamıyor."
            ))
        }
      }
    }.disabled(!band.canSync).navigationTitle(label("Display and language", "Ekran ve dil"))
  }
}

struct NotificationScreen: View {
  @ObservedObject var band: DirectBand
  @State private var title = ""
  @State private var message = ""
  var body: some View {
    Form {
      Section {
        SettingToggle(band: band, setting: .notifications)
      } footer: {
        Text(label("This controls the band’s notification switch. App filters are unchanged.",
                   "Bu anahtar bileklik bildirimlerini yönetir. Uygulama filtreleri değişmez."))
      }
      TextField(label("Title", "Başlık"), text: $title)
      TextField(label("Message", "Mesaj"), text: $message, axis: .vertical)
      Button(label("Send to band", "Bilekliğe gönder")) {
        band.writeSetting(
          2, 1, PhoneNotification.payload(title, message, id: .random(in: 1...65535)))
      }.disabled(
        !band.canSync || title.isEmpty && message.isEmpty || title.utf8.count > 64
          || message.utf8.count > 256)
      OperationStatus(band: band, scope: .notification)
      Text(
        label(
          "System notifications depend on iOS Bluetooth sharing and band support.",
          "Sistem bildirimleri iOS Bluetooth paylaşımına ve bileklik desteğine bağlıdır.")
      ).font(.footnote)
    }.navigationTitle(label("Notifications", "Bildirimler"))
  }
}

struct WeatherScreen: View {
  @FocusState private var typing: Bool
  @ObservedObject var band: DirectBand
  @State private var query = ""
  @State private var cities = [City]()
  @State private var busy = false
  @State private var error = ""
  @AppStorage("weather") private var saved = Data()
  @AppStorage("nearbyWeather") private var nearby = Data()
  @AppStorage("fixedWeather") private var fixed = false
  private var forecast: SavedWeather? {
    guard let item = try? JSONDecoder().decode(SavedWeather.self, from: fixed ? saved : nearby),
          item.forecast.valid, !fixed || SavedWeather.chosen?.matches(item.city) == true
    else { return nil }
    return item
  }
  var body: some View {
    Form {
      Section {
        Toggle(label("Weather reports", "Hava raporları"), isOn: Binding(
          get: { band.weatherReports }, set: { band.setWeatherReports($0) }))
        if !band.weatherReports {
          Text(label("Automatic weather updates and location checks for weather are off.",
                     "Otomatik hava güncellemeleri ve hava için konum sorguları kapalı."))
            .font(.footnote).foregroundStyle(.secondary)
        }
        OperationStatus(band: band, scope: .weather)
      }
      if band.weatherReports { weatherContent }
    }.navigationTitle(label("Weather", "Hava durumu"))
      .task {
        if band.weatherReports && !band.weatherBusy
          && (forecast?.fresh != true || forecast?.forecast.hourly.uv_index == nil) {
          band.refreshWeather(send: band.confirmed)
        }
      }
      .scrollDismissesKeyboard(.immediately)
      .toolbar {
        ToolbarItemGroup(placement: .keyboard) {
          Spacer()
          Button(label("Done", "Bitti")) { typing = false }
        }
      }
  }

  @ViewBuilder private var weatherContent: some View {
    Section {
      Picker(label("Weather location", "Hava durumu konumu"), selection: $fixed) {
        Text(label("Automatic", "Otomatik")).tag(false)
        Text(label("Fixed city", "Sabit şehir")).tag(true)
      }.pickerStyle(.segmented)
        .onChange(of: fixed) { _ in
          typing = false
          error = ""
          band.refreshWeather(send: band.confirmed)
        }
      if fixed {
        if let city = SavedWeather.chosen, forecast == nil { Text(city.title) }
        TextField(label("City", "Şehir"), text: $query)
          .focused($typing).submitLabel(.search)
          .onSubmit { search() }
        Button(label("Search", "Ara")) { search() }.disabled(query.count < 2 || busy)
        ForEach(cities) { city in
          Button(city.title) {
            typing = false
            query = ""
            cities = []
            band.refreshWeather(city, send: band.confirmed)
          }.disabled(busy)
        }
      }
      if !fixed || SavedWeather.chosen != nil {
        Button {
          typing = false
          band.refreshWeather(send: true)
        } label: {
          Label(label("Refresh", "Yenile"), systemImage: "arrow.clockwise")
        }.disabled(busy || band.weatherBusy)
      }
      if busy || band.weatherBusy { ProgressView() }
      if !error.isEmpty { Text(error) }
      if !band.weatherNote.isEmpty { Text(band.weatherNote).font(.footnote) }
    } footer: {
      Text(fixed
        ? label("Open-Meteo receives your search and city coordinates.",
                "Aramanız ve seçilen şehrin koordinatları Open-Meteo’ya gönderilir.")
        : label("Apple resolves the place name. Open-Meteo receives approximate coordinates when connected and every 15 minutes. No route is recorded for weather.",
                "Yer adını Apple belirler. Bağlanınca ve 15 dakikada bir yaklaşık konumunuz Open-Meteo’ya gönderilir. Hava durumu için rota kaydedilmez."))
    }
    if let item = forecast {
      let f = item.forecast
      Section(item.city.title) {
        Text("\(f.current.temperature_2m,specifier:"%.1f") °C").font(.largeTitle)
        Text(Date(timeIntervalSince1970: Double(f.current.time)).formatted()).font(.caption)
        if let uv = f.uv { LabeledContent(label("UV index", "UV indeksi"), value: String(uv)) }
        if !band.weatherPacketDetails.isEmpty {
          DisclosureGroup(label("Band forecast details", "Bileklik tahmin ayrıntıları")) {
            Text(band.weatherPacketDetails).font(.caption.monospaced()).textSelection(.enabled)
            Text(label(
              "1A+1B+1E counts days with moonrise, moonset and phase in the last forecast sent.",
              "1A+1B+1E son tahminde ay doğuşu, batışı ve evresi birlikte gönderilen günleri sayar."
            )).font(.footnote)
          }
        }
        WeatherDetails(item: item)
      }
      ForEach(f.daily.time.indices, id: \.self) { i in
        LabeledContent(
          Date(timeIntervalSince1970: Double(f.daily.time[i]) + 43200).formatted(
            date: .abbreviated, time: .omitted),
          value: String(
            format: "%.0f° / %.0f°", f.daily.temperature_2m_min[i], f.daily.temperature_2m_max[i])
        )
      }
      Link("Open-Meteo", destination: URL(string: "https://open-meteo.com/")!)
    }
  }
  func search() {
    typing = false
    let name = query.trimmingCharacters(in: .whitespacesAndNewlines)
    guard name.count >= 2, !busy else { return }
    busy = true
    cities = []
    error = ""
    Task {
      defer { busy = false }
      do {
        cities = try await WeatherAPI.search(name)
        if cities.isEmpty { error = label("No results", "Sonuç yok") }
      } catch { self.error = label("Weather unavailable", "Hava durumu alınamadı") }
    }
  }
}

private struct MoonAndTides: View {
  let item: SavedWeather
  @State private var marine: MarineReport?
  @State private var loading = true
  @State private var retry = 0

  private var offset: Int { item.forecast.utc_offset_seconds ?? 0 }

  private func timeText(_ time: Int) -> String {
    let formatter = DateFormatter()
    formatter.timeZone = TimeZone(secondsFromGMT: offset)
    formatter.dateFormat = "dd.MM HH:mm"
    return formatter.string(from: Date(timeIntervalSince1970: Double(time)))
  }

  private func kind(_ turn: MarineReport.Turn) -> String {
    turn.high ? label("High", "Yüksek") : label("Low", "Alçak")
  }

  private func phaseName(_ time: Int) -> String {
    let phases = [
      label("New moon", "Yeni ay"), label("Waxing crescent", "Büyüyen hilal"),
      label("First quarter", "İlk dördün"), label("Waxing gibbous", "Büyüyen şişkin ay"),
      label("Full moon", "Dolunay"), label("Waning gibbous", "Küçülen şişkin ay"),
      label("Last quarter", "Son dördün"), label("Waning crescent", "Küçülen hilal"),
    ]
    return phases[Int(Lunar.phase(time)) - 1]
  }

  var body: some View {
    let now = Int(item.forecast.current.time)
    let moon = Lunar.details(now, offset: offset)
    let turns = marine?.turns(near: item.city, after: Int(Date().timeIntervalSince1970)) ?? []
    VStack(alignment: .leading, spacing: 10) {
      LabeledContent(label("Moon phase", "Ay evresi"), value: phaseName(now))
      LabeledContent(label("Illumination", "Ay ışığı"), value: "\(moon.illumination)%")
      LabeledContent(label("Lunar cycle day", "Ay döngüsü günü"), value: String(moon.day))
      Divider()
      Text(label("Tides", "Gelgit")).font(.subheadline.bold())
      if loading {
        ProgressView(label("Checking tides…", "Gelgit kontrol ediliyor…"))
      } else if marine == nil {
        Text(label("Marine data could not be downloaded.", "Deniz verisi indirilemedi."))
        Button(label("Retry tide forecast", "Gelgit tahminini yeniden dene")) { retry += 1 }
          .buttonStyle(.borderless)
      } else if turns.isEmpty {
        Text(label(
          "No usable sea level changes within 20 km. Try a coastal city.",
          "20 km içinde kullanılabilir deniz seviyesi değişimi yok. Kıyıdaki bir şehri deneyebilirsin."
        )).font(.footnote).foregroundStyle(.secondary)
      } else {
        Text(label("Sea level · Next 24 hours, local time", "Deniz seviyesi · 24 saat, yerel saat"))
          .font(.footnote).foregroundStyle(.secondary)
        ForEach(turns, id: \.time) { turn in
          LabeledContent(kind(turn) + " · " + timeText(turn.time),
                         value: String(format: "%+.2f m", turn.metres))
        }
      }
      Text(label(
        "Approximate values. Open-Meteo Marine uses the weather location. Hourly sea level includes tides and weather effects relative to global mean sea level. Not for navigation.",
        "Yaklaşık değerlerdir. Open-Meteo Marine hava konumunu kullanır. Saatlik deniz seviyesi küresel ortalamaya göredir ve gelgitle hava etkilerini içerir. Seyir için kullanma."
      )).font(.footnote).foregroundStyle(.secondary)
    }.task(id: retry) {
      loading = true
      let result = try? await WeatherAPI.marine(item.city)
      guard !Task.isCancelled else { return }
      marine = result
      loading = false
    }
  }
}

private struct WeatherDetails: View {
  let item: SavedWeather
  @State private var expanded = true
  private func clock(_ time: UInt32?) -> String {
    guard let time, time > 0 else { return "—" }
    let formatter = DateFormatter()
    formatter.timeZone = TimeZone(
      secondsFromGMT: item.forecast.utc_offset_seconds ?? TimeZone.current.secondsFromGMT())
    formatter.dateFormat = "HH:mm"
    return formatter.string(from: Date(timeIntervalSince1970: Double(time)))
  }
  var body: some View {
    let f = item.forecast
    DisclosureGroup(label("Weather details", "Hava durumu ayrıntıları"), isExpanded: $expanded) {
      if let t = f.current.apparent_temperature {
        LabeledContent(label("Feels like", "Hissedilen"), value: String(format: "%.1f °C", t))
      }
      if let n = f.current.relative_humidity_2m {
        LabeledContent(label("Humidity", "Nem"), value: String(format: "%.0f%%", n))
      }
      if let w = f.current.wind_speed_10m {
        LabeledContent(label("Wind", "Rüzgâr"), value: String(format: "%.1f km/h", w))
      }
      if let a = f.air?.european_aqi {
        LabeledContent(
          label("Air quality index", "Hava kalitesi indeksi"), value: String(format: "%.0f", a))
      }
      if let t = f.daily.time.first {
        let (rise, set) = Lunar.events(Int(t), item.city)
        LabeledContent(
          label("Sunrise / sunset", "Güneş doğuş / batış"),
          value: clock(f.daily.sunrise?.first ?? nil) + " / " + clock(f.daily.sunset?.first ?? nil))
        LabeledContent(
          label("Moonrise / moonset", "Ay doğuş / batış"), value: clock(rise) + " / " + clock(set))
      }
      MoonAndTides(item: item)
        .id([item.city.latitude, item.city.longitude, Double(f.current.time)])
    }.font(.subheadline)
  }
}

struct ProfileScreen: View {
  @ObservedObject var band: DirectBand
  @AppStorage("goal") var goal = 10000
  @State private var profile = BandProfile()
  @State private var storageError = false
  private var profileID: String? {
    band.preferenceID ?? UserDefaults.standard.string(forKey: "band")
  }
  @State private var confirm = false
  var body: some View {
    Form {
      OperationStatus(band: band, scope: .profile)
      Section {
        Stepper(
          label("Step goal", "Adım hedefi") + " · \(goal)", value: $goal, in: 500...50000, step: 500
        )
        Button(label("Send goal", "Hedefi gönder")) {
          let field: Bytes = [3, 1, 1, 4, 1, 0] + Wire.tlv(5, Wire.big(UInt32(goal)))
          band.writeSetting(7, 1, Wire.tlv(129, Wire.tlv(130, field)))
        }.disabled(!band.canSync)
      }
      Section {
        Stepper("\(profile.height) cm", value: $profile.height, in: 80...240)
        Stepper("\(profile.weight) kg", value: $profile.weight, in: 20...250)
        DatePicker(
          label("Birth date", "Doğum tarihi"), selection: $profile.birth, in: ...Date(),
          displayedComponents: .date)
        Picker(label("Gender", "Cinsiyet"), selection: $profile.gender) {
          Text(label("Omit", "Gönderme")).tag(UInt8(0))
          Text(label("Male", "Erkek")).tag(UInt8(1))
          Text(label("Female", "Kadın")).tag(UInt8(2))
        }
        Button(label("Send profile", "Profili gönder")) { confirm = true }
          .disabled(!band.canSync || (try? profile.packet()) == nil)
          .confirmationDialog(
            label("Send these details to the band?", "Bu bilgiler bilekliğe gönderilsin mi?"),
            isPresented: $confirm, titleVisibility: .visible
          ) {
            Button(label("Send", "Gönder")) {
              guard let id = band.preferenceID,
                let data = try? profile.packet(capabilities: band.deviceCapabilities) else { return }
              do {
                try band.saveProfile(profile, for: id)
                storageError = false
                UserDefaults.standard.removeObject(forKey: "profileSent." + id)
                band.writeSetting(7, 2, data)
              } catch { storageError = true }
            }
          }
      } footer: {
        if storageError {
          Text(label("Could not access the saved profile.", "Kayıtlı profile erişilemedi."))
            .foregroundStyle(.red)
        } else {
          Text(label("Saved in this iPhone’s Keychain for this band.",
                     "Bu bilekliğe ait bilgiler iPhone’un Anahtar Zinciri’nde saklanır."))
        }
      }
    }.navigationTitle(label("Profile and goals", "Profil ve hedefler"))
      .task(id: profileID) {
        profile = BandProfile()
        storageError = false
        guard let id = profileID else { return }
        if let pending = band.unsavedProfile, pending.id == id {
          profile = pending.value
          storageError = true
          return
        }
        do {
          profile = try BandProfile.loadPreferred(
            for: id, fallbackID: UserDefaults.standard.string(forKey: "band")) ?? BandProfile()
        }
        catch { storageError = true }
      }
  }
}

struct Trends: View {
  @ObservedObject var archive: HealthArchive
  let metric: Metric
  let imported: Bool
  @State var date: Date
  @State private var days = 7
  @State private var points = [Sample]()
  var body: some View {
    List {
      DatePicker(
        label("Through", "Bitiş"), selection: $date, in: ...Date(), displayedComponents: .date)
      Picker(label("Days", "Gün"), selection: $days) {
        ForEach([7, 30, 90], id: \.self) { n in Text("\(n) " + label("days", "gün")).tag(n) }
      }.pickerStyle(.segmented)
      if points.isEmpty {
        Text(label("No reading", "Kayıt yok"))
      } else {
        Chart(points) { point in
          let scale =
            metric == .sleep ? 3600.0 : [Metric.energy, .distance].contains(metric) ? 1000.0 : 1.0
          BarMark(
            x: .value("Day", point.date, unit: .day),
            y: .value(metric.title, Double(point.value) / scale)
          )
          .foregroundStyle(metric.color)
        }.frame(height: 230)
        Text(
          metric.cumulative || metric == .sleep
            ? label("Daily totals", "Günlük toplamlar")
            : label("Daily averages", "Günlük ortalamalar"))
        ForEach(points.reversed()) { point in
          LabeledContent(
            point.date.formatted(date: .abbreviated, time: .omitted),
            value: (point.estimated == true ? label("Estimated ", "Tahmini ") : "") + metric.display(point.value))
        }
      }
    }.navigationTitle(metric.title)
      .task(id: "\(days)/\(date.timeIntervalSince1970)/\(archive.displayRows.count)/\(archive.displayRows.first(where: { $0.estimated == true })?.start ?? 0)") {
        let all = archive.displayRows
        let span = days
        let last = date
        let kind = metric
        let source = imported
        let result = await Task.detached {
          let cal = Calendar.current
          let rows = kind.subset(all.filter { $0.imported == source })
          var output = [Sample]()
          for delta in (1 - span)...0 {
            guard let stamp = cal.date(byAdding: .day, value: delta, to: cal.startOfDay(for: last))
            else { continue }
            let records = Sample.daily(rows, day: stamp)
            if records.isEmpty { continue }
            let sum = records.reduce(0) { $0 + $1.value }
            let value =
              kind == .sleep
              ? Sample.asleep(records)
              : (kind.cumulative ? sum : Int((Double(sum) / Double(records.count)).rounded()))
            let start = Int(stamp.timeIntervalSince1970)
            output.append(Sample(kind: kind, start: start, end: start, value: value, estimated: records.contains { $0.estimated == true }))
          }
          return output
        }.value
        if !Task.isCancelled { points = result }
      }
  }
}

struct WorkoutMetrics: View {
  let row: Sample
  let readings: [Sample]
  let saved: Zones?
  var body: some View {
    let pulse = Sample.minutes(readings, kind: .pulse)
    let limits = (saved ?? Zones()).limits
    let seconds = Sample.zoneTimes(pulse, workout: row, limits: limits)
    if !pulse.isEmpty {
      Section(label("Heart rate zones", "Nabız bölgeleri")) {
        if saved == nil {
          Text(label("Default thresholds", "Varsayılan eşikler")).font(.caption)
        } else {
          Text(label("Last sent to band", "Bilekliğe son gönderilen eşikler")).font(.caption)
        }
        ForEach((0..<5).reversed(), id: \.self) { i in
          let range = i == 4 ? "≥ \(limits[i])" : "\(limits[i])–\(limits[i+1]-1)"
          ProgressView(value: Double(seconds[i]), total: Double(max(1, row.workoutWindow.count))) {
            HStack {
              Text(Zones.names[i]).fontWeight(.medium)
              Text(range + " bpm").font(.caption).foregroundStyle(.secondary)
              Spacer()
              Text(String(format: "%02d:%02d", seconds[i] / 60, seconds[i] % 60)).monospacedDigit()
            }
          }.tint([Color.blue, .teal, .yellow, .orange, .pink][i])
        }
      }
    }
    ForEach([Metric.pulse, .oxygen, .steps, .distance, .energy, .stress]) { metric in
      let values = metric == .pulse ? pulse : Sample.minutes(readings, kind: metric)
      if !values.isEmpty {
        Section {
          ReadingChart(rows: values, metric: metric, gap: 120)
          if metric.cumulative {
            LabeledContent(label("Total", "Toplam"), value: metric.summary(readings))
          } else {
            ReadingSummary(rows: values)
          }
        } header: {
          Label(metric.title + (metric.cumulative ? label(" per minute", " · Dakikalık") : ""),
                systemImage: metric.icon).foregroundStyle(metric.color).textCase(nil).font(.headline)
        }
      }
    }
  }
}

private struct WorkoutRoute: View {
  let row: Sample
  let file: URL
  let starts: [Int]
  let breaks: Set<Int>
  @State private var track: WorkoutTrack?
  @State private var route = [CLLocation]()

  var body: some View {
    Group {
      if track == nil {
        ProgressView(label("Loading route", "Rota yükleniyor"))
      } else if let track, track.seconds > 0 {
        Section {
          RoutePreview(points: route, breaks: track.gaps)
            .padding(8).background(Color.teal.opacity(0.06), in: RoundedRectangle(cornerRadius: 16))
          LabeledContent(label("GPS distance", "GPS mesafesi"),
                         value: String(format: "%.2f km", track.meters / 1000))
          LabeledContent(label("Recorded time", "Kayıt süresi"),
                         value: Duration.seconds(track.seconds).formatted(.time(pattern: .hourMinuteSecond)))
          LabeledContent(label("GPS points", "GPS noktaları"), value: String(route.count))
          LabeledContent(label("Average speed", "Ortalama hız"),
                         value: String(format: "%.1f ", track.meters * 3.6 / Double(track.seconds))
                           + label("km/h", "km/sa"))
          Chart(track.speeds) { speed in
            BarMark(x: .value("Time", Date(timeIntervalSince1970: Double(speed.id)), unit: .minute),
                    y: .value("km/h", speed.kmh))
              .foregroundStyle(Color.teal.gradient).cornerRadius(2)
          }.frame(height: 140)
        } header: {
          Label(label("Route and speed", "Rota ve hız"), systemImage: "map.fill")
            .font(.headline).textCase(nil).foregroundStyle(.teal)
        }
      }
    }.task(id: row.workoutWindow) {
      guard track == nil else { return }
      let window = row.workoutWindow
      let url = file
      let sessions = starts
      let cuts = breaks
      let result = await Task.detached {
        let data = (try? Data(contentsOf: url, options: .mappedIfSafe)) ?? Data()
        func location(_ point: WorkoutTrack.Fix) -> CLLocation {
          CLLocation(coordinate: CLLocationCoordinate2D(latitude: point.latitude, longitude: point.longitude),
                     altitude: 0, horizontalAccuracy: -1, verticalAccuracy: -1,
                     timestamp: Date(timeIntervalSince1970: Double(point.time)))
        }
        let track = WorkoutTrack(data: data, starts: sessions, breaks: cuts, window: window) {
          location($0).distance(from: location($1))
        }
        return (track, track.fixes.map(location))
      }.value
      guard !Task.isCancelled else { return }
      (track, route) = result
    }
  }
}

private struct StageTimeline: View {
  let rows: [Sample]
  let stages: [String]
  @Binding var focus: Date?
  static func color(_ stage: String) -> Color {
    if stage == label("Awake", "Uyanık") { return .orange }
    if stage == "REM" { return .cyan }
    if stage == label("Deep", "Derin") { return .indigo }
    if stage == label("Light", "Hafif") { return .blue }
    return .teal
  }
  var body: some View {
    if let first = rows.first, let last = rows.last {
      let span = max(1, last.end - first.start)
      VStack(spacing: 8) {
        Canvas { ctx, size in
          let lane = size.height / CGFloat(max(1, stages.count))
          func x(_ time: Int) -> CGFloat {
            size.width * CGFloat(time - first.start) / CGFloat(span)
          }
          func y(_ row: Sample) -> CGFloat {
            lane * (CGFloat(stages.firstIndex(of: row.stage) ?? 0) + 0.5)
          }
          for (index, stage) in stages.enumerated() {
            let rect = CGRect(
              x: 0, y: CGFloat(index) * lane + 2, width: size.width, height: lane - 4)
            ctx.fill(
              Path(roundedRect: rect, cornerRadius: 5),
              with: .color(Self.color(stage).opacity(0.08)))
          }
          for (a, b) in zip(rows, rows.dropFirst()) where a.end == b.start {
            var path = Path()
            path.move(to: CGPoint(x: x(a.end), y: y(a)))
            path.addLine(to: CGPoint(x: x(b.start), y: y(b)))
            ctx.stroke(path, with: .color(.secondary.opacity(0.55)), lineWidth: 1.5)
          }
          for row in rows {
            let width = max(1, x(row.end) - x(row.start))
            let rect = CGRect(x: x(row.start), y: y(row) - 10, width: width, height: 20)
            ctx.fill(
              Path(roundedRect: rect, cornerRadius: min(4, width / 2)),
              with: .color(Self.color(row.stage)))
          }
          if let focus {
            let offset = x(Int(focus.timeIntervalSince1970))
            ctx.fill(
              Path(CGRect(x: offset, y: 0, width: 1, height: size.height)), with: .color(.primary))
          }
        }.frame(height: CGFloat(stages.count) * 34)
          .overlay {
            GeometryReader { geo in
              Color.clear.contentShape(Rectangle()).simultaneousGesture(
                SpatialTapGesture().onEnded { touch in
                  let part = min(1, max(0, touch.location.x / max(1, geo.size.width)))
                  focus = first.date.addingTimeInterval(Double(span - 1) * Double(part))
                })
            }
          }
        HStack {
          Text(first.date, style: .time)
          Spacer()
          Text(first.date.addingTimeInterval(Double(span) / 2), style: .time)
          Spacer()
          Text(first.date.addingTimeInterval(Double(span)), style: .time)
        }.font(.caption.monospacedDigit()).foregroundStyle(.secondary)
      }.onChange(of: first.start) { _ in focus = nil }
    }
  }
}

private struct ReadingChart: View {
  let rows: [Sample]
  let metric: Metric
  var gap = 900
  @State private var selected: Sample?
  private struct Point: Identifiable {
    let row: Sample
    let segment: Int
    let isolated: Bool
    var id: String { row.id }
  }
  private var points: [Point] {
    var segment = 0
    return rows.indices.map { i in
      let left = i == 0 || rows[i].start - rows[i - 1].start > gap
      let right = i + 1 == rows.count || rows[i + 1].start - rows[i].start > gap
      if left { segment += 1 }
      return Point(row: rows[i], segment: segment, isolated: left && right)
    }
  }
  var body: some View {
    let scale = metric == .energy || metric == .distance ? 1000.0 : 1.0
    let values = rows.map(\.value)
    let lo = values.min() ?? 0
    let hi = values.max() ?? 1
    let padding = max(3, (hi - lo) / 10)
    let lower = max(0, lo - padding)
    VStack(alignment: .leading, spacing: 8) {
      if let point = selected ?? rows.last {
        HStack {
          Text(metric.display(point.value)).font(.headline).foregroundStyle(metric.color)
          Spacer()
          Text(point.date, style: .time).foregroundStyle(.secondary)
        }.monospacedDigit()
      }
      Chart {
        ForEach(points) { p in
          let x = PlottableValue.value("Time", p.row.date)
          let y = PlottableValue.value(metric.title, Double(p.row.value) / scale)
          if p.isolated {
            PointMark(x: x, y: y).symbolSize(12).foregroundStyle(metric.color)
          } else {
            LineMark(x: x, y: y, series: .value("Segment", p.segment))
              .lineStyle(StrokeStyle(lineWidth: 1.6, lineCap: .round, lineJoin: .round))
              .foregroundStyle(metric.color)
          }
        }
        if let selected {
          RuleMark(x: .value("Time", selected.date)).foregroundStyle(.secondary.opacity(0.5))
          PointMark(x: .value("Time", selected.date), y: .value(metric.title, Double(selected.value) / scale))
            .symbolSize(50).foregroundStyle(metric.color)
        }
      }.chartYScale(domain: (Double(lower) / scale)...(Double(hi + padding) / scale))
        .chartXAxis {
          AxisMarks(values: .automatic(desiredCount: 4)) { _ in
            AxisValueLabel(format: .dateTime.hour().minute())
          }
        }
        .chartYAxis { AxisMarks(position: .leading, values: .automatic(desiredCount: 4)) }
        .frame(height: 175)
        .chartOverlay { proxy in
          GeometryReader { geo in
            Color.clear.contentShape(Rectangle()).simultaneousGesture(
              SpatialTapGesture().onEnded { touch in
                if let date = proxy.value(
                  atX: touch.location.x - geo[proxy.plotAreaFrame].minX, as: Date.self)
                {
                  selected = rows.min {
                    abs($0.date.timeIntervalSince(date)) < abs($1.date.timeIntervalSince(date))
                  }
                }
              })
          }
        }
    }.onChange(of: rows.first?.id) { _ in selected = nil }
  }
}
