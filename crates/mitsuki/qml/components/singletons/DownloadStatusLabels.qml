pragma Singleton

import QtQuick

QtObject {
    function label(status) {
        switch (status) {
        case "Queued":      return qsTr("Queued")
        case "Starting":    return qsTr("Starting")
        case "Verifying":   return qsTr("Verifying")
        case "Downloading": return qsTr("Downloading")
        case "Extracting":  return qsTr("Extracting")
        case "Patching":    return qsTr("Patching")
        case "Paused":      return qsTr("Paused")
        case "Completed":   return qsTr("Completed")
        case "Failed":      return qsTr("Failed")
        case "Cancelled":   return qsTr("Cancelled")
        }
        return status
    }
}
