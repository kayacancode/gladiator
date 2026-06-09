//! Discovery helpers — figure out what an agent (e.g. an OpenClaw agent) exposes, so you can
//! hook Gladiator onto it WITHOUT knowing its internals or changing its code. Read-only.

use crate::store;
use crate::timeutil;
use std::fs;
use std::process::Command;

pub struct Candidate {
    pub path: String,
    pub bytes: u64,
    pub age_secs: u64,
    pub kind: &'static str, // "log" | "config" | "transcript"
}

fn classify(name: &str) -> &'static str {
    if name.ends_with(".jsonl") || name.contains("transcript") || name.contains("history") {
        return "transcript";
    }
    if name.ends_with(".log") || name.contains("log") {
        return "log";
    }
    if name.ends_with(".json")
        || name.ends_with(".yaml")
        || name.ends_with(".yml")
        || name.ends_with(".toml")
        || name.contains("config")
        || name.contains("settings")
    {
        return "config";
    }
    ""
}

/// Scan a working directory for log/config/transcript-like files, freshest first.
pub fn scan_dir(dir: &str) -> Vec<Candidate> {
    let mut out = Vec::new();
    let entries = match fs::read_dir(store::expand(dir)) {
        Ok(e) => e,
        Err(_) => return out,
    };
    let now = timeutil::now_epoch();
    for e in entries.flatten() {
        let path = e.path();
        if !path.is_file() {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_lowercase();
        let kind = classify(&name);
        if kind.is_empty() {
            continue;
        }
        let meta = match e.metadata() {
            Ok(m) => m,
            Err(_) => continue,
        };
        let modified = meta
            .modified()
            .ok()
            .and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        out.push(Candidate {
            path: path.display().to_string(),
            bytes: meta.len(),
            age_secs: now.saturating_sub(modified),
            kind,
        });
    }
    out.sort_by_key(|c| c.age_secs);
    out
}

/// Best-effort: find running processes whose name matches `needle` (via `ps`).
pub fn find_processes(needle: &str) -> Vec<String> {
    let mut hits = Vec::new();
    if let Ok(o) = Command::new("ps").args(["-axo", "pid=,comm="]).output() {
        let text = String::from_utf8_lossy(&o.stdout);
        let n = needle.to_lowercase();
        for line in text.lines() {
            if line.to_lowercase().contains(&n) {
                hits.push(line.trim().to_string());
            }
        }
    }
    hits
}

pub fn human_age(secs: u64) -> String {
    if secs < 90 {
        format!("{}s ago", secs)
    } else if secs < 5400 {
        format!("{}m ago", secs / 60)
    } else if secs < 172800 {
        format!("{}h ago", secs / 3600)
    } else {
        format!("{}d ago", secs / 86400)
    }
}
