//! Transparency layer — Gladiator's core guarantee.
//! Reads ONLY paths inside the user-approved manifest, and records every access to access.log.

use crate::store;
use crate::timeutil;
use std::fs;
use std::path::PathBuf;

fn canon(p: &str) -> PathBuf {
    let pb = PathBuf::from(store::expand(p));
    fs::canonicalize(&pb).unwrap_or(pb)
}

pub fn is_allowed(path: &str) -> bool {
    let target = canon(path);
    let (_, paths) = store::load_manifest();
    for base in paths {
        let b = canon(&base);
        if target == b || target.starts_with(&b) {
            return true;
        }
    }
    false
}

pub fn record(action: &str, target: &str, detail: &str) {
    let line = format!("{}\t{}\t{}\t{}", timeutil::now_iso(), action, target, detail);
    store::append_line(&store::access_log(), &line);
}

pub fn guarded_read(path: &str) -> Result<String, String> {
    if !is_allowed(path) {
        record("DENIED", path, "outside approved manifest");
        return Err(format!(
            "{} is not in the approved access manifest. Run `gladiator init`.",
            path
        ));
    }
    record("READ", path, "");
    fs::read_to_string(store::expand(path)).map_err(|e| e.to_string())
}

pub fn read_log(limit: usize) -> Vec<String> {
    if let Ok(text) = fs::read_to_string(store::access_log()) {
        let lines: Vec<String> = text.lines().map(|s| s.to_string()).collect();
        let start = lines.len().saturating_sub(limit);
        return lines[start..].to_vec();
    }
    Vec::new()
}
