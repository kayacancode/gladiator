# Gladiator ⚔️

A **transparency-first CLI watchdog for AI agent fleets**, in **Rust** (zero dependencies, single
static binary). Watch your agents — any CLI/daemon agent, with a first-class **OpenClaw** preset —
track health and token usage, catch failures, and get alerted — without handing over blind,
undocumented system access.

Built with a transparency-first design: a declared + consented access scope, a log of everything
Gladiator touches, and **no install wall** (one Rust binary, no pip/venv/crates to fetch).

## Install

```bash
# Homebrew
brew install kayacancode/tap/gladiator

# or from source (zero deps)
./install.sh        # builds release + installs `gladiator` to /usr/local/bin
```

Agents can install and operate Gladiator themselves via the bundled skill at
`skills/gladiator/SKILL.md` (drop it into `~/.openclaw/workspace/skills/`).

## Build & run

```bash
cargo build --release
BIN=./target/release/gladiator

# --- OpenClaw preset: one command, standard paths auto-filled ---
$BIN inspect --type openclaw --name openclaw         # scans ~/.openclaw + workspace
$BIN hook openclaw --type openclaw --budget 800000   # config=~/.openclaw/openclaw.json,
                                                     # heartbeat via `openclaw gateway status`
$BIN status                                 # up/down, budget, errors, proactiveness, security

# --- or hook any agent by its working dir ---
$BIN inspect --workdir ~/some-agent --name some-agent
$BIN hook some-agent --workdir ~/some-agent --provider openai --budget 800000

# --- or register manually ---
$BIN init                                   # approve the access scope (consent step)
$BIN agent add myagent \
    --log ~/myagent/agent.log \
    --config ~/myagent/config.json \
    --provider openai \
    --budget 2000000                        # daily token budget
$BIN agent list
$BIN record myagent 15000                   # report token usage (wire into crons)
$BIN tokens                                 # usage vs budget
$BIN advise                                 # token cost-efficiency suggestions
$BIN report                                 # transparency: everything Gladiator accessed

# --- config guard (fixes reboot/config-loss) ---
$BIN guard snapshot myagent                 # capture known-good config
$BIN guard check myagent                    # ok | DRIFT | LOST
$BIN watch --auto-restore                   # monitor + self-heal a wiped config

# --- Telegram alerts (push instead of email) ---
$BIN alert telegram --token <BOT_TOKEN> --chat <CHAT_ID>   # from @BotFather
$BIN alert test                             # confirm it arrives
$BIN watch                                  # now pushes alerts on state change
```

## Alerts
Gladiator pushes to **Telegram** (not email): the Bot API is a plain HTTPS POST, so it stays
zero-dependency by shelling out to `curl` — no spam folder, no domain, no MTA. Setup once:
message `@BotFather` → `/newbot` for a token, then your numeric chat id. `watch` notifies only when
an agent's problem state **changes** (and on recovery), so you don't get pinged every poll.

## What it watches
- **Token burn** — per-agent daily usage, budgets, over-budget alerts.
- **Heartbeat** — alive? rebooted? (log-staleness, or the OpenClaw gateway daemon's own status)
- **Config loss/drift** — snapshot + detect + (opt-in) auto-restore after a reboot.
- **Errors & proactiveness** (alert-only) — crashes, provider/access errors, memory drops, tool
  failures, retry/rate-limit pressure, stuck/looping, and "waiting on user" (not acting).
- **Security** — API-key / secret exposure and prompt-injection in logs.
- **Cost** — `advise` encodes 2026 token-efficiency research (caching, routing, batch).

## Hooking onto a live agent (no code changes)
`gladiator inspect --workdir DIR` finds an agent's log/config by recency; `gladiator hook` then
registers it, approves the scope, snapshots config, and is ready to `watch` — all without touching
the agent itself. Gladiator runs *beside* the agent, so it survives the agent's reboots.

**OpenClaw preset:** `--type openclaw` auto-fills the standard layout — config
`~/.openclaw/openclaw.json`, workspace `~/.openclaw/workspace/` — and uses
`openclaw gateway status` for the heartbeat (falling back to log staleness if the CLI isn't on
PATH). Security signals (API-key exposure, prompt-injection in session logs) are included.

## Transparency promise
Gladiator only reads paths you approved in `~/.gladiator/manifest.tsv`, and every access is appended
to `~/.gladiator/access.log`. Run `gladiator report` to read it back.

## Docs
- `GLADIATOR_DESIGN.md` — design notes
- `TOKEN_EFFICIENCY.md` — token cost research (Anthropic + OpenAI Codex), with sources
- `DEPLOY.md` — deploy on a Mac as a launchd service
- `HOMEBREW.md` — publishing the Homebrew tap

## License
MIT — see `LICENSE`.
