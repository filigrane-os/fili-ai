// Theme of the window. The theme is read by the kit (fili_ui::theme): ~/.config/filigrane/fili-ai.toml over the
// shared theme.toml over the theme in use ([theme] base) over the reference.
use fili_ui::theme as kit;
use std::{env, path::PathBuf};

const APP: &str = "fili-ai";

pub fn path() -> PathBuf {
    let home = env::var("HOME").unwrap_or_default();
    let dir = env::var("XDG_CONFIG_HOME").unwrap_or_else(|_| format!("{home}/.config"));
    PathBuf::from(dir).join("filigrane/fili-ai.toml")
}

// Merged theme as JSON: {"dark": {key: value}, "light": {...}, "accents": {name: [4 colors]}}

fn state_dir() -> PathBuf {
    let state = env::var("XDG_STATE_HOME").unwrap_or_else(|_| format!("{}/.local/state", env::var("HOME").unwrap_or_default()));
    PathBuf::from(state).join("filigrane")
}

// Light mode: the state of `fili-theme` when there is one, else dark
pub fn read_light() -> bool {
    std::fs::read_to_string(state_dir().join("theme")).is_ok_and(|t| t.trim() == "light")
}

// Accent color (name), "default" by default
pub fn read_accent() -> String {
    std::fs::read_to_string(state_dir().join("accent")).map(|t| t.trim().to_string()).unwrap_or_else(|_| "default".into())
}

// What changes the look: modification times of the files read above, to notice an edit while the window is open
pub fn stamp() -> Vec<Option<std::time::SystemTime>> {
    [path(), global_path(), state_dir().join("theme"), state_dir().join("accent")]
        .iter()
        .map(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok())
        .collect()
}

pub fn global_path() -> PathBuf {
    kit::global_path()
}

// Theme merged by the kit's reader: the application's file over theme.toml over the theme in use ([theme] base)
// over the reference, as JSON
pub fn theme_json() -> String {
    kit::theme_json(Some(APP))
}
