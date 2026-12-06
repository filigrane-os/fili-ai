// One entry of the conversation: a message of the user, an answer, a tool call, a note, an error or a permission asked.
import QtQuick
import QtQuick.Layouts
import Fili.Ai
import Fili.UI

Item {
    id: bubble
    required property var modelData
    required property int index
    readonly property bool isUser: modelData.kind === "user"
    readonly property bool isAnswer: modelData.kind === "assistant"
    readonly property bool isAsk: modelData.kind === "ask"
    readonly property bool quiet: modelData.kind === "tool" || modelData.kind === "note"
    width: ListView.view ? ListView.view.width : 300
    implicitHeight: card.height + FiliTheme.space2

    // Task lists of an answer ("- [ ] item"): Qt draws the boxes but cannot toggle them, so each one becomes a link (☐ / ☑) whose
    // click flips it. The state lives in the bubble only (the text of the answer is not changed)
    property var ticks: ({})
    function withBoxes(src) {
        let n = 0, fence = false;
        return src.split("\n").map(line => {
            if (/^\s*(```|~~~)/.test(line)) { fence = !fence; return line; }
            if (fence) return line;
            return line.replace(/^(\s*[-*+]\s+)\[( |x|X)\](?=\s)/, (m, lead, c) => {
                const i = n++, on = i in ticks ? ticks[i] : c !== " ";
                return lead + "[" + (on ? "\u2611" : "\u2610") + "](tick:" + i + ")";
            });
        }).join("\n");
    }
    function tick(link) {
        if (!link.startsWith("tick:")) { Qt.openUrlExternally(link); return; }
        const i = parseInt(link.slice(5)), t = Object.assign({}, ticks), m = /^\s*[-*+]\s+\[( |x|X)\]/;
        let n = 0, was = false;
        for (const line of modelData.text.split("\n")) { const r = m.exec(line); if (r && n++ === i) was = r[1] !== " "; }
        t[i] = !(i in ticks ? ticks[i] : was);
        ticks = t;
    }

    // A picked entry
    Rectangle { visible: Chat.picker.has(bubble.index); anchors.fill: parent; color: FiliTheme.alpha(FiliTheme.accentColor, 0.14) }
    Rectangle {
        id: card
        width: Math.min(parent.width - FiliTheme.space4, Math.max(label.implicitWidth, ask.visible ? ask.implicitWidth : 0) + FiliTheme.space4)
        x: bubble.isUser ? parent.width - width - FiliTheme.space2 : FiliTheme.space2
        height: col.implicitHeight + FiliTheme.space3
        radius: FiliTheme.radiusControl
        color: bubble.isUser ? FiliTheme.surfaceHover : bubble.isAsk ? FiliTheme.surface : "transparent"
        border { width: bubble.isAsk ? FiliTheme.borderWidth : 0; color: FiliTheme.warning }

        ColumnLayout {
            id: col
            x: FiliTheme.space2
            y: FiliTheme.space1 + 2
            width: parent.width - FiliTheme.space4
            spacing: FiliTheme.space1
            // Read-only text edit: the text can be selected with the mouse (Ctrl+C copies it, see Drawer.qml). It does not take the
            // keyboard focus: the field of the message keeps it
            TextEdit {
                id: label
                Layout.fillWidth: true
                readOnly: true
                selectByMouse: true
                activeFocusOnPress: false
                selectionColor: FiliTheme.selectionText
                selectedTextColor: FiliTheme.background
                onSelectedTextChanged: if (selectedText !== "") Chat.picked = selectedText
                text: bubble.isAsk ? (modelData.name ? modelData.name + ": " : "") + modelData.text : bubble.isAnswer ? bubble.withBoxes(modelData.text) : modelData.text
                // The answers of the assistant are markdown (lists, code, bold, tables); everything else stays plain text
                textFormat: bubble.isAnswer ? TextEdit.MarkdownText : TextEdit.PlainText
                onLinkActivated: link => bubble.tick(link)
                wrapMode: TextEdit.Wrap
                color: modelData.kind === "error" ? FiliTheme.danger : bubble.quiet ? FiliTheme.muted : FiliTheme.text
                font { family: bubble.quiet ? FiliTheme.mono : FiliTheme.font; pixelSize: bubble.quiet ? FiliTheme.sizeSmall : FiliTheme.size; italic: modelData.kind === "note" }
                // Ctrl + drag: the text inside a rectangle (a table of the answer); Ctrl+C copies Chat.picked, as for a selection
                FiliBlockSelect { target: label; takeFocus: false; onSelected: t => Chat.picked = t }
            }
            RowLayout {
                id: ask
                visible: bubble.isAsk && modelData.status === "pending"
                spacing: FiliTheme.space2
                Repeater {
                    model: [{ t: Link.tr("Allow"), v: true }, { t: Link.tr("Deny"), v: false }]
                    Rectangle {
                        required property var modelData
                        implicitWidth: btn.implicitWidth + FiliTheme.space4
                        implicitHeight: 26
                        radius: FiliTheme.radiusControl
                        color: hit.containsMouse ? FiliTheme.surfaceHover : FiliTheme.background
                        border { width: FiliTheme.borderWidth; color: FiliTheme.border }
                        Text { id: btn; anchors.centerIn: parent; text: parent.modelData.t; color: FiliTheme.text; font { family: FiliTheme.font; pixelSize: FiliTheme.sizeList } }
                        MouseArea { id: hit; anchors.fill: parent; hoverEnabled: true; onClicked: Chat.answer(bubble.modelData.rid, parent.modelData.v) }
                    }
                }
            }
            Text {
                visible: bubble.isAsk && modelData.status !== "pending"
                text: modelData.status === "allowed" || modelData.status === "allow" ? Link.tr("Allowed") : Link.tr("Denied")
                color: FiliTheme.muted
                font { family: FiliTheme.font; pixelSize: FiliTheme.sizeSmall }
            }
        }
    }

    function pick(shift) {
        if (shift)
            Chat.picker.extend(bubble.index, i => i < Chat.log.length ? i : null);
        else
            Chat.picker.toggle(bubble.index, bubble.index);
    }
    // While entries are picked a click anywhere on an entry picks it (the text under it is not selected then)
    MouseArea {
        anchors.fill: parent
        enabled: Chat.picker.count > 0
        acceptedButtons: Qt.LeftButton
        onClicked: m => bubble.pick(m.modifiers & Qt.ShiftModifier)
    }
    // The check, in the margin on the left of the entry: while the pointer is over it, or while entries are picked
    HoverHandler { id: over }
    Rectangle {
        id: dot
        visible: over.hovered || Chat.picker.count > 0
        readonly property bool on: Chat.picker.has(bubble.index)
        x: 1
        y: card.y + 5
        width: 14; height: 14; radius: 7
        color: on ? FiliTheme.accentColor : FiliTheme.background
        border.width: 1
        border.color: on ? FiliTheme.accentColor : FiliTheme.textSecondary
        FiliIcon { visible: dot.on; anchors.centerIn: parent; name: "check"; size: 10; color: "#ffffff" }
        MouseArea {
            anchors { fill: parent; margins: -4 }
            cursorShape: Qt.PointingHandCursor
            onClicked: m => bubble.pick(m.modifiers & Qt.ShiftModifier)
        }
        Accessible.role: Accessible.CheckBox
        Accessible.name: Link.tr("Select")
        Accessible.checked: on
    }
}
