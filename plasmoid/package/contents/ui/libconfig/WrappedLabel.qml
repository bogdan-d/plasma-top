import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

// A form is as wide as its widest preferred width, and an unbounded label prefers its whole text on one line, which pushes the controls out of the window.
QQC2.Label {
	Layout.fillWidth: true
	Layout.preferredWidth: Kirigami.Units.gridUnit * 24
	wrapMode: Text.WordWrap
}
