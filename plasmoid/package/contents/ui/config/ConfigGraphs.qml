pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts

import org.kde.kirigami as Kirigami
import org.kde.plasma.plasma5support as Plasma5Support

import "../libconfig" as LibConfig

LibConfig.FormKCM {
	id: root

	property bool loaded: false
	property bool busy: false
	property bool saved: false
	property int execNonce: 0
	property string commandInFlight: ""
	property string actionInFlight: ""
	property var order: []
	property var available: []
	property string statusText: i18n("Loading Graphs settings…")

	function chartLabel(chart) {
		switch (chart) {
		case "cpu": return i18n("CPU usage")
		case "memory": return i18n("Memory usage")
		case "gpu": return i18n("GPU usage and codec")
		case "npu": return i18n("NPU usage")
		case "network": return i18n("Network download and upload")
		case "disk": return i18n("Disk read and write")
		case "temperature": return i18n("CPU and GPU temperature")
		default: return i18n("Unknown chart: %1", chart)
		}
	}

	function shellQuote(value) {
		return "'" + value.split("'").join("'\"'\"'") + "'"
	}

	function execute(action, args) {
		if (busy)
			return
		busy = true
		actionInFlight = action
		commandInFlight = plasmoid.configuration.backendCommand + " config graphs " + args + " # " + (++execNonce)
		executable.exec(commandInFlight)
	}

	function load() {
		statusText = i18n("Loading Graphs settings…")
		execute("show", "show")
	}

	function save() {
		var history = Number(historyField.text)
		if (!/^[0-9]+$/.test(historyField.text) || !Number.isInteger(history) || history < 1 || history > 10000) {
			statusText = i18n("History length must be between 1 and 10000 samples.")
			return
		}
		statusText = i18n("Saving Graphs settings…")
		execute("apply", "apply " + shellQuote(JSON.stringify({ order: order, history_length: history })))
	}

	Plasma5Support.DataSource {
		id: executable
		engine: "executable"
		connectedSources: []
		onNewData: (sourceName, data) => {
			disconnectSource(sourceName)
			if (sourceName !== root.commandInFlight)
				return
			var action = root.actionInFlight
			root.commandInFlight = ""
			root.busy = false
			if (data["exit code"] !== 0) {
				root.statusText = i18n("Graphs settings failed: %1", data["stderr"].trim())
				return
			}
			if (action === "apply") {
				root.saved = true
				root.load()
				return
			}
			var response
			try {
				response = JSON.parse(data["stdout"])
			} catch (error) {
				root.statusText = i18n("The daemon returned invalid Graphs settings.")
				return
			}
			if (!Array.isArray(response.order) || !Array.isArray(response.available) || !Number.isInteger(response.history_length)) {
				root.statusText = i18n("The daemon returned invalid Graphs settings.")
				return
			}
			root.order = response.order
			root.available = response.available
			historyField.text = String(response.history_length)
			root.loaded = true
			root.statusText = root.saved
				? i18n("Saved. The daemon reloads the file automatically.")
				: i18n("Graphs settings loaded from the user config file.")
			root.saved = false
		}
		function exec(command) {
			connectSource(command)
		}
	}

	LibConfig.Heading {
		text: i18n("Graphs")
	}
	LibConfig.WrappedLabel {
		text: i18n("Choose which charts appear and move them into display order. GPU, NPU, and network charts appear only when their sources are available. The temperature chart shows CPU and GPU sensors together where supported.")
	}
	OrderEditor {
		id: chartOrder
		Layout.fillWidth: true
		enabled: root.loaded && !root.busy
		order: root.order
		available: root.available
		labelFor: root.chartLabel
		pickerName: i18n("Chart to add")
		onEdited: (order) => {
			root.order = order
			root.statusText = i18n("Unsaved changes.")
		}
	}

	LibConfig.Heading {
		text: i18n("History")
	}
	QQC2.TextField {
		id: historyField
		Kirigami.FormData.label: i18n("Samples to keep:")
		enabled: root.loaded && !root.busy
		inputMethodHints: Qt.ImhDigitsOnly
		Accessible.description: i18n("Number of samples kept for each Graphs chart. Multiply by the history interval on the Daemon page for the approximate time span.")
		onTextEdited: root.statusText = i18n("Unsaved changes.")
	}
	RowLayout {
		QQC2.Button {
			text: i18n("Save Graphs")
			enabled: root.loaded && !root.busy
			onClicked: root.save()
		}
		QQC2.Button {
			text: i18n("Reload")
			enabled: !root.busy
			onClicked: root.load()
		}
	}
	LibConfig.WrappedLabel {
		text: root.statusText
		textFormat: Text.PlainText
		Accessible.role: Accessible.StaticText
	}
	LibConfig.WrappedLabel {
		text: i18n("The history interval is shared with sparklines and is set on the Daemon page. Chart colors and height use the built-in style.")
	}

	Component.onCompleted: load()
}
