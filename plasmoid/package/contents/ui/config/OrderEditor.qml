pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts

// Reorders, removes, and adds entries of a list owned by the settings page; every change is reported through edited().
ColumnLayout {
	id: editor

	required property var order
	required property var available
	required property var labelFor
	required property string pickerName
	// Entries that can be moved but not removed.
	property var pinned: []
	readonly property var addable: available.filter(function(entry) { return order.indexOf(entry) === -1 })

	signal edited(var order)

	function move(index, offset) {
		var target = index + offset
		if (target < 0 || target >= order.length)
			return
		var next = order.slice()
		next.splice(target, 0, next.splice(index, 1)[0])
		edited(next)
	}

	function remove(index) {
		if (pinned.indexOf(order[index]) !== -1)
			return
		var next = order.slice()
		next.splice(index, 1)
		edited(next)
	}

	function add(entry) {
		if (addable.indexOf(entry) !== -1)
			edited(order.concat([entry]))
	}

	Repeater {
		model: editor.order.length
		delegate: RowLayout {
			id: row
			required property int index
			readonly property string entry: editor.order[index] || ""
			readonly property string label: editor.labelFor(entry)
			Layout.fillWidth: true
			QQC2.Label {
				text: row.label
				Layout.fillWidth: true
				elide: Text.ElideRight
			}
			QQC2.Button {
				text: i18n("Up")
				Accessible.name: i18n("Move %1 up", row.label)
				enabled: row.index > 0
				onClicked: editor.move(row.index, -1)
			}
			QQC2.Button {
				text: i18n("Down")
				Accessible.name: i18n("Move %1 down", row.label)
				enabled: row.index < editor.order.length - 1
				onClicked: editor.move(row.index, 1)
			}
			QQC2.Button {
				text: i18n("Remove")
				Accessible.name: i18n("Remove %1", row.label)
				enabled: editor.pinned.indexOf(row.entry) === -1
				onClicked: editor.remove(row.index)
			}
		}
	}
	RowLayout {
		QQC2.ComboBox {
			id: picker
			Layout.fillWidth: true
			model: editor.addable.map(function(entry) { return editor.labelFor(entry) })
			enabled: editor.addable.length > 0
			Accessible.name: editor.pickerName
		}
		QQC2.Button {
			text: i18n("Add")
			enabled: picker.currentIndex >= 0 && editor.addable.length > 0
			onClicked: editor.add(editor.addable[picker.currentIndex])
		}
	}
}
