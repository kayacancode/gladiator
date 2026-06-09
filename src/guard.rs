//! Config guard — for agents that reboot and lose their config.
//! Snapshot a known-good config, detect loss/drift after a restart, and restore it.

use crate::store;
use crate::transparency;
use std::fs;
use std::path::PathBuf;

pub fn snapshots_dir() -> PathBuf {
    store::home().join("snapshots")
}

fn snap_path(agent: &str) -> PathBuf {
    snapshots_dir().join(format!("{}.snap", agent))
}

/// FNV-1a 64-bit — not crypto, just fast change detection.
pub fn hash(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

pub enum GuardState {
    NoConfigPath, // agent registered without --config
    NoSnapshot,   // nothing captured yet
    Lost,         // config missing/empty but we have a snapshot (reboot wiped it)
    Drift,        // differs from the snapshot
    Ok,           // matches the snapshot
}

pub fn state_label(s: &GuardState) -> &'static str {
    match s {
        GuardState::NoConfigPath => "no-config",
        GuardState::NoSnapshot => "no-snapshot",
        GuardState::Lost => "LOST",
        GuardState::Drift => "DRIFT",
        GuardState::Ok => "ok",
    }
}

/// True for states that warrant an alert (and are auto-restorable for Lost).
pub fn is_problem(s: &GuardState) -> bool {
    matches!(s, GuardState::Lost | GuardState::Drift)
}

pub fn snapshot(agent: &str) -> Result<(), String> {
    let a = store::find_agent(agent).ok_or_else(|| format!("no such agent '{}'", agent))?;
    if a.config.is_empty() {
        return Err(format!("agent '{}' has no --config path registered", agent));
    }
    let content = transparency::guarded_read(&a.config)?;
    fs::create_dir_all(snapshots_dir()).map_err(|e| e.to_string())?;
    fs::write(snap_path(agent), &content).map_err(|e| e.to_string())?;
    transparency::record(
        "SNAPSHOT",
        &a.config,
        &format!("agent={} hash={:016x} bytes={}", agent, hash(&content), content.len()),
    );
    Ok(())
}

pub fn check(agent: &str) -> (GuardState, String) {
    let a = match store::find_agent(agent) {
        Some(a) => a,
        None => return (GuardState::NoConfigPath, "no such agent".into()),
    };
    if a.config.is_empty() {
        return (GuardState::NoConfigPath, "no --config registered".into());
    }
    let snap = snap_path(agent);
    if !snap.exists() {
        return (
            GuardState::NoSnapshot,
            "no snapshot -- run `gladiator guard snapshot`".into(),
        );
    }
    let snap_content = fs::read_to_string(&snap).unwrap_or_default();
    let current = match fs::metadata(store::expand(&a.config)) {
        Ok(m) if m.len() == 0 => {
            return (GuardState::Lost, "config file is empty (reboot may have wiped it)".into())
        }
        Ok(_) => transparency::guarded_read(&a.config).unwrap_or_default(),
        Err(_) => {
            return (GuardState::Lost, "config file missing (reboot may have wiped it)".into())
        }
    };
    if hash(&current) != hash(&snap_content) {
        (
            GuardState::Drift,
            format!("config differs from snapshot ({} vs {} bytes)", current.len(), snap_content.len()),
        )
    } else {
        (GuardState::Ok, "matches snapshot".into())
    }
}

pub fn restore(agent: &str) -> Result<usize, String> {
    let a = store::find_agent(agent).ok_or_else(|| format!("no such agent '{}'", agent))?;
    if a.config.is_empty() {
        return Err("no --config registered".into());
    }
    let snap = snap_path(agent);
    if !snap.exists() {
        return Err("no snapshot to restore from".into());
    }
    let content = fs::read_to_string(&snap).map_err(|e| e.to_string())?;
    fs::write(store::expand(&a.config), &content).map_err(|e| e.to_string())?;
    transparency::record(
        "RESTORE",
        &a.config,
        &format!("agent={} restored {} bytes", agent, content.len()),
    );
    Ok(content.len())
}
