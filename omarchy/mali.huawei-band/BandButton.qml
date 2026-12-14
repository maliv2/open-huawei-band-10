import QtQuick
import qs.Commons
import qs.Ui

BarWidget {
  id: root
  moduleName: "mali.band-panel"
  implicitWidth: button.implicitWidth
  implicitHeight: button.implicitHeight
  property bool popupOpen: false
  readonly property bool opened: popupOpen
  function open() { popupOpen = true }
  function close() { popupOpen = false }

  BandData { id: bandData; host: root.bar }
  WidgetButton {
    id: button
    anchors.fill: parent
    bar: root.bar
    text: "󰢗"
    tooltipText: "HUAWEI Band 10 · " + bandData.t(bandData.snapshot.connected ? "connected" : "offline")
    onPressed: function(mouseButton) {
      if (mouseButton === Qt.LeftButton) root.popupOpen = !root.popupOpen
      if (mouseButton === Qt.RightButton) bandData.run("open")
    }
  }
  PopupCard {
    id: popup
    anchorItem: root
    bar: root.bar
    owner: root
    open: root.popupOpen
    contentWidth: fittedContentWidth(Style.space(396))
    contentHeight: fittedContentHeight(body.implicitHeight)
    BandPanel {
      id: body
      width: parent.width
      sourceData: bandData
      onOpenApp: { root.close(); bandData.run("open") }
    }
  }
}
