// AI agent sessions for the fili-bar (AI module): state of each Claude Code session, niri window it runs in,
// context, cost and plan limits; notification and highlighted icon when the agent waits for the user.
// fili-ai-session hook        Claude Code hook (JSON on the input): SessionStart, UserPromptSubmit, PostToolUse,
// Notification, Stop, SessionEnd (hooks of ~/.claude/settings.json)
// fili-ai-session statusline  Claude Code status line (JSON on the input): notes context, cost and limits, then
// prints the line (model, effort, folder, branch, context fill)
// fili-ai-session focus [ID]  click on the bar: the session that waits (else the last one; again: the next) takes
// the focus, down to its Aéroport tab or herdr pane; no reachable session: fili-ai like Mod+Y
// fili-ai-session new         new session (like Mod+Y)
// fili-ai-session seen ID     the user looked at session ID (its window has the focus): no more highlight
// One session per agent process (/clear and /resume replace it). Its name is the title Claude Code gives it (read from
// the end of the transcript), never the window title: one terminal window holds many sessions.
// State: $XDG_RUNTIME_DIR/fili-ai/state.json (tmpfs) {sessions: [...], limits}, read by the fili-bar (BarState.qml,
// inotify), rewritten only when it changes; a single writer at a time (lock). States: working, waiting
// (permission or question), done (turn finished without the window having the focus), idle. A session whose agent died
// disappears. Nothing is read from the credentials of the agent: the limits come from the Claude Code status line.
// One process per event, without jq or niri msg (niri socket directly): ~1 ms.
#[allow(dead_code)]
mod i18n;
mod json;

use i18n::{tr, trf};
use json::Json;

use std::{
    env,
    fmt::Write as _,
    fs::{self, File, OpenOptions},
    io::{BufRead, BufReader, Read, Seek, SeekFrom, Write},
    os::unix::net::UnixStream,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

// ───── niri (IPC socket: one JSON request per line, one {"Ok": ...} reply) ─────

fn niri(req: &str) -> Option<Json> {
    let mut s = UnixStream::connect(env::var_os("NIRI_SOCKET")?).ok()?;
    s.set_read_timeout(Some(Duration::from_millis(500))).ok()?;
    s.write_all(format!("{req}\n").as_bytes()).ok()?;
    let mut line = String::new();
    BufReader::new(s).read_line(&mut line).ok()?;
    let r = Json::parse(line.trim())?;
    let ok = r.get("Ok");
    (!ok.is_null()).then(|| ok.clone())
}

struct Focused {
    id: i64,
    title: String,
}

fn focused_window() -> Option<Focused> {
    let reply = niri("\"FocusedWindow\"")?;
    let w = reply.get("FocusedWindow");
    Some(Focused { id: w.get("id").int()?, title: w.get("title").str().unwrap_or("").to_string() })
}

// A window title without the activity indicator Claude Code puts in front of its subject (✳ ◐ ⠋...)
fn bare(title: &str) -> &str {
    title.trim_start_matches(|c: char| c.is_whitespace() || ('\u{2000}'..='\u{2bff}').contains(&c))
}

// Whether the user is looking at the session. In a terminal with tabs (Aéroport, herdr) the window is not enough: its
// title follows the tab shown, so it must be the session's one
fn watched(s: &Json, focused: Option<&Focused>) -> bool {
    let Some(f) = focused else { return false };
    if s.get("term").is_null() && s.get("herdr").is_null() {
        return s.get("window").int() == Some(f.id);
    }
    s.get("title").str().is_some_and(|t| t == bare(&f.title))
}

// Title of the session: the last one given by the user (/rename), else the last one generated, from the end of the
// transcript (Claude Code repeats these records as the conversation goes)
fn title_of(transcript: &str) -> Option<String> {
    let mut f = File::open(transcript).ok()?;
    let len = f.metadata().ok()?.len();
    f.seek(SeekFrom::Start(len.saturating_sub(256 * 1024))).ok()?;
    let mut tail = Vec::new();
    f.read_to_end(&mut tail).ok()?;
    let tail = String::from_utf8_lossy(&tail);
    let last = |kind: &str, key: &str| {
        let start = format!("{{\"type\":\"{kind}\"");
        tail.lines().rev().filter(|l| l.starts_with(&start)).find_map(|l| Json::parse(l)?.get(key).str().map(String::from))
    };
    last("custom-title", "customTitle").or_else(|| last("ai-title", "aiTitle")).filter(|t| !t.is_empty())
}

// ───── processus ─────

fn parent(pid: i64) -> Option<i64> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // "pid (comm) state ppid ...": comm can contain spaces
    stat.rsplit_once(')')?.1.split_whitespace().nth(1)?.parse().ok()
}

// PID of the agent: first ancestor named claude (hooks and status line are its children)
fn agent_pid() -> Option<i64> {
    let mut p = i64::from(std::os::unix::process::parent_id());
    while p > 1 {
        if fs::read_to_string(format!("/proc/{p}/comm")).ok()?.trim() == "claude" {
            return Some(p);
        }
        p = parent(p)?;
    }
    None
}

// niri window of a process: the first ancestor that owns one (foot started by Mod+Y)
fn window_of(pid: i64) -> Option<i64> {
    let wins = niri("\"Windows\"")?;
    let wins: Vec<(i64, i64)> = match wins.get("Windows") {
        Json::Arr(a) => a.iter().filter_map(|w| Some((w.get("pid").int()?, w.get("id").int()?))).collect(),
        _ => return None,
    };
    let mut p = pid;
    while p > 1 {
        if let Some((_, id)) = wins.iter().find(|(wp, _)| *wp == p) {
            return Some(*id);
        }
        p = parent(p)?;
    }
    None
}

fn alive(pid: i64) -> bool {
    Path::new(&format!("/proc/{pid}")).exists()
}

// ───── state ─────

struct Store {
    path: PathBuf,
    _lock: File,
    old: String,
    state: Json,
}

impl Store {
    // Locks and reads the state (empty if missing or unreadable)
    fn open() -> Store {
        let dir = PathBuf::from(env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into())).join("fili-ai");
        let _ = fs::create_dir_all(&dir);
        let lock = OpenOptions::new().create(true).truncate(false).write(true).open(dir.join("lock")).expect("lock");
        let _ = lock.lock();
        let path = dir.join("state.json");
        let old = fs::read_to_string(&path).unwrap_or_default();
        let mut state = Json::parse(old.trim()).unwrap_or(Json::Null);
        if !matches!(state.get("sessions"), Json::Arr(_)) {
            state.set("sessions", Json::Arr(Vec::new()));
        }
        Store { path, _lock: lock, old, state }
    }

    fn sessions(&mut self) -> &mut Vec<Json> {
        match &mut self.state {
            Json::Obj(m) => match m.iter_mut().find(|(k, _)| k == "sessions") {
                Some((_, Json::Arr(a))) => a,
                _ => unreachable!(),
            },
            _ => unreachable!(),
        }
    }

    fn find(&mut self, id: &str) -> Option<&mut Json> {
        self.sessions().iter_mut().find(|s| s.get("id").str() == Some(id))
    }

    // Session ID, created if needed; PID of the agent and window filled in as long as they are missing
    fn session(&mut self, id: &str) -> &mut Json {
        if self.find(id).is_none() {
            let mut s = Json::obj();
            s.set("id", id);
            s.set("agent", "claude");
            self.sessions().push(s);
        }
        let s = self.find(id).expect("session");
        if s.get("window").is_null()
            && let Some(w) = s.get("pid").int().and_then(window_of)
        {
            s.set("window", w);
        }
        s
    }

    // Notes where the session runs now (process, Aéroport session, herdr pane) and its title; the other sessions of the
    // same process are over (/clear, /resume)
    fn locate(&mut self, id: &str, place: &Place, input: &Json) {
        if let Some(pid) = place.pid {
            self.sessions().retain(|s| s.get("id").str() == Some(id) || s.get("pid").int() != Some(pid));
        }
        let s = self.session(id);
        if let Some(pid) = place.pid
            && s.get("pid").int() != Some(pid)
        {
            s.set("pid", pid);
            s.remove("window");
            if let Some(w) = window_of(pid) {
                s.set("window", w);
            }
        }
        // Inside herdr, FILI_TERM_SESSION is the one the herdr server was started from: not this session's
        match (&place.herdr, place.term) {
            (Some(pane), _) => s.set("herdr", pane.as_str()),
            (None, Some(term)) => s.set("term", term),
            (None, None) => {}
        }
        if let Some(t) = input.get("transcript_path").str().and_then(title_of) {
            s.set("title", t.as_str());
        }
    }

    // Removes the sessions whose agent died, sorts (most recent first) and rewrites the file if it changed
    fn save(&mut self) {
        let day = now() - 86400;
        let s = self.sessions();
        s.retain(|s| match s.get("pid").int() {
            Some(p) => alive(p),
            None => s.get("updated").int().unwrap_or(0) > day,
        });
        s.sort_by_key(|s| -s.get("updated").int().unwrap_or(0));
        let text = format!("{}\n", self.state);
        if text != self.old {
            // Rewritten in place (the bar watches this file); a half-written read is ignored by BarState
            let _ = fs::write(&self.path, &text);
            self.old = text;
        }
    }
}

// Where the agent that calls us runs
#[derive(Default)]
struct Place {
    pid: Option<i64>,
    term: Option<i64>,
    herdr: Option<String>,
}

impl Place {
    fn here() -> Place {
        Place {
            pid: agent_pid(),
            term: env::var("FILI_TERM_SESSION").ok().and_then(|v| v.parse().ok()),
            herdr: env::var("HERDR_PANE_ID").ok().filter(|v| !v.is_empty()),
        }
    }
}

// ───── hooks ─────

struct Notice {
    id: String,
    urgency: &'static str,
    summary: String,
    body: String,
}

// Summary of the "needs you" notification: it carries the project so that the right bubble is closed afterwards
fn waiting_summary(cwd: &str) -> String {
    format!("{} · {}", tr("Claude Code needs you"), project(cwd))
}

// Closes the bubble (fili-shell notification dismiss) once the request is settled: granted, refused, answered in the terminal
fn dismiss_waiting(cwd: &str) {
    let _ = Command::new("fili-shell")
        .args(["notification", "dismiss", &waiting_summary(cwd)])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

fn project(cwd: &str) -> String {
    Path::new(cwd).file_name().map_or_else(|| "~".into(), |n| n.to_string_lossy().into_owned())
}

// Applies a hook event to the state; focused: window that has the focus (requested only when needed)
fn apply_hook(st: &mut Store, input: &Json, place: &Place, t: i64, focused: impl Fn() -> Option<Focused>) -> Option<Notice> {
    let id = input.get("session_id").str()?.to_string();
    let event = input.get("hook_event_name").str().unwrap_or("");
    let cwd = input.get("cwd").str().unwrap_or("").to_string();
    if event == "SessionEnd" {
        st.sessions().retain(|s| s.get("id").str() != Some(&id));
        return None;
    }
    if event == "Notification"
        && !matches!(input.get("notification_type").str(), Some("permission_prompt" | "elicitation_dialog"))
    {
        return None;
    }
    st.locate(&id, place, input);
    let s = st.session(&id);
    if !cwd.is_empty() {
        s.set("cwd", cwd.as_str());
    }
    let set = |s: &mut Json, state: &str, attention: bool, message: &str| {
        s.set("state", state);
        s.set("attention", attention);
        s.set("message", message);
        s.set("updated", t);
    };
    match event {
        "SessionStart" => {
            set(s, "idle", false, "");
            s.set("started", t);
        }
        "UserPromptSubmit" => set(s, "working", false, ""),
        // Permission granted (or unneeded): working again; unchanged otherwise (nothing to write)
        "PostToolUse" if s.get("state").str() != Some("working") => set(s, "working", false, ""),
        "Notification" => {
            let msg = input.get("message").str().unwrap_or("").to_string();
            // The user is looking at the session: calm icon, no notification
            let watched = watched(s, focused().as_ref());
            set(s, "waiting", !watched, &msg);
            if !watched {
                let body = if msg.is_empty() { tr("A question is waiting").to_string() } else { msg };
                return Some(Notice {
                    id,
                    urgency: "critical",
                    summary: waiting_summary(&cwd),
                    body: format!("{body} ({})", project(&cwd)),
                });
            }
        }
        "Stop" => {
            if watched(s, focused().as_ref()) {
                set(s, "idle", false, "");
            } else {
                set(s, "done", true, "");
                let name = project(s.get("cwd").str().unwrap_or(&cwd));
                return Some(Notice {
                    id,
                    urgency: "normal",
                    summary: tr("Claude Code has finished").into(),
                    body: trf("Your turn (%1)", &[&name]),
                });
            }
        }
        _ => {}
    }
    None
}

// Notification; its click gives the focus to the window of the session (notify-send waits for the answer, detached)
fn notify(n: &Notice) {
    let exe = env::current_exe().map_or_else(|_| "fili-ai-session".into(), |p| p.to_string_lossy().into_owned());
    let _ = Command::new("setsid")
        .args(["-f", "sh", "-c"])
        .arg(r#"r="$(notify-send -a fili-ai -u "$2" -A default="$5" "$3" "$4")" && [ "$r" = default ] && exec "$0" focus "$1""#)
        .args([exe.as_str(), &n.id, n.urgency, &n.summary, &n.body, tr("Open")])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

// ───── status line ─────

// Notes context, cost, model and plan limits (kept after the session, time of the reading updated when
// they change or every 5 min)
fn apply_status(st: &mut Store, input: &Json, place: &Place, t: i64) {
    let Some(id) = input.get("session_id").str() else { return };
    st.locate(id, place, input);
    let s = st.session(id);
    for (key, path) in [
        ("model", &["model", "display_name"][..]),
        ("ctx", &["context_window", "used_percentage"]),
        ("ctxSize", &["context_window", "context_window_size"]),
        ("cost", &["cost", "total_cost_usd"]),
    ] {
        let v = input.path(path);
        if !v.is_null() {
            s.set(key, v);
        }
    }
    if s.get("cwd").str().unwrap_or("").is_empty()
        && let Some(d) = input.path(&["workspace", "current_dir"]).str()
    {
        s.set("cwd", d);
    }
    if s.get("updated").is_null() {
        s.set("updated", t);
    }
    apply_limits(st, input.get("rate_limits"), t);
}

// The plan limits are shared by every session, but each one only knows them as of its own last answer, and may send only
// one of the two windows: merged window by window, an older reading never replaces a newer one (the usage only grows
// until the window resets)
fn apply_limits(st: &mut Store, rl: &Json, t: i64) {
    // A copy: `st` is borrowed again below, the limits go back with set()
    let mut limits = st.state.get("limits").clone();
    if limits.is_null() {
        limits = Json::obj();
    }
    let (mut read, mut changed) = (false, false);
    for key in ["five_hour", "seven_day"] {
        let new = rl.get(key);
        let Some(used) = new.get("used_percentage").num() else { continue };
        let old = limits.get(key);
        let (reset, old_reset) = (new.get("resets_at").int().unwrap_or(0), old.get("resets_at").int().unwrap_or(0));
        if reset < old_reset || (reset == old_reset && old.get("used_percentage").num().is_some_and(|u| used < u)) {
            continue;
        }
        read = true;
        if old != new {
            limits.set(key, new);
            changed = true;
        }
    }
    if changed || (read && t - limits.get("seen").int().unwrap_or(0) >= 300) {
        limits.set("seen", t);
        st.state.set("limits", &limits);
    }
}

// Git branch of the folder (read from .git/HEAD, without running git), else the abbreviated commit
fn branch(dir: &str) -> Option<String> {
    let mut d = Path::new(dir);
    loop {
        let g = d.join(".git");
        let gitdir = if g.is_file() {
            // Worktree ou sous-module: "gitdir: CHEMIN"
            let p = fs::read_to_string(&g).ok()?.strip_prefix("gitdir:")?.trim().to_string();
            d.join(p)
        } else {
            g
        };
        if let Ok(head) = fs::read_to_string(gitdir.join("HEAD")) {
            let head = head.trim();
            return Some(match head.strip_prefix("ref: refs/heads/") {
                Some(b) => b.to_string(),
                None => head.chars().take(7).collect(),
            });
        }
        d = d.parent()?;
    }
}

// Token counts, far below 2^52: rounding to thousands loses nothing that shows
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
fn kilo(n: i64) -> String {
    if n >= 1000 { format!("{}k", (n as f64 / 1000.0).round() as i64) } else { n.to_string() }
}

// Status line: model, effort, folder, branch, context fill (10-cell bar)
fn status_line(input: &Json) -> String {
    let model = input.path(&["model", "display_name"]).str().unwrap_or("?");
    let effort = input.path(&["effort", "level"]).str().unwrap_or("");
    let dir = input.path(&["workspace", "current_dir"]).str().or(input.get("cwd").str()).unwrap_or(".");
    let size = input.path(&["context_window", "context_window_size"]).int().unwrap_or(200_000);
    let pct = input.path(&["context_window", "used_percentage"]).int().unwrap_or(0).max(0);
    let used = size * pct / 100;
    let color = if pct >= 80 {
        31
    } else if pct >= 50 {
        33
    } else {
        32
    };
    let filled = usize::try_from((pct / 10).min(10)).unwrap_or(0);
    let bar = "█".repeat(filled) + &"░".repeat(10 - filled);
    let home = env::var("HOME").unwrap_or_default();
    let shown = match dir.strip_prefix(&home) {
        Some(rest) if !home.is_empty() => format!("~{rest}"),
        _ => dir.to_string(),
    };
    let sep = " \x1b[90m│\x1b[0m ";
    let mut out = format!("\x1b[36m{model}\x1b[0m");
    if !effort.is_empty() {
        let _ = write!(out, " \x1b[33m{effort}\x1b[0m");
    }
    let _ = write!(out, "{sep}\x1b[34m{shown}\x1b[0m");
    if let Some(b) = branch(dir) {
        let _ = write!(out, "{sep}\x1b[35m {b}\x1b[0m");
    }
    let _ = write!(out, "{sep}\x1b[{color}m{bar} {pct}%\x1b[0m \x1b[90m({}/{})\x1b[0m", kilo(used), kilo(size));
    out
}

// ───── click on the bar ─────

// Whether a click can reach the session
fn reachable(s: &Json) -> bool {
    !s.get("window").is_null() || !s.get("term").is_null() || !s.get("herdr").is_null()
}

// Session to show: the requested ID, else the ones that wait first then the most recent; the one being looked at hands
// over to the next
fn pick(state: &Json, want: Option<&str>, focused: Option<&Focused>) -> Option<Json> {
    let Json::Arr(all) = state.get("sessions") else { return None };
    let with: Vec<&Json> = all.iter().filter(|s| reachable(s)).collect();
    let order: Vec<&Json> = with
        .iter()
        .filter(|s| s.get("attention").truthy())
        .chain(with.iter().filter(|s| !s.get("attention").truthy()))
        .copied()
        .collect();
    let chosen = match want {
        Some(id) => order.iter().find(|s| s.get("id").str() == Some(id)).copied(),
        None => match order.iter().position(|s| watched(s, focused)) {
            Some(i) => order.get((i + 1) % order.len()).copied(),
            None => order.first().copied(),
        },
    }?;
    Some(chosen.clone())
}

fn quiet(program: &str, args: &[&str]) -> bool {
    Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

// Brings the session on screen. A terminal with tabs does it itself (its tab, then its window); else its niri window
fn show(s: &Json) {
    if let Some(pane) = s.get("herdr").str() {
        // herdr may run in an ordinary tab, which show-pane does not know: its window is focused below in every case (a
        // window mirroring herdr takes the focus back right after)
        quiet("herdr", &["agent", "focus", pane]);
        quiet("fili-term", &["ctl", "show-pane", pane]);
    } else if let Some(term) = s.get("term").int()
        && quiet("fili-term", &["ctl", "show-session", &term.to_string()])
    {
        return;
    }
    // Plain terminal, or an Aéroport that cannot be asked: the window showing that title, else the one of the process
    let title = s.get("title").str();
    let by_title = niri("\"Windows\"").and_then(|r| match r.get("Windows") {
        Json::Arr(a) => a.iter().find(|w| w.get("title").str().map(bare) == title && title.is_some())?.get("id").int(),
        _ => None,
    });
    if let Some(win) = by_title.or_else(|| s.get("pid").int().and_then(window_of)) {
        niri(&format!("{{\"Action\":{{\"FocusWindow\":{{\"id\":{win}}}}}}}"));
    }
}

fn seen(st: &mut Store, id: &str) {
    if let Some(s) = st.find(id) {
        s.set("attention", false);
        if s.get("state").str() == Some("done") {
            s.set("state", "idle");
        }
    }
}

fn launch() {
    let _ = Command::new("setsid")
        .args(["-f", "foot", "-e", "bash", "-lc", "exec ~/.local/bin/fili-ai"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

fn stdin_json() -> Json {
    let mut s = String::new();
    let _ = std::io::stdin().read_to_string(&mut s);
    Json::parse(s.trim()).unwrap_or(Json::Null)
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("hook") => {
            // Sessions of the fili-ai drawer (fili-ai-daemon sets FILI_AGENT_IA): the drawer shows the state itself, neither module
            // nor notification
            if env::var_os("FILI_AGENT_IA").is_some() {
                return;
            }
            let input = stdin_json();
            let mut st = Store::open();
            let was_waiting = input.get("session_id").str().and_then(|id| st.find(id)).is_some_and(|s| s.get("state").str() == Some("waiting"));
            let notice = apply_hook(&mut st, &input, &Place::here(), now(), focused_window);
            st.save();
            let event = input.get("hook_event_name").str().unwrap_or("");
            if was_waiting && matches!(event, "PostToolUse" | "UserPromptSubmit" | "Stop" | "SessionEnd") {
                dismiss_waiting(input.get("cwd").str().unwrap_or(""));
            }
            drop(st);
            if let Some(n) = notice {
                notify(&n);
            }
        }
        Some("statusline") => {
            let input = stdin_json();
            {
                let mut st = Store::open();
                apply_status(&mut st, &input, &Place::here(), now());
                st.save();
            }
            print!("{}", status_line(&input));
        }
        Some("focus") => {
            let want = args.get(1).map(String::as_str);
            let mut st = Store::open();
            st.save();
            match pick(&st.state, want, focused_window().as_ref()) {
                Some(s) => {
                    seen(&mut st, s.get("id").str().unwrap_or(""));
                    st.save();
                    drop(st);
                    show(&s);
                }
                None if want.is_none() => launch(),
                None => {}
            }
        }
        Some("new") => launch(),
        Some("seen") if args.len() > 1 => {
            let mut st = Store::open();
            seen(&mut st, &args[1]);
            st.save();
        }
        _ => {
            eprintln!("usage: fili-ai-session hook|statusline|focus [ID]|new|seen ID");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store(state: &str) -> Store {
        let dir = env::temp_dir().join(format!("fili-ai-test-{}-{}", std::process::id(), now()));
        fs::create_dir_all(&dir).unwrap();
        Store {
            path: dir.join("state.json"),
            _lock: File::create(dir.join("lock")).unwrap(),
            old: String::new(),
            state: Json::parse(state).unwrap(),
        }
    }
    fn win(id: i64, title: &str) -> Focused {
        Focused { id, title: title.into() }
    }
    fn hook(st: &mut Store, s: &str, focused: Option<i64>) -> Option<Notice> {
        apply_hook(st, &Json::parse(s).unwrap(), &Place::default(), 100, || focused.map(|id| win(id, "")))
    }
    fn state_of(st: &mut Store, id: &str) -> (String, bool) {
        let s = st.find(id).unwrap();
        (s.get("state").str().unwrap().to_string(), s.get("attention").truthy())
    }

    #[test]
    fn waiting_then_working() {
        let mut st = store(r#"{"sessions":[{"id":"a","pid":1,"window":7,"state":"working"}]}"#);
        let n = hook(
            &mut st,
            r#"{"hook_event_name":"Notification","session_id":"a","notification_type":"permission_prompt","message":"Bash?","cwd":"/x/proj"}"#,
            Some(3),
        );
        assert_eq!(n.map(|n| n.body), Some("Bash? (proj)".into()));
        assert_eq!(state_of(&mut st, "a"), ("waiting".into(), true));
        assert!(hook(&mut st, r#"{"hook_event_name":"PostToolUse","session_id":"a"}"#, None).is_none());
        assert_eq!(state_of(&mut st, "a"), ("working".into(), false));
    }

    #[test]
    fn watched_session_stays_calm() {
        let mut st = store(r#"{"sessions":[{"id":"a","pid":1,"window":7,"state":"working"}]}"#);
        let n = hook(
            &mut st,
            r#"{"hook_event_name":"Notification","session_id":"a","notification_type":"permission_prompt"}"#,
            Some(7),
        );
        assert!(n.is_none());
        assert_eq!(state_of(&mut st, "a"), ("waiting".into(), false));
        assert!(hook(&mut st, r#"{"hook_event_name":"Stop","session_id":"a"}"#, Some(7)).is_none());
        assert_eq!(state_of(&mut st, "a"), ("idle".into(), false));
        assert!(hook(&mut st, r#"{"hook_event_name":"Stop","session_id":"a"}"#, Some(3)).is_some());
        assert_eq!(state_of(&mut st, "a"), ("done".into(), true));
        assert!(
            hook(&mut st, r#"{"hook_event_name":"Notification","session_id":"a","notification_type":"idle_prompt"}"#, None)
                .is_none()
        );
        hook(&mut st, r#"{"hook_event_name":"SessionEnd","session_id":"a"}"#, None);
        assert!(st.find("a").is_none());
    }

    #[test]
    fn status_keeps_limits() {
        let mut st = store(r#"{"sessions":[{"id":"a","pid":1,"window":7}]}"#);
        let input = Json::parse(r#"{"session_id":"a","model":{"display_name":"Opus"},"context_window":{"used_percentage":42.5},"cost":{"total_cost_usd":1.5},"rate_limits":{"five_hour":{"used_percentage":34,"resets_at":5}}}"#).unwrap();
        apply_status(&mut st, &input, &Place::default(), 1000);
        apply_status(&mut st, &input, &Place::default(), 1100);
        assert_eq!(st.state.path(&["limits", "seen"]).int(), Some(1000));
        apply_status(&mut st, &input, &Place::default(), 1300);
        assert_eq!(st.state.path(&["limits", "seen"]).int(), Some(1300));
        let s = st.find("a").unwrap();
        assert_eq!((s.get("model").str(), s.get("ctx").num(), s.get("cost").num()), (Some("Opus"), Some(42.5), Some(1.5)));
    }

    #[test]
    fn pick_order() {
        let st =
            Json::parse(r#"{"sessions":[{"id":"a","window":1},{"id":"b","term":2,"title":"B","attention":true},{"id":"c"}]}"#)
                .unwrap();
        let id = |want, f: Option<Focused>| pick(&st, want, f.as_ref()).and_then(|s| s.get("id").str().map(String::from));
        assert_eq!(id(None, None), Some("b".into()));
        assert_eq!(id(None, Some(win(9, "◐ B"))), Some("a".into()));
        assert_eq!(id(None, Some(win(1, ""))), Some("b".into()));
        assert_eq!(id(Some("c"), None), None);
        assert_eq!(pick(&Json::parse(r#"{"sessions":[]}"#).unwrap(), None, None).map(|_| ()), None);
    }

    #[test]
    fn other_tab_of_the_window_is_not_watched() {
        let s = Json::parse(r#"{"window":7,"term":3,"title":"Fix the bar"}"#).unwrap();
        assert!(watched(&s, Some(&win(7, "✳ Fix the bar"))));
        assert!(!watched(&s, Some(&win(7, "photocraft"))));
    }

    #[test]
    fn one_session_per_process() {
        let mut st = store(r#"{"sessions":[{"id":"old","pid":42},{"id":"other","pid":43}]}"#);
        let place = Place { pid: Some(42), term: Some(5), herdr: None };
        apply_status(&mut st, &Json::parse(r#"{"session_id":"new"}"#).unwrap(), &place, 100);
        assert!(st.find("old").is_none() && st.find("other").is_some());
        assert_eq!(st.find("new").unwrap().get("term").int(), Some(5));
    }

    #[test]
    fn title_from_the_transcript() {
        let path = env::temp_dir().join(format!("fili-ai-title-{}.jsonl", std::process::id()));
        fs::write(&path, "{\"type\":\"ai-title\",\"aiTitle\":\"First\"}\n{\"type\":\"ai-title\",\"aiTitle\":\"Last\"}\n").unwrap();
        assert_eq!(title_of(path.to_str().unwrap()), Some("Last".into()));
        let _ = fs::remove_file(path);
    }

    #[test]
    fn stale_or_partial_limits_do_not_erase() {
        let mut st = store(r#"{"sessions":[]}"#);
        let limits = |s: &str| Json::parse(s).unwrap();
        apply_limits(&mut st, &limits(r#"{"five_hour":{"used_percentage":30,"resets_at":50},"seven_day":{"used_percentage":40,"resets_at":90}}"#), 1000);
        apply_limits(&mut st, &limits(r"{}"), 2000);
        apply_limits(&mut st, &limits(r#"{"five_hour":{"used_percentage":10,"resets_at":50}}"#), 2000);
        apply_limits(&mut st, &limits(r#"{"five_hour":{"used_percentage":99,"resets_at":20}}"#), 2000);
        assert_eq!(st.state.path(&["limits", "five_hour", "used_percentage"]).num(), Some(30.0));
        assert_eq!(st.state.path(&["limits", "seven_day", "used_percentage"]).num(), Some(40.0));
        apply_limits(&mut st, &limits(r#"{"five_hour":{"used_percentage":2,"resets_at":70}}"#), 3000);
        assert_eq!(st.state.path(&["limits", "five_hour", "used_percentage"]).num(), Some(2.0));
    }

    #[test]
    fn line() {
        let l = status_line(&Json::parse(r#"{"model":{"display_name":"Opus"},"workspace":{"current_dir":"/"},"context_window":{"used_percentage":55.9,"context_window_size":200000}}"#).unwrap());
        assert!(l.contains("Opus") && l.contains("\x1b[33m█████░░░░░ 55%") && l.contains("(110k/200k)"), "{l:?}");
    }
}
