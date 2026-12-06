// The questions of the ask_user tool: a title and fields (choice, multi, confirm, text). Pending: the controls and Send / Skip;
// answered or dismissed: the chosen values, read-only.
import QtQuick
import QtQuick.Layouts
import Fili.Ai
import Fili.UI

ColumnLayout {
    id: card
    // The "ask" item of the log: rid, text (the title), status, form ({title, fields}), values
    required property var entry
    readonly property bool pending: entry.status === "pending"
    readonly property var fields: entry.form ? entry.form.fields : []
    // Value of each field, by id
    property var vals: initial()
    spacing: FiliTheme.space2

    function initial() {
        const v = {};
        for (const f of fields) {
            const d = f.default;
            if (f.type === "multi")
                v[f.id] = Array.isArray(d) ? d.filter(x => f.options.indexOf(x) >= 0) : [];
            else if (f.type === "choice")
                v[f.id] = f.options.indexOf(d) >= 0 ? d : "";
            else if (f.type === "confirm")
                v[f.id] = d === true;
            else
                v[f.id] = typeof d === "string" ? d : "";
        }
        return v;
    }
    function put(id, value) {
        const v = Object.assign({}, vals);
        v[id] = value;
        vals = v;
    }
    function flip(id, option) {
        const cur = vals[id] || [];
        put(id, cur.indexOf(option) >= 0 ? cur.filter(x => x !== option) : cur.concat([option]));
    }
    function shown(f, value) {
        if (f.type === "confirm")
            return value ? Link.tr("Yes") : Link.tr("No");
        if (f.type === "multi")
            return (value || []).join(", ");
        return value === undefined || value === null ? "" : String(value);
    }

    Text {
        Layout.fillWidth: true
        visible: text !== ""
        text: card.entry.text
        wrapMode: Text.Wrap
        color: FiliTheme.text
        font { family: FiliTheme.font; pixelSize: FiliTheme.size; bold: true }
    }

    // Answered: the values
    Repeater {
        model: card.pending ? [] : card.fields
        Text {
            required property var modelData
            Layout.fillWidth: true
            text: modelData.label + ": " + card.shown(modelData, card.entry.values ? card.entry.values[modelData.id] : "")
            wrapMode: Text.Wrap
            color: FiliTheme.muted
            font { family: FiliTheme.font; pixelSize: FiliTheme.size }
        }
    }
    Text {
        Layout.fillWidth: true
        visible: !card.pending && !card.entry.values
        text: Link.tr("Dismissed")
        color: FiliTheme.muted
        font { family: FiliTheme.font; pixelSize: FiliTheme.sizeSmall }
    }

    // Pending: the controls
    Repeater {
        model: card.pending ? card.fields : []
        ColumnLayout {
            id: field
            required property var modelData
            Layout.fillWidth: true
            spacing: FiliTheme.space1
            Text {
                Layout.fillWidth: true
                visible: text !== ""
                text: field.modelData.label
                wrapMode: Text.Wrap
                color: FiliTheme.text
                font { family: FiliTheme.font; pixelSize: FiliTheme.size }
            }
            Repeater {
                model: field.modelData.type === "choice" ? field.modelData.options : []
                FiliRadioButton {
                    required property string modelData
                    label: modelData
                    checked: card.vals[field.modelData.id] === modelData
                    onClicked: card.put(field.modelData.id, modelData)
                }
            }
            Repeater {
                model: field.modelData.type === "multi" ? field.modelData.options : []
                FiliCheckBox {
                    required property string modelData
                    label: modelData
                    checked: (card.vals[field.modelData.id] || []).indexOf(modelData) >= 0
                    onToggled: card.flip(field.modelData.id, modelData)
                }
            }
            RowLayout {
                visible: field.modelData.type === "confirm"
                spacing: FiliTheme.space3
                FiliRadioButton {
                    label: Link.tr("Yes")
                    checked: card.vals[field.modelData.id] === true
                    onClicked: card.put(field.modelData.id, true)
                }
                FiliRadioButton {
                    label: Link.tr("No")
                    checked: card.vals[field.modelData.id] === false
                    onClicked: card.put(field.modelData.id, false)
                }
            }
            FiliTextField {
                Layout.fillWidth: true
                visible: field.modelData.type === "text"
                text: card.vals[field.modelData.id] ?? ""
                onTextChanged: if (visible) card.put(field.modelData.id, text)
            }
        }
    }
    RowLayout {
        visible: card.pending
        spacing: FiliTheme.space2
        FiliButton {
            label: Link.tr("Send")
            primary: true
            onClicked: Chat.answerForm(card.entry.rid, card.vals)
        }
        FiliButton {
            label: Link.tr("Skip")
            onClicked: Chat.dismissForm(card.entry.rid)
        }
    }
}
