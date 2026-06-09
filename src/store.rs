//! On-disk state for Gladiator. Plain TSV under ~/.gladiator — no database, no serde, no deps.
//!   config.tsv    name<TAB>log<TAB>config<TAB>provider<TAB>budget
//!   manifest.tsv  line 1 = approved=true|false, then one approved path per line
//!   access.log    iso<TAB>action<TAB>target<TAB>detail  (transparency log)
//!   usage.tsv     epoch<TAB>date<TAB>agent<TAB>tokens

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

pub fn home() -> PathBuf {
    if let Ok(h) = std::env::var("GLADIATOR_HOME") {
        return PathBuf::from(h);
    }
    let base = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    Path::new(&base).join(".gladiator")
}

pub fn ensure_home() {
    let _ = fs::create_dir_all(home());
}

pub fn config_path() -> PathBuf {
    home().join("config.tsv")
}
pub fn manifest_path() -> PathBuf {
    home().join("manifest.tsv")
}
pub fn access_log() -> PathBuf {
    home().join("access.log")
}
pub fn usage_path() -> PathBuf {
    home().join("usage.tsv")
}

#[derive(Clone)]
pub struct Agent {
    pub name: String,
    pub log: String,
    pub config: String,
    pub provider: String,
    pub budget: Option<u64>,
    pub kind: String, // runtime preset, e.g. "openclaw" (empty = generic)
}

pub fn load_agents() -> Vec<Agent> {
    let mut out = Vec::new();
    if let Ok(text) = fs::read_to_string(config_path()) {
        for line in text.lines() {
            if line.trim().is_empty() {
                continue;
            }
            let f: Vec<&str> = line.split('\t').collect();
            if f.len() < 5 {
                continue;
            }
            let budget = if f[4].is_empty() {
                None
            } else {
                f[4].parse::<u64>().ok()
            };
            out.push(Agent {
                name: f[0].into(),
                log: f[1].into(),
                config: f[2].into(),
                provider: f[3].into(),
                budget,
                kind: f.get(5).map(|s| s.to_string()).unwrap_or_default(),
            });
        }
    }
    out
}

pub fn save_agents(agents: &[Agent]) {
    ensure_home();
    let mut s = String::new();
    for a in agents {
        let b = a.budget.map(|x| x.to_string()).unwrap_or_default();
        s.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\t{}\n",
            a.name, a.log, a.config, a.provider, b, a.kind
        ));
    }
    let _ = fs::write(config_path(), s);
}

pub fn find_agent(name: &str) -> Option<Agent> {
    load_agents().into_iter().find(|a| a.name == name)
}

pub fn load_manifest() -> (bool, Vec<String>) {
    let mut approved = false;
    let mut paths = Vec::new();
    if let Ok(text) = fs::read_to_string(manifest_path()) {
        for (i, line) in text.lines().enumerate() {
            if i == 0 {
                approved = line.trim() == "approved=true";
                continue;
            }
            let l = line.trim();
            if !l.is_empty() {
                paths.push(l.to_string());
            }
        }
    }
    (approved, paths)
}

pub fn save_manifest(approved: bool, paths: &[String]) {
    ensure_home();
    let mut s = String::new();
    s.push_str(if approved { "approved=true\n" } else { "approved=false\n" });
    for p in paths {
        s.push_str(p);
        s.push('\n');
    }
    let _ = fs::write(manifest_path(), s);
}

pub fn is_initialized() -> bool {
    config_path().exists() && load_manifest().0
}

pub fn append_line(path: &Path, line: &str) {
    ensure_home();
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{}", line);
    }
}

pub fn notify_path() -> PathBuf {
    home().join("notify.tsv")
}
pub fn alert_state_path() -> PathBuf {
    home().join("alertstate.tsv")
}

pub struct Notify {
    pub token: String,
    pub chat: String,
}

pub fn load_notify() -> Option<Notify> {
    let mut token = String::new();
    let mut chat = String::new();
    if let Ok(text) = fs::read_to_string(notify_path()) {
        for line in text.lines() {
            if let Some(v) = line.strip_prefix("token=") {
                token = v.trim().to_string();
            } else if let Some(v) = line.strip_prefix("chat=") {
                chat = v.trim().to_string();
            }
        }
    }
    if !token.is_empty() && !chat.is_empty() {
        Some(Notify { token, chat })
    } else {
        None
    }
}

pub fn save_notify(token: &str, chat: &str) {
    ensure_home();
    let _ = fs::write(notify_path(), format!("token={}\nchat={}\n", token, chat));
}

/// Per-agent last-alerted signature, so the daemon only notifies on a change (no spam).
pub fn load_alert_state() -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    if let Ok(text) = fs::read_to_string(alert_state_path()) {
        for line in text.lines() {
            let f: Vec<&str> = line.split('\t').collect();
            if f.len() >= 2 {
                map.insert(f[0].to_string(), f[1].to_string());
            }
        }
    }
    map
}

pub fn save_alert_state(map: &std::collections::HashMap<String, String>) {
    ensure_home();
    let mut s = String::new();
    for (k, v) in map {
        s.push_str(&format!("{}\t{}\n", k, v));
    }
    let _ = fs::write(alert_state_path(), s);
}

/// Expand a leading ~/ to $HOME.
pub fn expand(p: &str) -> String {
    if let Some(rest) = p.strip_prefix("~/") {
        if let Ok(h) = std::env::var("HOME") {
            return format!("{}/{}", h, rest);
        }
    }
    p.to_string()
}
