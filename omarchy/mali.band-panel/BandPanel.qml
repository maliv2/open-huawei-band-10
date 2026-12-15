import QtQuick
import qs.Commons as Commons
import "Model.js" as Model

Column {
  id: root
  required property var sourceData
  signal openApp()
  readonly property var snapshot: sourceData.snapshot
  readonly property var values: snapshot.values
  readonly property var sleep: Model.reading(values, "sleep")
  readonly property var phases: Model.visibleStages(values)
  readonly property color ink: Commons.Color.popups.text
  readonly property color base: Commons.Color.popups.background
  readonly property bool dark: base.hslLightness < 0.55
  readonly property color subtle: Qt.alpha(ink, 0.65)
  readonly property var colors: dark ? ["#ff7587","#f7bf67","#59caff","#ac9bff","#60dec0","#ff9558"]
                                     : ["#c62b48","#a25a04","#007db1","#7150cb","#00836c","#c54a0a"]
  readonly property var phaseColors: dark ? ["#69c8ff","#747bff","#d393ff","#ffb672","#65d7bf"]
                                          : ["#168ac9","#454dc4","#9345be","#b96215","#198d7a"]
  function dp(n) { return Commons.Style.space(n) }
  function t(key) { return sourceData.t(key) }
  function format(n, decimals) { return Commons.I18n.formatNumber(n, decimals) }
  spacing: dp(12)

  component Label: Text {
    textFormat: Text.PlainText
    color: root.ink
    font.family: "sans-serif"
    font.pixelSize: root.dp(12)
    verticalAlignment: Text.AlignVCenter
  }

  Item {
    width: parent.width
    height: root.dp(22)
    Row {
      anchors.verticalCenter: parent.verticalCenter
      spacing: root.dp(8)
      Rectangle {
        anchors.verticalCenter: parent.verticalCenter
        width: root.dp(7); height: width; radius: width / 2
        color: root.snapshot.connected ? root.colors[4] : root.colors[0]
        Accessible.name: root.t(root.snapshot.connected ? "connected" : "offline")
      }
      Label {
        text: "HUAWEI Band 10"
        font.pixelSize: root.dp(15)
        font.weight: Font.DemiBold
      }
    }
    Image {
      anchors.right: parent.right
      anchors.verticalCenter: parent.verticalCenter
      source: Qt.resolvedUrl("open.png")
      width: root.dp(25); height: width
      mipmap: true
      opacity: launch.containsMouse ? 1 : 0.85
      Accessible.role: Accessible.Button
      Accessible.name: root.t("app")
      Accessible.onPressAction: root.openApp()
      MouseArea {
        id: launch
        anchors.fill: parent
        anchors.margins: -root.dp(5)
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: root.openApp()
      }
    }
  }

  Row {
    width: parent.width
    spacing: root.dp(12)
    Column {
      id: device
      width: Math.round(parent.width * 0.26)
      anchors.verticalCenter: parent.verticalCenter
      spacing: root.dp(7)
      Image {
        anchors.horizontalCenter: parent.horizontalCenter
        source: Qt.resolvedUrl("band.png")
        width: parent.width
        height: root.dp(119)
        fillMode: Image.PreserveAspectFit
        smooth: true
        mipmap: true
      }
      Row {
        id: battery
        anchors.horizontalCenter: parent.horizontalCenter
        spacing: root.dp(8)
        readonly property var level: root.snapshot.battery
        readonly property bool available: Model.valid(level, 100)
        Item {
          anchors.verticalCenter: parent.verticalCenter
          width: root.dp(30)
          height: root.dp(16)
          // Match dashboard.rs in its original 30 × 16 coordinate system.
          Item {
            scale: parent.width / 30
            transformOrigin: Item.TopLeft
            Rectangle {
              x: 0.375; y: 0.875; width: 26.25; height: 14.25; radius: 4.125
              color: "transparent"
              border.pixelAligned: false
              border.width: 1.25
              border.color: root.subtle
            }
            Rectangle {
              x: 27.5; y: 5.5; width: 2.5; height: 5; radius: 1
              color: root.subtle
            }
            Rectangle {
              x: 3; y: 3.5; height: 9; radius: 1.5
              width: battery.available ? 21 * battery.level / 100 : 0
              color: battery.level <= 15 ? "#ff7587" : "#61debf"
            }
          }
        }
        Label {
          anchors.verticalCenter: parent.verticalCenter
          text: parent.available ? root.format(parent.level) + "%" : "–"
          font.weight: Font.DemiBold
        }
      }
    }
    Grid {
      columns: 3
      spacing: root.dp(6)
      width: parent.width - device.width - parent.spacing
      Repeater {
        model: Model.keys
        delegate: Rectangle {
          id: tile
          required property string modelData
          required property int index
          readonly property var sample: Model.reading(root.values, modelData)
          readonly property bool measurable: Model.canMeasure(modelData)
          readonly property bool running: measurable && root.snapshot.active === modelData
          readonly property bool queued: measurable && root.snapshot.waiting === modelData
          readonly property bool failed: measurable && root.snapshot.failed === modelData
          readonly property color tint: root.colors[index]
          width: Math.floor((parent.width - 2 * parent.spacing) / 3)
          height: root.dp(73)
          radius: root.dp(12)
          color: Qt.alpha(tint, mouse.containsMouse || running ? 0.17 : 0.075)
          border.color: running || queued || (measurable && root.snapshot.success === modelData) ? tint : "transparent"
          Column {
            anchors.centerIn: parent
            spacing: root.dp(1)
            Label {
              anchors.horizontalCenter: parent.horizontalCenter
              font.family: Commons.Style.font.family
              font.pixelSize: root.dp(22)
              text: Model.icons[tile.index]
              color: tile.tint
            }
            Label {
              anchors.horizontalCenter: parent.horizontalCenter
              font.pixelSize: root.dp(16)
              font.weight: Font.DemiBold
              text: tile.running ? "•••" : tile.queued ? "…" : tile.failed ? "!" :
                !tile.sample ? "–" : tile.index >= 4 ? root.format(tile.sample.n)
                : Model.label(tile.modelData, tile.sample.n, root.format)
            }
            Label {
              anchors.horizontalCenter: parent.horizontalCenter
              font.pixelSize: root.dp(10)
              color: root.subtle
              text: root.t(tile.modelData + "Short")
            }
          }
          MouseArea {
            id: mouse
            enabled: tile.measurable
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: root.sourceData.run(tile.modelData)
          }
        }
      }
    }
  }

  Rectangle { color: Qt.alpha(root.ink, 0.12); width: parent.width; height: 1 }
  Item {
    width: parent.width
    height: root.dp(16)
    Label {
      text: root.t("sleepShort") + (root.sleep ? "  ·  " + Qt.locale(Commons.I18n.formatLocale).toString(new Date(root.sleep.stamp + "T12:00"), "dd.MM.yyyy") : "")
      font.weight: Font.DemiBold
    }
  }
  Row {
    id: stageBar
    visible: root.phases.length > 0
    width: parent.width
    height: root.dp(5)
    spacing: root.dp(2)
    readonly property real usableWidth: width - spacing * Math.max(0, root.phases.length - 1)
    Repeater {
      model: root.phases
      delegate: Rectangle {
        required property var modelData
        width: stageBar.usableWidth * modelData.share
        height: stageBar.height
        color: root.phaseColors[modelData.index]
      }
    }
  }
  Row {
    width: parent.width
    Repeater {
      model: root.phases
      delegate: Column {
        required property var modelData
        width: parent.width / root.phases.length
        spacing: root.dp(4)
        Label {
          anchors.horizontalCenter: parent.horizontalCenter
          color: root.phaseColors[parent.modelData.index]
          font.pixelSize: root.dp(10)
          text: root.t(parent.modelData.key)
        }
        Label {
          anchors.horizontalCenter: parent.horizontalCenter
          font.weight: Font.DemiBold
          font.pixelSize: root.dp(13)
          text: Model.label("sleep", parent.modelData.minutes, root.format)
        }
      }
    }
  }
}
