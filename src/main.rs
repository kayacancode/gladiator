//! Gladiator — a transparency-first CLI watchdog for AI agent fleets.
//! Pure std, zero dependencies: a single static binary, no crate-fetch wall.

mod advise;
mod alerts;
mod daemon;
mod discover;
mod guard;
mod probes;
mod store;
mod timeutil;
mod tokens;
mod transparency;

use std::collections::{HashMap, HashSet};
use std::io::{self, Write};

// The access scope Gladiator asks for, in plain language — shown for explicit consent.
const SCOPES: &[&str] = &[
    "Read the log files of agents you register (you choose the paths).",
    "Read agent config files to detect config loss after a reboot.",
    "Record token-usage samples you report to Gladiator.",
    "Write Gladiator's own state under ~/.gladiator (config, access log, usage).",
];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::exit(run(&args));
}

fn run(args: &[String]) -> i32 {
    let (pos, vals, flags) = parse_opts(args);
    if flags.contains("version") {
        println!("gladiator 0.1.0");
        return 0;
    }
    let cmd = pos.first().map(|s| s.as_str()).unwrap_or("help");
    match cmd {
        "init" => cmd_init(&flags),
        "agent" => match pos.get(1).map(|s| s.as_str()) {
            Some("add") => cmd_agent_add(&pos, &vals),
            Some("list") => cmd_agent_list(),
            _ => {
                eprintln!("usage: gladiator agent <add|list>");
                1
            }
        },
        "status" => require_init(cmd_status),
        "tokens" => require_init(|| cmd_tokens(vals.get("agent").map(|s| s.as_str()))),
        "record" => require_init(|| cmd_record(&pos)),
        "guard" => require_init(|| cmd_guard(&pos)),
        "inspect" => cmd_inspect(&vals),
        "hook" => cmd_hook(&pos, &vals, &flags),
        "alert" => cmd_alert(&pos, &vals),
        "install-daemon" => cmd_install_daemon(&flags),
        "uninstall-daemon" => cmd_uninstall_daemon(),
        "report" => {
            let limit = vals.get("limit").and_then(|v| v.parse().ok()).unwrap_or(50);
            cmd_report(limit)
        }
        "watch" => require_init(|| {
            let once = flags.contains("once");
            let auto_restore = flags.contains("auto-restore");
            let interval = vals.get("interval").and_then(|v| v.parse().ok()).unwrap_or(300);
            cmd_watch(once, interval, auto_restore)
        }),
        "advise" => {
            advise::run();
            0
        }
        "doctor" => cmd_doctor(),
        "--version" | "version" => {
            println!("gladiator 0.1.0");
            0
        }
        _ => {
            print_help();
            0
        }
    }
}

fn require_init<F: FnOnce() -> i32>(f: F) -> i32 {
    if !store::is_initialized() {
        eprintln!("Gladiator is not initialized. Run `gladiator init` first.");
        return 1;
    }
    f()
}

fn cmd_init(flags: &HashSet<String>) -> i32 {
    store::ensure_home();
    println!("Gladiator will ONLY ever access what you approve here.\n");
    println!("Requested access scope:");
    for s in SCOPES {
        println!("  - {}", s);
    }
    println!("\nPaths Gladiator may read (none yet -- add per-agent with `gladiator agent add`).");
    if !flags.contains("yes") {
        print!("\nApprove this scope? [y/N] ");
        let _ = io::stdout().flush();
        let mut input = String::new();
        let _ = io::stdin().read_line(&mut input);
        let r = input.trim().to_lowercase();
        if r != "y" && r != "yes" {
            println!("Not approved. Nothing was changed.");
            return 1;
        }
    }
    let (_, paths) = store::load_manifest();
    store::save_manifest(true, &paths);
    store::save_agents(&store::load_agents()); // ensure config file exists
    transparency::record("INIT", &store::home().display().to_string(), "scope approved");
    println!("\nApproved. Gladiator initialized at {}", store::home().display());
    0
}

fn cmd_agent_add(pos: &[String], vals: &HashMap<String, String>) -> i32 {
    if !store::is_initialized() {
        eprintln!("Gladiator is not initialized. Run `gladiator init` first.");
        return 1;
    }
    let name = match pos.get(2) {
        Some(n) => n.clone(),
        None => {
            eprintln!("usage: gladiator agent add <name> [--log P] [--config P] [--provider X] [--budget N]");
            return 1;
        }
    };
    let log = vals.get("log").cloned().unwrap_or_default();
    let config = vals.get("config").cloned().unwrap_or_default();
    let provider = vals.get("provider").cloned().unwrap_or_default();
    let budget = vals.get("budget").and_then(|v| v.parse::<u64>().ok());

    let mut agents = store::load_agents();
    agents.retain(|a| a.name != name);
    agents.push(store::Agent {
        name: name.clone(),
        log: log.clone(),
        config: config.clone(),
        provider,
        budget,
        kind: vals.get("type").cloned().unwrap_or_default(),
    });
    store::save_agents(&agents);

    // Whatever we'll read goes into the approved manifest, transparently.
    let (_, mut paths) = store::load_manifest();
    for p in [&log, &config] {
        if !p.is_empty() && !paths.contains(p) {
            paths.push(p.clone());
        }
    }
    store::save_manifest(true, &paths);
    transparency::record("REGISTER", &name, &format!("log={} config={}", log, config));

    println!("Registered agent '{}'.", name);
    let added: Vec<&String> = [&log, &config].into_iter().filter(|p| !p.is_empty()).collect();
    if !added.is_empty() {
        println!("Added to approved access manifest:");
        for p in added {
            println!("  - {}", p);
        }
    }
    0
}

fn cmd_agent_list() -> i32 {
    let agents = store::load_agents();
    if agents.is_empty() {
        println!("No agents registered. Add one with `gladiator agent add`.");
        return 0;
    }
    for a in &agents {
        println!("{}", a.name);
        println!("  provider: {}", if a.provider.is_empty() { "-" } else { &a.provider });
        println!("  log:      {}", if a.log.is_empty() { "-" } else { &a.log });
        match a.budget {
            Some(b) => println!("  budget:   {} tokens/day", b),
            None => println!("  budget:   -"),
        }
    }
    0
}

fn cmd_status() -> i32 {
    let results = probes::run_all();
    if results.is_empty() {
        println!("No agents to monitor.");
        return 0;
    }
    for r in &results {
        let mark = match r.heartbeat.alive {
            Some(true) => "[ up ]",
            Some(false) => "[DOWN]",
            None => "[ ?  ]",
        };
        let budget = match r.budget.budget {
            Some(b) => format!("/{}", b),
            None => String::new(),
        };
        let flag = if r.budget.over { "  ! OVER BUDGET" } else { "" };
        println!(
            "{} {}  -  {} tok today{}{}   ({})",
            mark, r.agent, r.budget.spent_today, budget, flag, r.heartbeat.note
        );
        for f in &r.anomalies {
            println!("       ! {}: {}", f.rule, f.message);
        }
        let (gstate, gnote) = guard::check(&r.agent);
        if guard::is_problem(&gstate) {
            println!("       ! config {}: {}", guard::state_label(&gstate), gnote);
        }
    }
    0
}

fn cmd_tokens(agent: Option<&str>) -> i32 {
    for r in tokens::report(agent) {
        let mut line = format!("{}: {} tokens today", r.agent, r.spent_today);
        if let Some(b) = r.budget {
            line.push_str(&format!(" / {} budget", b));
        }
        if r.over {
            line.push_str("  ! OVER");
        }
        println!("{}", line);
    }
    0
}

fn cmd_record(pos: &[String]) -> i32 {
    let (agent, amount) = match (pos.get(1), pos.get(2).and_then(|t| t.parse::<u64>().ok())) {
        (Some(a), Some(n)) => (a.clone(), n),
        _ => {
            eprintln!("usage: gladiator record <agent> <tokens>");
            return 1;
        }
    };
    let total = tokens::record_usage(&agent, amount);
    println!("Recorded {} tokens for {} (total {}).", amount, agent, total);
    let chk = tokens::check_budget(&agent);
    if chk.over {
        println!(
            "! {} is OVER its daily budget ({}/{}).",
            agent,
            chk.spent_today,
            chk.budget.unwrap_or(0)
        );
    }
    0
}

fn cmd_install_daemon(flags: &HashSet<String>) -> i32 {
    let auto_restore = flags.contains("auto-restore");
    if flags.contains("print") {
        match daemon::plist_content(auto_restore) {
            Ok(c) => {
                print!("{}", c);
                return 0;
            }
            Err(e) => {
                eprintln!("{}", e);
                return 1;
            }
        }
    }
    if !store::is_initialized() {
        eprintln!("Run `gladiator hook ...` (or `init`) first, so there's something to watch.");
        return 1;
    }
    match daemon::install(auto_restore) {
        Ok(p) => {
            println!("Installed launchd service -> {}", p);
            println!("Gladiator `watch{}` now runs on boot and restarts if it dies.",
                if auto_restore { " --auto-restore" } else { "" });
            println!("Logs: {}/daemon.out.log", store::home().display());
            println!("Stop it with: gladiator uninstall-daemon");
            0
        }
        Err(e) => {
            eprintln!("install failed: {}", e);
            1
        }
    }
}

fn cmd_uninstall_daemon() -> i32 {
    match daemon::uninstall() {
        Ok(p) => {
            println!("Removed launchd service -> {}", p);
            0
        }
        Err(e) => {
            eprintln!("{}", e);
            1
        }
    }
}

fn cmd_alert(pos: &[String], vals: &HashMap<String, String>) -> i32 {
    match pos.get(1).map(|s| s.as_str()) {
        Some("telegram") => {
            let token = vals.get("token");
            let chat = vals.get("chat");
            match (token, chat) {
                (Some(t), Some(c)) => {
                    store::save_notify(t, c);
                    println!("Telegram alerts configured (chat {}).", c);
                    println!("Test it: gladiator alert test");
                    0
                }
                _ => {
                    eprintln!("usage: gladiator alert telegram --token <BOT_TOKEN> --chat <CHAT_ID>");
                    eprintln!("  token: from @BotFather (/newbot).  chat: your numeric chat id.");
                    1
                }
            }
        }
        Some("test") => match alerts::send("[Gladiator] test alert — you're wired up. ⚔️") {
            Ok(()) => {
                println!("Sent. Check Telegram.");
                0
            }
            Err(e) => {
                eprintln!("{}", e);
                1
            }
        },
        Some("show") => match store::load_notify() {
            Some(n) => {
                let masked = if n.token.len() > 8 {
                    format!("{}…{}", &n.token[..4], &n.token[n.token.len() - 4..])
                } else {
                    "set".into()
                };
                println!("Telegram: chat {}, token {}", n.chat, masked);
                0
            }
            None => {
                println!("No alerts configured. Run `gladiator alert telegram --token T --chat ID`.");
                0
            }
        },
        _ => {
            eprintln!("usage: gladiator alert <telegram|test|show>");
            1
        }
    }
}

fn cmd_inspect(vals: &HashMap<String, String>) -> i32 {
    let dir = match vals.get("workdir").cloned().or_else(|| {
        if vals.get("type").map(|t| t == "openclaw").unwrap_or(false) {
            Some("~/.openclaw".to_string())
        } else {
            None
        }
    }) {
        Some(d) => d,
        None => {
            eprintln!("usage: gladiator inspect --workdir DIR [--name NAME]  (or --type openclaw)");
            return 1;
        }
    };
    let is_openclaw = vals.get("type").map(|t| t == "openclaw").unwrap_or(false);
    transparency::record("INSPECT", &dir, "directory scan");
    let mut cands = discover::scan_dir(&dir);
    if is_openclaw {
        cands.extend(discover::scan_dir("~/.openclaw/workspace"));
        cands.sort_by_key(|c| c.age_secs);
    }
    if cands.is_empty() {
        println!("No log/config-like files found in {}", dir);
    } else {
        println!("Candidate files in {} (freshest first):", dir);
        for c in cands.iter().take(15) {
            println!(
                "  [{:^10}] {}  ({} bytes, {})",
                c.kind,
                c.path,
                c.bytes,
                discover::human_age(c.age_secs)
            );
        }
    }
    if let Some(name) = vals.get("name") {
        let procs = discover::find_processes(name);
        println!("\nProcesses matching '{}':", name);
        if procs.is_empty() {
            println!("  (none found)");
        } else {
            for p in procs.iter().take(10) {
                println!("  {}", p);
            }
        }
    }
    let log = cands.iter().find(|c| c.kind == "log" || c.kind == "transcript");
    let cfg = cands.iter().find(|c| c.kind == "config");
    if log.is_some() || cfg.is_some() {
        println!("\nSuggested next step:");
        if is_openclaw {
            println!("  gladiator hook openclaw --type openclaw");
        } else {
            println!("  gladiator hook <name> --workdir {}", dir);
        }
        println!("  (Gladiator will pick the freshest log/config; pass --log/--config to override.)");
    }
    0
}

fn cmd_hook(pos: &[String], vals: &HashMap<String, String>, flags: &HashSet<String>) -> i32 {
    let name = match pos.get(1) {
        Some(n) => n.clone(),
        None => {
            eprintln!(
                "usage: gladiator hook <name> --workdir DIR [--log F] [--config F] [--provider X] [--budget N] [--yes]"
            );
            return 1;
        }
    };

    // Consent — shown inline so hook is one step.
    if !store::is_initialized() {
        store::ensure_home();
        println!("Gladiator will ONLY ever access what you approve.\nRequested scope:");
        for s in SCOPES {
            println!("  - {}", s);
        }
        if !flags.contains("yes") {
            print!("\nApprove and hook '{}'? [y/N] ", name);
            let _ = io::stdout().flush();
            let mut input = String::new();
            let _ = io::stdin().read_line(&mut input);
            let r = input.trim().to_lowercase();
            if r != "y" && r != "yes" {
                println!("Not approved. Nothing was changed.");
                return 1;
            }
        }
        let (_, paths) = store::load_manifest();
        store::save_manifest(true, &paths);
    }

    let kind = vals.get("type").cloned().unwrap_or_default();
    let mut log = vals.get("log").cloned().unwrap_or_default();
    let mut config = vals.get("config").cloned().unwrap_or_default();

    // OpenClaw preset: fill in its standard locations (~/.openclaw/...).
    let workdir = vals.get("workdir").cloned().or_else(|| {
        if kind == "openclaw" {
            Some("~/.openclaw".to_string())
        } else {
            None
        }
    });
    if kind == "openclaw" && config.is_empty() {
        let c = "~/.openclaw/openclaw.json";
        if std::path::Path::new(&store::expand(c)).exists() {
            config = c.to_string();
        }
    }

    // Discover log/config from the workdir unless explicitly given.
    if let Some(dir) = &workdir {
        transparency::record("INSPECT", dir, "hook scan");
        let mut cands = discover::scan_dir(dir);
        if kind == "openclaw" {
            cands.extend(discover::scan_dir("~/.openclaw/workspace"));
            cands.sort_by_key(|c| c.age_secs);
        }
        if log.is_empty() {
            if let Some(c) = cands.iter().find(|c| c.kind == "log" || c.kind == "transcript") {
                log = c.path.clone();
            }
        }
        if config.is_empty() {
            if let Some(c) = cands.iter().find(|c| c.kind == "config") {
                config = c.path.clone();
            }
        }
    }

    let provider = vals.get("provider").cloned().unwrap_or_default();
    let budget = vals.get("budget").and_then(|v| v.parse::<u64>().ok());

    let mut agents = store::load_agents();
    agents.retain(|a| a.name != name);
    agents.push(store::Agent {
        name: name.clone(),
        log: log.clone(),
        config: config.clone(),
        provider,
        budget,
        kind: kind.clone(),
    });
    store::save_agents(&agents);

    let (_, mut paths) = store::load_manifest();
    for p in [&log, &config] {
        if !p.is_empty() && !paths.contains(p) {
            paths.push(p.clone());
        }
    }
    store::save_manifest(true, &paths);
    transparency::record("HOOK", &name, &format!("log={} config={}", log, config));

    println!("Hooked '{}'.", name);
    if !kind.is_empty() {
        println!("  type:   {}", kind);
    }
    println!("  log:    {}", if log.is_empty() { "(none found -- pass --log)".into() } else { log.clone() });
    println!("  config: {}", if config.is_empty() { "(none found -- pass --config)".into() } else { config.clone() });
    if kind == "openclaw" {
        println!("  heartbeat: via `openclaw gateway status` (falls back to log staleness if CLI absent)");
    }
    if !config.is_empty() {
        match guard::snapshot(&name) {
            Ok(()) => println!("  config snapshot captured (auto-restore available via `watch --auto-restore`)"),
            Err(e) => println!("  snapshot skipped: {}", e),
        }
    }
    println!("\nNext:");
    println!("  gladiator status        # one-shot health + error check");
    println!("  gladiator watch         # continuous monitoring (alert-only)");
    0
}

fn cmd_guard(pos: &[String]) -> i32 {
    let agent = pos.get(2).cloned();
    match (pos.get(1).map(|s| s.as_str()), agent) {
        (Some("snapshot"), Some(a)) => match guard::snapshot(&a) {
            Ok(()) => {
                println!("Snapshotted known-good config for '{}'.", a);
                0
            }
            Err(e) => {
                eprintln!("snapshot failed: {}", e);
                1
            }
        },
        (Some("check"), Some(a)) => {
            let (state, note) = guard::check(&a);
            println!("{}: config {} -- {}", a, guard::state_label(&state), note);
            0
        }
        (Some("restore"), Some(a)) => match guard::restore(&a) {
            Ok(n) => {
                println!("Restored {} bytes of config for '{}' from snapshot.", n, a);
                0
            }
            Err(e) => {
                eprintln!("restore failed: {}", e);
                1
            }
        },
        _ => {
            eprintln!("usage: gladiator guard <snapshot|check|restore> <agent>");
            1
        }
    }
}

fn cmd_report(limit: usize) -> i32 {
    println!(
        "Transparency log -- last {} accesses (from {}):\n",
        limit,
        store::access_log().display()
    );
    let lines = transparency::read_log(limit);
    if lines.is_empty() {
        println!("  (nothing accessed yet)");
        return 0;
    }
    for ln in lines {
        let parts: Vec<&str> = ln.split('\t').collect();
        let when = parts.first().copied().unwrap_or("");
        let rest = parts[1..].join("  ");
        println!("  {}  {}", when, rest);
    }
    0
}

fn cmd_watch(once: bool, interval: u64, auto_restore: bool) -> i32 {
    let notify = alerts::configured();
    println!(
        "{}{}{}",
        if once { "Single pass:" } else { "Gladiator watching. Ctrl-C to stop." },
        if auto_restore { "  (auto-restore on)" } else { "" },
        if notify { "  (telegram alerts on)" } else { "" }
    );
    let mut last = store::load_alert_state();
    loop {
        for r in probes::run_all() {
            let over = if r.budget.over { 1 } else { 0 };
            let (gstate, gnote) = guard::check(&r.agent);
            let mut config_issue = guard::is_problem(&gstate);

            // Auto-heal a wiped config (e.g. after a reboot) when asked to.
            if auto_restore && matches!(gstate, guard::GuardState::Lost) {
                match guard::restore(&r.agent) {
                    Ok(n) => {
                        println!(
                            "[{}] RESTORE  {}  config was LOST -> restored {} bytes",
                            timeutil::now_iso(),
                            r.agent,
                            n
                        );
                        config_issue = false;
                    }
                    Err(e) => println!("[{}] RESTORE-FAIL  {}  {}", timeutil::now_iso(), r.agent, e),
                }
            }

            let issues = r.anomalies.len() + over + if config_issue { 1 } else { 0 };
            let tag = if issues == 0 { "OK" } else { "ALERT" };
            print!("[{}] {}  {}  ({} issue(s))", timeutil::now_iso(), tag, r.agent, issues);
            if config_issue {
                print!("  config {}: {}", guard::state_label(&gstate), gnote);
            }
            println!();

            // Push a Telegram alert only when this agent's state CHANGES (no per-poll spam).
            if notify {
                let mut parts: Vec<String> = r.anomalies.iter().map(|f| f.rule.clone()).collect();
                if over == 1 {
                    parts.push("over-budget".into());
                }
                if config_issue {
                    parts.push(format!("config-{}", guard::state_label(&gstate)));
                }
                parts.sort();
                let sig = if parts.is_empty() { "ok".to_string() } else { parts.join(",") };
                let changed = last.get(&r.agent).map(|s| s != &sig).unwrap_or(sig != "ok");
                if changed {
                    let mut msg = if sig == "ok" {
                        format!("[Gladiator] {} — recovered, all clear ✅", r.agent)
                    } else {
                        format!("[Gladiator] {} — {} issue(s) ⚠️", r.agent, issues)
                    };
                    for f in &r.anomalies {
                        msg.push_str(&format!("\n• {}: {}", f.rule, f.message));
                    }
                    if over == 1 {
                        msg.push_str(&format!(
                            "\n• budget: {} / {} tokens today",
                            r.budget.spent_today,
                            r.budget.budget.unwrap_or(0)
                        ));
                    }
                    if config_issue {
                        msg.push_str(&format!("\n• config {}: {}", guard::state_label(&gstate), gnote));
                    }
                    match alerts::send(&msg) {
                        Ok(()) => {
                            println!("           -> telegram alert sent");
                            // Only mark as alerted on success, so a failed send retries next poll.
                            last.insert(r.agent.clone(), sig);
                            store::save_alert_state(&last);
                        }
                        Err(e) => println!("           -> telegram failed (will retry): {}", e),
                    }
                }
            }
        }
        if once {
            break;
        }
        std::thread::sleep(std::time::Duration::from_secs(interval));
    }
    0
}

fn cmd_doctor() -> i32 {
    println!("Gladiator self-check:");
    println!(
        "  home:         {}  ({})",
        store::home().display(),
        if store::home().exists() { "ok" } else { "missing" }
    );
    println!("  initialized:  {}", store::is_initialized());
    println!("  agents:       {}", store::load_agents().len());
    println!("  approved scope paths: {}", store::load_manifest().1.len());
    0
}

fn print_help() {
    println!(
        "gladiator -- transparency-first watchdog for AI agent fleets\n\n\
USAGE:\n\
  gladiator init [--yes]\n\
  gladiator agent add <name> [--log P] [--config P] [--provider X] [--budget N]\n\
  gladiator agent list\n\
  gladiator inspect [--workdir DIR | --type openclaw] [--name NAME]\n\
  gladiator hook <name> [--type openclaw] [--workdir DIR] [--log F] [--config F] [--provider X] [--budget N] [--yes]\n\
  gladiator status\n\
  gladiator tokens [--agent NAME]\n\
  gladiator record <agent> <tokens>\n\
  gladiator guard <snapshot|check|restore> <agent>\n\
  gladiator alert <telegram --token T --chat ID | test | show>\n\
  gladiator report [--limit N]\n\
  gladiator watch [--once] [--interval SECS] [--auto-restore]\n\
  gladiator install-daemon [--auto-restore] [--print]   # run watch on boot (launchd)\n\
  gladiator uninstall-daemon\n\
  gladiator advise\n\
  gladiator doctor"
    );
}

/// Minimal flag parser. `--name value` becomes a value pair (value = next token not starting with
/// `--`); a bare `--name` becomes a boolean flag. Everything else is positional.
fn parse_opts(args: &[String]) -> (Vec<String>, HashMap<String, String>, HashSet<String>) {
    let mut pos = Vec::new();
    let mut vals = HashMap::new();
    let mut flags = HashSet::new();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if let Some(name) = a.strip_prefix("--") {
            if i + 1 < args.len() && !args[i + 1].starts_with("--") && name != "yes" && name != "once" {
                vals.insert(name.to_string(), args[i + 1].clone());
                i += 2;
            } else {
                flags.insert(name.to_string());
                i += 1;
            }
        } else {
            pos.push(a.clone());
            i += 1;
        }
    }
    (pos, vals, flags)
}
