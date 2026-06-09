---
name: gladiator
description: >
  Install and operate Gladiator, a transparency-first CLI watchdog for AI agent fleets.
  Use this when you need to monitor an AI agent — especially an OpenClaw agent — for crashes,
  token burn, config loss after reboots, tool errors, prompt-injection/secret leaks, or
  stalled/looping behavior, and to get push alerts when something breaks. Covers installing
  Gladiator (Homebrew or from source), hooking it onto OpenClaw with one command, wiring
  Telegram alerts, and running it as a launchd service that survives reboots.
---

# Gladiator — self-install & operation skill

Gladiator watches AI agents from *beside* them (it never modifies the agent). It is a single
zero-dependency Rust binary. This skill lets you install and configure it yourself.

## When to use this skill
- The user asks to "monitor", "watch", "babysit", or "get alerts for" an agent (esp. OpenClaw).
- An agent keeps crashing, burning tokens, losing config on reboot, or stalling.
- The user mentions Gladiator / a watchdog / monitoring for their agents.

## Before you start — ask the user for
1. **Consent to monitor** — Gladiator reads the agent's log + config files (only paths it approves)
   and logs every access. Confirm the user is OK with this.
2. **A daily token budget** for the agent (rough number is fine; suggest `gladiator advise`).
3. **Telegram alert credentials** (optional but recommended): a bot token from `@BotFather`
   (`/newbot`) and the user's numeric chat id (e.g. via `@userinfobot`).
Never invent the token/chat id — get them from the user.

## Step 1 — Install the binary

Try Homebrew first:
```bash
brew install gladiator-watch/tap/gladiator 2>/dev/null || brew install gladiator
```

If Homebrew isn't available or the formula isn't published, build from source (needs Rust):
```bash
command -v cargo >/dev/null || curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
cd /path/to/watchdogs        # the Gladiator repo
./install.sh                 # builds release + installs `gladiator` to /usr/local/bin
gladiator --version
```
> Always build on the machine that will run it (the binary is CPU-specific: Apple Silicon vs Intel).

## Step 2 — Hook onto OpenClaw (one command)
```bash
gladiator inspect --type openclaw --name openclaw     # show what it finds (sanity check)
gladiator hook openclaw --type openclaw --budget <DAILY_TOKEN_BUDGET>
```
This approves the access scope, auto-fills `~/.openclaw/openclaw.json` + finds the workspace session
log, snapshots the config (so a reboot wipe can be auto-restored), and sets the heartbeat to
`openclaw gateway status`.

For a non-OpenClaw agent, hook by its working directory instead:
```bash
gladiator hook <name> --workdir <DIR> --provider <anthropic|openai> --budget <N>
```

## Step 3 — Wire Telegram alerts (recommended)
```bash
gladiator alert telegram --token <BOT_TOKEN> --chat <CHAT_ID>
gladiator alert test          # confirm a message arrives in Telegram
```

## Step 4 — Run it forever (survives reboot)
```bash
gladiator install-daemon --auto-restore
```
Installs a launchd service that runs `gladiator watch --auto-restore` on boot, restarts it if it
dies, self-heals a wiped config, and pushes a Telegram alert on each new problem (and on recovery).
Preview the service file first with `gladiator install-daemon --auto-restore --print`.

## Step 5 — Verify
```bash
gladiator status                      # health, errors, security signals, budget
launchctl list | grep gladiator       # service loaded?
gladiator report                      # transparency: everything Gladiator has accessed
```

## Command reference
| Command | Purpose |
|---|---|
| `gladiator inspect [--type openclaw \| --workdir DIR] [--name NAME]` | discover an agent's log/config |
| `gladiator hook <name> [--type openclaw] [--workdir DIR] [--budget N]` | register + start monitoring |
| `gladiator status` | one-shot fleet health |
| `gladiator watch [--auto-restore]` | continuous monitoring (foreground) |
| `gladiator tokens` / `record <agent> <n>` | token usage vs budget / report usage |
| `gladiator advise` | token cost-efficiency suggestions |
| `gladiator guard <snapshot\|check\|restore> <agent>` | config snapshot / drift / restore |
| `gladiator alert <telegram\|test\|show>` | Telegram alert setup |
| `gladiator install-daemon [--auto-restore]` / `uninstall-daemon` | run on boot via launchd |
| `gladiator report` | transparency log |

## Safety rules
- Only read paths the user approved (shown at `hook`/`init`); never widen scope silently.
- `--auto-restore` and `guard restore` WRITE the agent's config from a snapshot — only do this for
  config-loss the user expects (e.g. OpenClaw reboot wipes). Otherwise alert, don't act.
- `install-daemon` registers a real launchd service. Use `--print` to preview before installing.
- Get Telegram credentials from the user; do not fabricate them.
