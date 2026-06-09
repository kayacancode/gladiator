# Deploying Gladiator on a Mac (for an OpenClaw agent)

Goal: Gladiator runs continuously, watches OpenClaw, and pushes Telegram alerts — surviving
reboots. ~5 minutes.

## 0. Get the code onto the machine
AirDrop / `scp` / git the `watchdogs/` folder over. (It's a tiny zero-dependency Rust project.)

## 1. Make sure Rust is installed (one time)
```bash
command -v cargo || curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```
> Build **on the target machine** so the binary matches its CPU (Apple Silicon vs Intel). Don't copy a
> binary built elsewhere unless you made a universal build.

## 2. Build + install the binary
```bash
cd watchdogs
./install.sh            # builds release, copies `gladiator` to /usr/local/bin
gladiator --version
```

## 3. Point it at OpenClaw (one command)
```bash
gladiator inspect --type openclaw --name openclaw     # sanity-check what it finds
gladiator hook openclaw --type openclaw --budget 2000000
```
This approves the access scope, auto-fills `~/.openclaw/openclaw.json` + scans the workspace for the
session log, snapshots the config, and sets the heartbeat to `openclaw gateway status`.
Tune `--budget` to the agent's real daily token ceiling (see `gladiator advise`).

## 4. Wire Telegram alerts
```bash
# In Telegram: message @BotFather -> /newbot -> copy the token.
# Then message your new bot once and get your numeric chat id (e.g. via @userinfobot).
gladiator alert telegram --token <BOT_TOKEN> --chat <CHAT_ID>
gladiator alert test          # should pop up in Telegram
```

## 5. Run it forever (survives reboot)
```bash
gladiator install-daemon --auto-restore
```
Installs a launchd user service (`~/Library/LaunchAgents/com.gladiator.watch.plist`) that:
- starts `gladiator watch --auto-restore` at login/boot,
- restarts it if it dies (`KeepAlive`),
- self-heals a wiped OpenClaw config, and
- pushes Telegram alerts on any new problem (+ recovery).

Preview the plist first if you like: `gladiator install-daemon --auto-restore --print`

## Verify / operate
```bash
gladiator status                      # one-shot health, errors, security, budget
launchctl list | grep gladiator       # confirm the service is loaded
tail -f ~/.gladiator/daemon.out.log   # live daemon output
gladiator report                      # transparency: everything Gladiator accessed
gladiator uninstall-daemon            # stop & remove the service
```

## Notes
- Gladiator runs **beside** OpenClaw and only reads what you approved (see `gladiator report`) — it
  never modifies the agent. The only writes it makes are config *restores* you opted into.
- If `openclaw` isn't on PATH for the daemon, the heartbeat falls back to log-staleness
  automatically (the plist already includes Homebrew paths).
