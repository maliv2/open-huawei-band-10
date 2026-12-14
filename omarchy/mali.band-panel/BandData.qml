import QtQuick
import Quickshell
import qs.Commons as Commons
import "Model.js" as Model

Item {
  property var host
  readonly property string executable: Quickshell.env("HOME") + "/.local/bin/huawei-band-linux"
  property var snapshot: Model.parse(file.text)
  Commons.Translations { id: strings; directory: Qt.resolvedUrl("i18n") }
  Commons.WatchedFile {
    id: file
    path: Quickshell.env("XDG_RUNTIME_DIR") + "/huawei-band-linux-bar.json"
  }
  onHostChanged: if (host) Quickshell.execDetached([executable, "bar"])

  Commons.WatchedFile {
    id: turkish
    path: String(Qt.resolvedUrl("i18n/tr.json")).replace(/^file:\/\//, "")
  }
  readonly property var trCatalog: Model.parse(turkish.text)
  function t(key) {
    return snapshot.turkish && trCatalog[key] ? trCatalog[key] : strings.t(key)
  }
  function run(key) { Quickshell.execDetached([executable, "bar", key]) }
}
