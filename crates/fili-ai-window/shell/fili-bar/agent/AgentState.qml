// State of the AI agent of the bar: the sessions and plan limits written by fili-ai-session (Claude Code hooks and
// status line) in $XDG_RUNTIME_DIR/fili-ai/state.json, merged with the interface of the assistant (AiState). The module
// and its panel each create one; only the module sets `watching`, which marks a session looked at as seen
// (`fili-ai-session seen`).
import QtQuick
import qs
import qs.bar

Item {
    id: agent
    visible: false
    // Mark the sessions whose window has the focus as seen (the bar module only)
    property bool watching: false
    // Sessions written by fili-ai-session (Claude Code hooks and status line): state, niri window, context, cost;
    // plan limits kept after the last session. Window of a waiting session looked at: no more highlight
    // (fili-ai-session seen)
    BarWatched { id: aiF; path: BarState.run + "/fili-ai/state.json" }
    property var aiData: ({ sessions: [], limits: null })
    readonly property string aiText: aiF.content
    onAiTextChanged: {
        try {
            aiData = aiText.trim() ? JSON.parse(aiText) : { sessions: [], limits: null };
        } catch (e) {
            // File being written: the previous state stays
        }
        if (watching)
            aiSeen();
    }
    // How long DONE (a finished turn nobody looked at) and ASK (a request that no event settled) stay on the bar
    readonly property int doneSeconds: 120
    readonly property int askSeconds: 600
    // The assistant's interface (AiState) joins the terminal sessions: permission asked = ASK, unread answer = DONE
    // Time (s) read by the expiry of ASK and DONE; advances every 15 s so that they fade without a new event
    property real clock: Date.now() / 1000
    Timer {
        interval: 15000
        running: true
        repeat: true
        onTriggered: agent.clock = Date.now() / 1000
    }
    // When the assistant's interface started to show an unread answer (DONE of the chat fades like the others)
    property real chatDoneSince: 0
    Connections {
        target: AiState
        function onAttentionChanged() {
            agent.chatDoneSince = Date.now() / 1000;
        }
    }
    readonly property string chatAttention: AiState.attention === "done" && chatDoneSince > 0 && clock - chatDoneSince > doneSeconds ? "" : AiState.attention
    readonly property var ai: aiChat(aiFor(aiData, Niri.focusedId, Niri.windows, clock), chatAttention, AiState.busy)
    function aiChat(base, attention, busy) {
        const icon = String.fromCodePoint(0xf06a9);
        const rows = base.tooltip.rows.filter(r => r[0] !== FiliI18n.tr("Sessions") || r[1] !== FiliI18n.tr("none"));
        const chat = attention === "waiting" ? FiliI18n.tr("waiting for you") : busy ? FiliI18n.tr("working") : attention === "done" ? FiliI18n.tr("finished") : "";
        if (chat)
            rows.unshift([FiliI18n.tr("Chat"), chat]);
        const card = Object.assign({}, base.tooltip, { rows: rows });
        if (attention === "waiting")
            return { text: icon + " ASK", stack: base.stack, class: "waiting", tooltip: card };
        if (base.class === "waiting")
            return Object.assign({}, base, { tooltip: card });
        if (attention === "done")
            return { text: icon + " DONE", stack: base.stack, class: "done", tooltip: card };
        if (busy && (base.class === "off" || base.class === "idle"))
            return Object.assign({}, base, { class: "working", tooltip: card });
        return Object.assign({}, base, { tooltip: card });
    }
    // Go to what is asking: the chat when it waits for an answer, else the terminal session that waits (or the next one)
    function aiAsk() {
        if (AiState.attention === "waiting")
            AiState.show();
        else
            FiliTheme.run(FiliTheme.tool("fili-ai-session") + " focus");
    }
    Connections {
        enabled: agent.watching
        target: Niri
        function onFocusedIdChanged() {
            agent.aiSeen();
        }
    }
    // A window title without the activity indicator Claude Code puts in front of its subject (✳ ◐ ⠋...)
    function aiBare(title) {
        return (title ?? "").replace(/^[\u2000-\u2bff\s]+/, "");
    }
    // Looked at: in a terminal with tabs (Aéroport, herdr) the window title follows the tab shown, so it must be the
    // session's one; else its window has the focus (same rule as fili-ai-session)
    function aiWatched(s, focused, windows) {
        if (s.term === undefined && s.herdr === undefined)
            return s.window !== undefined && s.window === focused;
        return !!s.title && aiBare(windows?.[focused]?.title) === s.title;
    }
    function aiSeen() {
        for (const s of aiData.sessions ?? [])
            if (s.attention && aiWatched(s, Niri.focusedId, Niri.windows))
                FiliTheme.run(FiliTheme.tool("fili-ai-session") + " seen " + s.id);
    }
    // Name of a session: the title Claude Code gave it, else its folder (never the window title: one window, many tabs)
    function aiName(s) {
        return s.title || (s.cwd ?? "").split("/").filter(x => x).pop() || "~";
    }
    // Plan limit line: usage, reset, gauge and steady-pace mark (elapsed part of the window: 5 h or 7 days),
    // like the "pace" of the agents panel of Omarchy
    function aiLimit(label, l, span, fmt, now) {
        if (!l || l.used_percentage === undefined)
            return null;
        // Window over since the last reading: nothing used until an agent says otherwise
        if (l.resets_at && l.resets_at <= now)
            return [label, "0 %", { value: 0, mark: -1 }];
        const reset = l.resets_at ? " · " + FiliI18n.tr("resets %1", FiliI18n.locale.toString(new Date(l.resets_at * 1000), fmt)) : "";
        const mark = l.resets_at ? 1 - (l.resets_at - now) / span : -1;
        return [label, Math.round(l.used_percentage) + " %" + reset, { value: l.used_percentage / 100, mark: mark }];
    }
    // The two plan limits next to the icon: [name of the window, usage, almost used up] (BarScript draws them as two
    // small lines). A window over since the last reading counts as unused
    function aiStack(lim, now) {
        return [[FiliI18n.tr("5h"), lim?.five_hour], [FiliI18n.tr("7d"), lim?.seven_day]]
            .filter(w => w[1] && w[1].used_percentage !== undefined)
            .map(w => {
                const used = w[1].resets_at && w[1].resets_at <= now ? 0 : Math.round(w[1].used_percentage);
                return [w[0], used + "%", used >= 90];
            });
    }
    // now: instant (s), the current time by default (fixed by the tests)
    function aiFor(data, focused, windows, now) {
        const icon = String.fromCodePoint(0xf06a9);
        const sessions = data?.sessions ?? [];
        now = now ?? Date.now() / 1000;
        // A session being looked at no longer calls for attention, nor one whose call is old (DONE and ASK fade)
        const calls = sessions.filter(s => s.attention && !aiWatched(s, focused, windows)
            && !(s.updated && now - s.updated > (s.state === "waiting" ? askSeconds : doneSeconds)));
        const rows = sessions.slice(0, 6).map(s => {
            const state = { working: FiliI18n.tr("working"), waiting: FiliI18n.tr("waiting for you"), done: FiliI18n.tr("finished") }[s.state] ?? FiliI18n.tr("ready");
            const parts = [state];
            if (s.ctx !== undefined && s.ctx !== null)
                parts.push(FiliI18n.tr("context %1 %", Math.round(s.ctx)));
            if (s.cost)
                parts.push(FiliI18n.num(s.cost, 2) + " $");
            if (s.model)
                parts.push(s.model);
            return [aiName(s), parts.join(" · ")];
        });
        const waitMsg = sessions.find(s => s.state === "waiting" && s.message)?.message;
        if (waitMsg)
            rows.push(["", waitMsg]);
        if (sessions.length === 0)
            rows.push([FiliI18n.tr("Sessions"), FiliI18n.tr("none")]);
        const lim = data?.limits;
        const five = aiLimit(FiliI18n.tr("5-hour limit"), lim?.five_hour, 5 * 3600, "HH:mm", now);
        const week = aiLimit(FiliI18n.tr("Weekly limit"), lim?.seven_day, 7 * 86400, "ddd HH:mm", now);
        if (five)
            rows.push(five);
        if (week)
            rows.push(week);
        if ((five || week) && lim.seen && now - lim.seen > 900)
            rows.push(["", FiliI18n.tr("as of %1", FiliI18n.locale.toString(new Date(lim.seen * 1000), "ddd HH:mm"))]);
        const card = {
            title: sessions.length ? "Claude Code" : FiliI18n.tr("AI agent"),
            rows: rows,
            hint: FiliI18n.tr("click: agent panel · Super+click or middle click: go to what is asking · right click: menu")
        };
        // The plan usage stays next to ASK and DONE
        const stack = aiStack(lim, now);
        if (calls.some(s => s.state === "waiting"))
            return { text: icon + " ASK", stack: stack, class: "waiting", tooltip: card };
        if (calls.length)
            return { text: icon + " DONE", stack: stack, class: "done", tooltip: card };
        const working = sessions.some(s => s.state === "working");
        return { text: icon, stack: stack, class: !sessions.length ? "off" : working ? "working" : "idle", tooltip: card };
    }
}
