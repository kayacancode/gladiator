//! Per-agent probes: heartbeat + log anomaly scan + budget, one pass each.

use crate::store::{self, Agent};
use crate::timeutil;
use crate::tokens::{self, Budget};
use crate::transparency;
use std::fs;

pub struct Heartbeat {
    pub alive: Option<bool>,
    pub note: String,
}

pub struct Finding {
    pub rule: String,
    pub message: String,
}

pub struct ProbeResult {
    pub agent: String,
    pub heartbeat: Heartbeat,
    pub anomalies: Vec<Finding>,
    pub budget: Budget,
}

/// Flag an agent whose log hasn't moved in this long (likely crashed or rebooted).
const STALE_SECS: u64 = 3 * 24 * 3600;

/// Known failure signatures, matched (case-insensitively) against log tails.
fn rules() -> Vec<(&'static str, Vec<&'static str>, &'static str)> {
    vec![
        (
            "provider",
            vec!["unauthorized", "invalid api key", "access denied", "401"],
            "provider/access error (cf. Anthropic->OpenAI breakage)",
        ),
        (
            "memory",
            vec!["forgot", "no context", "lost context", "starting over"],
            "possible memory drop on resumed task",
        ),
        (
            "crash",
            vec!["traceback", "fatal", "segfault", "killed", "panic"],
            "crash/restart",
        ),
        // --- proactiveness / error-locating signals (alert-only) ---
        (
            "waiting",
            vec!["waiting for user", "awaiting input", "asked the user", "need input", "blocked on"],
            "stalled waiting on user (not acting proactively)",
        ),
        (
            "retry",
            vec!["retrying", "retry attempt", "rate limit", "429", "backoff"],
            "retry / rate-limit pressure",
        ),
        (
            "tool",
            vec!["tool error", "command failed", "exit code 1", "exit status 1", "exception", "stack trace"],
            "tool/command failure",
        ),
        // --- security signals (motivated by the OpenClaw 0-days) ---
        (
            "secret",
            vec!["api key", "sk-", "secret_key", "bearer ", "password="],
            "possible API key / secret exposed in logs",
        ),
        (
            "injection",
            vec!["ignore previous instructions", "ignore all previous", "disregard the above", "prompt injection"],
            "possible prompt-injection attempt",
        ),
    ]
}

/// OpenClaw runs as a launchd/systemd daemon; ask its CLI whether the gateway is up.
/// Returns None if the `openclaw` CLI isn't on PATH (caller falls back to log staleness).
fn openclaw_gateway_alive() -> Option<bool> {
    match std::process::Command::new("openclaw")
        .args(["gateway", "status"])
        .output()
    {
        Ok(o) => {
            let mut s = String::from_utf8_lossy(&o.stdout).to_lowercase();
            s.push_str(&String::from_utf8_lossy(&o.stderr).to_lowercase());
            let down = s.contains("not running") || s.contains("stopped") || s.contains("offline");
            Some(o.status.success() && !down)
        }
        Err(_) => None,
    }
}

/// Detect a stuck/looping agent: the same non-trivial line repeated many times in the tail.
fn detect_loop(tail: &str) -> Option<String> {
    use std::collections::HashMap;
    let mut counts: HashMap<&str, u32> = HashMap::new();
    for l in tail.lines() {
        let t = l.trim();
        if t.len() < 8 {
            continue;
        }
        *counts.entry(t).or_insert(0) += 1;
    }
    counts
        .into_iter()
        .filter(|&(_, c)| c >= 5)
        .map(|(l, c)| (c, l))
        .max_by_key(|&(c, _)| c)
        .map(|(c, l)| {
            let snippet: String = l.chars().take(60).collect();
            format!("line repeated {}x (agent may be looping): {}", c, snippet)
        })
}

fn heartbeat(a: &Agent) -> Heartbeat {
    // OpenClaw preset: prefer the gateway daemon's own status over log staleness.
    if a.kind == "openclaw" {
        if let Some(alive) = openclaw_gateway_alive() {
            transparency::record("DAEMON", "openclaw gateway status", "");
            return Heartbeat {
                alive: Some(alive),
                note: if alive {
                    "openclaw gateway running".into()
                } else {
                    "openclaw gateway DOWN".into()
                },
            };
        }
        // CLI not found -> fall through to log-staleness heartbeat below.
    }
    if a.log.is_empty() {
        return Heartbeat {
            alive: None,
            note: "no log_path registered".into(),
        };
    }
    match fs::metadata(store::expand(&a.log)) {
        Ok(meta) => {
            transparency::record("STAT", &a.log, "");
            let modified = meta
                .modified()
                .ok()
                .and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let age = timeutil::now_epoch().saturating_sub(modified);
            if age > STALE_SECS {
                Heartbeat {
                    alive: Some(false),
                    note: format!("stale: no log write in {}h", age / 3600),
                }
            } else {
                Heartbeat {
                    alive: Some(true),
                    note: format!("last write {}m ago", age / 60),
                }
            }
        }
        Err(_) => Heartbeat {
            alive: Some(false),
            note: "log file missing".into(),
        },
    }
}

fn scan_log(a: &Agent) -> Vec<Finding> {
    if a.log.is_empty() || !transparency::is_allowed(&a.log) {
        return Vec::new();
    }
    let text = match transparency::guarded_read(&a.log) {
        Ok(t) => t,
        Err(_) => return Vec::new(),
    };
    let tail = text
        .lines()
        .rev()
        .take(200)
        .collect::<Vec<_>>()
        .join("\n")
        .to_lowercase();
    let mut out = Vec::new();
    for (key, subs, msg) in rules() {
        if subs.iter().any(|s| tail.contains(s)) {
            out.push(Finding {
                rule: key.into(),
                message: msg.into(),
            });
        }
    }
    if let Some(msg) = detect_loop(&tail) {
        out.push(Finding {
            rule: "loop".into(),
            message: msg,
        });
    }
    out
}

pub fn run_once(name: &str) -> Option<ProbeResult> {
    let a = store::find_agent(name)?;
    Some(ProbeResult {
        agent: name.into(),
        heartbeat: heartbeat(&a),
        anomalies: scan_log(&a),
        budget: tokens::check_budget(name),
    })
}

pub fn run_all() -> Vec<ProbeResult> {
    store::load_agents()
        .iter()
        .filter_map(|a| run_once(&a.name))
        .collect()
}
