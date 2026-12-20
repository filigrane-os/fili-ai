// fili-ai-window: the window of Lia, the assistant of Filigrane (drawer on the right edge, layer-shell).
// The daemon (fili-ai-daemon) keeps the sessions; this window shows them and sends the messages.
use fili_ui as _;

mod ctl;
mod i18n;
mod icons;
mod logs;
// The cxx-qt bridge: its generated glue is unsafe by nature (cxx-qt-build accepts no attribute on the bridge itself, hence
// on the module); the hand-written code of the file has no unsafe block. The generated constructor returns a Box.
#[allow(unsafe_code, clippy::unnecessary_box_returns)]
mod link;
mod theme;
// The FFI calls without a safe wrapper (libc, a Qt symbol): the only unsafe code outside the cxx-qt bridge
#[allow(unsafe_code)]
mod sys;

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QString, QUrl};

pub fn ui_socket() -> String {
    format!("{}/fili-ai/ui.sock", std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into()))
}

// The command of a command line: the arguments but the flags, on one line; "show" when there are none
pub fn command_of(args: &[String]) -> String {
    let words: Vec<&str> = args.iter().map(String::as_str).filter(|a| !a.starts_with("--")).collect();
    if words.is_empty() { "show".into() } else { words.join(" ").split_whitespace().collect::<Vec<_>>().join(" ") }
}

// A variable Qt reads at start-up. Only called while the process has a single thread (before logs::init and Qt).
#[allow(unsafe_code)]
fn set_env_before_threads(key: &str, value: &str) {
    // SAFETY: no other thread exists yet, so nothing reads or writes the environment concurrently
    unsafe { std::env::set_var(key, value) };
}

fn main() {
    // `--test`: the tests of the conversation logic (qml/TestMain.qml), without a screen
    if std::env::args().nth(1).is_some_and(|a| a == "--test") {
        set_env_before_threads("QT_QPA_PLATFORM", "offscreen");
        let mut app = QGuiApplication::new();
        let mut engine = QQmlApplicationEngine::new();
        if let Some(engine) = engine.as_mut() {
            engine.load(&QUrl::from("qrc:/qt/qml/Fili/Ai/qml/TestMain.qml"));
        }
        if let Some(app) = app.as_mut() {
            std::process::exit(app.exec());
        }
        return;
    }
    // `fili-ai ctl ...`: the command line of the running window, before Qt
    if std::env::args().nth(1).is_some_and(|a| a == "ctl") {
        std::process::exit(ctl::run(&std::env::args().skip(2).collect::<Vec<_>>()));
    }
    if std::env::args().nth(1).is_some_and(|a| a == "-V" || a == "--version") {
        println!("fili-ai-window {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    // One window at a time: a running one takes the command (`toggle`, `here TEXT`...) and this process ends at once,
    // before Qt is loaded (Mod+Y must be quick)
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Ok(mut s) = std::os::unix::net::UnixStream::connect(ui_socket()) {
        use std::io::Write;
        if writeln!(s, "{}", command_of(&args)).is_ok() {
            return;
        }
    }
    // The drawer is a layer-shell surface (package layer-shell-qt), chosen before Qt starts. `--window`: a normal window
    // (tests, compositors without layer-shell)
    if !std::env::args().any(|a| a == "--window") && std::env::var_os("QT_WAYLAND_SHELL_INTEGRATION").is_none() {
        set_env_before_threads("QT_WAYLAND_SHELL_INTEGRATION", "layer-shell");
    }
    // The log of the window (Debug panel): ~/.local/state/filigrane/logs/fili-ai.log; panics and QML errors become incidents
    let incidents = !std::fs::read_to_string(theme::path()).unwrap_or_default().lines().any(|l| l.replace(' ', "") == "incidents=\"off\"");
    logs::init("fili-ai", "filigrane-os/fili-ai", option_env!("FILI_AI_GIT").unwrap_or(env!("CARGO_PKG_VERSION")), incidents);
    logs::capture_qt();
    let mut app = QGuiApplication::new();
    QGuiApplication::set_desktop_file_name(&QString::from("fili-ai"));
    let mut engine = QQmlApplicationEngine::new();
    if let Some(engine) = engine.as_mut() {
        engine.load(&QUrl::from("qrc:/qt/qml/Fili/Ai/qml/Main.qml"));
    }
    if let Some(app) = app.as_mut() {
        std::process::exit(app.exec());
    }
}

#[cfg(test)]
mod tests {
    use super::command_of;
    use std::fs;

    // A misspelled token does not fail at run time: the item just stays transparent
    #[test]
    fn every_theme_token_used_in_qml_is_defined() {
        let defined: Vec<String> = fs::read_to_string(env!("FILI_UI_THEME_QML"))
            .unwrap()
            .lines()
            .filter_map(|l| l.trim().strip_prefix("readonly property "))
            .filter_map(|l| Some(l.split(':').next()?.split_whitespace().last()?.to_string()))
            .chain(["alpha".to_string()])
            .collect();
        for entry in fs::read_dir(format!("{}/qml", env!("CARGO_MANIFEST_DIR"))).unwrap() {
            let path = entry.unwrap().path();
            let text = fs::read_to_string(&path).unwrap();
            for (i, _) in text.match_indices("FiliTheme.") {
                let name: String = text[i + 10..].chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
                assert!(defined.contains(&name), "{}: FiliTheme.{name} is not defined", path.display());
            }
        }
    }

    #[test]
    fn the_bar_module_calls_fili_ai_by_name() {
        // fili-ai is a package (/usr/bin): ~/.local/bin/fili-ai (FiliTheme.bin) only exists on a development machine, so
        // "Choose the agent" of the panel did nothing on an installed system
        for f in ["AgentModule.qml", "AgentPanel.qml"] {
            let qml = fs::read_to_string(format!("{}/shell/fili-bar/agent/{f}", env!("CARGO_MANIFEST_DIR"))).unwrap();
            assert!(!qml.contains("FiliTheme.bin + \"/fili-ai"), "{f} calls fili-ai through FiliTheme.bin");
        }
    }

    #[test]
    fn a_command_is_one_line_without_flags() {
        let v = |a: &[&str]| command_of(&a.iter().map(std::string::ToString::to_string).collect::<Vec<_>>());
        assert_eq!(v(&[]), "show");
        assert_eq!(v(&["--window"]), "show");
        assert_eq!(v(&["here", "two  words\nand more"]), "here two words and more");
    }
}
