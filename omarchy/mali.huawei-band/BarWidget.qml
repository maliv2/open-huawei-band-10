import QtQuick
import Quickshell
import qs.Commons
import qs.Commons as Commons
import qs.Ui
import "Model.js" as Model

BarWidget {
  id: root
  moduleName: "mali.huawei-band"
  readonly property string executable: Quickshell.env("HOME") + "/.local/bin/huawei-band-linux"
  readonly property int slotSize: Math.max(barSize, Style.space(31))
  implicitWidth: vertical ? barSize : slotSize * 6
  implicitHeight: vertical ? slotSize * 6 : barSize
  property var snapshot: Model.parse(file.text)
  Commons.Translations { id: strings; directory: Qt.resolvedUrl("i18n") }
  Commons.WatchedFile {
    id: file
    path: Quickshell.env("XDG_RUNTIME_DIR") + "/huawei-band-linux-bar.json"
  }
  onBarChanged: if (bar) Quickshell.execDetached([executable, "bar"])

  Repeater {
    model: ["heart", "stress", "oxygen", "sleep", "steps", "calories"]
    delegate: WidgetButton {
      id: button
      required property int index
      required property string modelData
      bar: root.bar
      width: root.vertical ? root.barSize : root.slotSize
      height: root.vertical ? root.slotSize : root.barSize
      x: root.vertical ? 0 : index * width
      y: root.vertical ? index * height : 0
      hasVisualContent: true
      labelVisible: false
      readonly property var dataSource: root.snapshot
      readonly property var sample: Model.reading(dataSource.values, modelData)
      readonly property bool live: index < 2
      readonly property bool running: dataSource.active === modelData
      readonly property bool queued: dataSource.waiting === modelData
      readonly property bool failed: dataSource.failed === modelData
      readonly property bool done: dataSource.success === modelData
      readonly property string number: sample ? Model.label(modelData, sample.n, Commons.I18n.formatNumber) : "–"
      readonly property color ink: failed ? Commons.Color.urgent
        : running || queued || done || tooltipHovered ? Commons.Color.accent : foreground
      tooltipText: {
        let lines = [strings.t(modelData)]
        if (sample) {
          const value = modelData === "sleep" || modelData === "oxygen" ? number : Commons.I18n.formatNumber(sample.n)
          const date = new Date(sample.stamp.replace(" ", "T") + (sample.stamp.length === 10 ? "T12:00" : ""))
          const locale = Qt.locale(Commons.I18n.formatLocale)
          const stamp = locale.toString(date, sample.stamp.length === 10 ? "d MMM" : "d MMM HH:mm")
          lines.push(value + " · " + stamp)
          const goal = dataSource.values.goal
          if (modelData === "steps" && Model.valid(goal, 999999) && goal > 0)
            lines.push(strings.t("goal").arg(Commons.I18n.formatNumber(goal)))
        } else lines.push(strings.t("missing"))
        if (!dataSource.connected) lines.push(strings.t("offline"))
        if (failed || done) lines.push(strings.t(failed ? "failed" : "success"))
        lines.push(strings.t(running ? (live ? "stop" : "syncing") : queued ? "waiting"
          : dataSource.waiting ? "busy" : live ? "measure" : "sync"))
        lines.push(strings.t("open"))
        return lines.join("\n")
      }
      onPressed: function(mouseButton) {
        if (mouseButton === Qt.RightButton) Quickshell.execDetached([root.executable, "bar", "open"])
        if (mouseButton === Qt.LeftButton) Quickshell.execDetached([root.executable, "bar", modelData])
      }

      Item {
        anchors.fill: parent
        scale: button.pressScale
        Text {
          textFormat: Text.PlainText
          text: ["󰋑", "󰧑", "󰖌", "󰖔", "󰽒", "󰈸"][button.index]
          anchors.horizontalCenter: parent.horizontalCenter
          y: Math.round(parent.height * 0.27 - height / 2)
          color: button.ink
          font.family: button.fontFamily
          font.pixelSize: Math.round(root.barSize * 0.46)
        }
        Text {
          textFormat: Text.PlainText
          text: button.running ? "•••" : button.queued ? "…" : button.failed ? "!" : button.number
          anchors.horizontalCenter: parent.horizontalCenter
          y: Math.round(parent.height * 0.76 - height / 2)
          color: button.ink
          opacity: button.sample || button.running || button.queued ? 1 : 0.5
          font.family: button.fontFamily
          font.pixelSize: Math.round(root.barSize * 0.36)
          font.weight: Font.DemiBold
          renderType: Text.NativeRendering
        }
      }
    }
  }
}
