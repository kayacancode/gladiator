# Gladiator — design notes

Gladiator is a **CLI watchdog for AI agent fleets**, written in **Rust** (zero dependencies, single
static binary). It watches agents (any CLI/daemon agent, with an OpenClaw preset), tracks their
health + token usage, catches failures, and alerts you.

## Design principles
- **CLI + background daemon** — install a CLI, run a daemon that monitors continuously.
- **One registration per agent** — each agent tracked separately; multi-agent fleets supported.
- **Configurable** — per-agent token budgets, watch interval, opt-in auto-restore.

## The wedge: transparency + no install wall
A common problem with agent-monitoring tools is deep system access (hidden folders, conversation
histories, remote job execution) with *no documented data-access scope* — safety reduces to "trust
us." Gladiator instead:

1. **Declared access scope + consent.** `gladiator init`/`hook` shows the access scope in plain
   language and requires explicit approval. Nothing outside the approved manifest is ever read.
2. **Real-time access log.** Every read/stat is appended to `~/.gladiator/access.log`.
3. **Transparency reports.** `gladiator report` prints exactly what Gladiator accessed and when.
4. **Zero-dependency Rust binary.** No crates, no pip, no venv — one binary, nothing to fetch.

## What it adds
- **Token metering** — per-agent daily usage, budget caps, over-budget flags.
- **Cost advisor** (`gladiator advise`) — encodes the 2026 token-efficiency research
  (see `TOKEN_EFFICIENCY.md`): caching, model routing, batch, compaction; per-agent suggestions.
- **Heartbeat** — log-staleness, or the OpenClaw gateway daemon's own status.
- **Config guard** — snapshot / detect drift+loss / restore after a reboot.
- **Anomaly + security rules** — provider/access errors, memory drops, crashes, tool failures,
  retry/rate-limit pressure, stuck/looping, waiting-on-user, secret exposure, prompt-injection.

## Architecture
```
  gladiator (Rust CLI / daemon)
       │  reads/writes plain TSV under ~/.gladiator/
       │     config.tsv    registered agents + budgets
       │     manifest.tsv  approved access scope (consent)
       │     access.log    transparency log
       │     usage.tsv     token history
       │     snapshots/    known-good config snapshots
       │
       └─ per-agent PROBE:  heartbeat + log-anomaly scan + budget check
                            every file access goes through the transparency layer
```
- Daemon runs **outside** the monitored agents, so it survives their reboots.
- Source layout: `main.rs` (CLI), `store.rs`, `transparency.rs`, `tokens.rs`, `probes.rs`,
  `guard.rs`, `discover.rs`, `alerts.rs`, `daemon.rs`, `advise.rs`, `timeutil.rs`.

## Command surface
| Command | Does |
|---|---|
| `gladiator init [--yes]` | Set up config; show + approve the access manifest (consent) |
| `gladiator inspect [--type openclaw \| --workdir DIR]` | Discover an agent's log/config |
| `gladiator hook <name> [--type openclaw] [--workdir DIR]` | Register + start monitoring |
| `gladiator agent add/list` | Register / list agents |
| `gladiator status` | Fleet health snapshot (up/down, budget, anomalies, security) |
| `gladiator tokens [--agent X]` / `record <agent> <n>` | Token usage vs budget / report usage |
| `gladiator guard <snapshot\|check\|restore> <agent>` | Config snapshot / drift / restore |
| `gladiator alert <telegram\|test\|show>` | Telegram alert setup |
| `gladiator watch [--once] [--interval S] [--auto-restore]` | Monitoring daemon |
| `gladiator install-daemon [--auto-restore] [--print]` / `uninstall-daemon` | run on boot (launchd) |
| `gladiator advise` | Cost-efficiency advisor (research-backed) |
| `gladiator report` / `doctor` | Transparency log / self-diagnostics |

## OpenClaw preset
`--type openclaw` auto-fills `~/.openclaw/openclaw.json` (config) and scans `~/.openclaw/workspace/`
for the session log, snapshots the config for auto-restore, and uses `openclaw gateway status` for
the heartbeat (falling back to log staleness if the CLI isn't on PATH). Security probes
(secret/API-key exposure, prompt-injection in session logs) are included.

## Roadmap (next)
1. **Cron token hooks** — wrappers that call `gladiator record` so burn is tracked automatically.
2. **Live tail mode** — follow the log so errors surface in near-real-time (vs. on the next poll).
3. **Configurable anomaly rules** — let users add their own log-signature rules.
4. **Per-agent alert routing** — send a given agent's alerts to a specific Telegram chat.
