# Publishing Gladiator to Homebrew

Gladiator builds from source (zero deps → clean formula). Distribution is via a **tap** — a GitHub
repo named `homebrew-tap`. End users then run `brew install <kayacancode>/tap/gladiator`.

> Replace `kayacancode` below with your GitHub org/user. Publishing pushes to GitHub — an outward-facing
> action, so do it deliberately.

## One-time: put Gladiator's code on GitHub
```bash
cd watchdogs
git init && git add . && git commit -m "Gladiator v0.1.0"
gh repo create kayacancode/gladiator --public --source=. --push
git tag v0.1.0 && git push origin v0.1.0      # creates the release tag the formula points at
```

## Compute the tarball sha256
```bash
curl -sL https://github.com/kayacancode/gladiator/archive/refs/tags/v0.1.0.tar.gz | shasum -a 256
```
Paste that value into `Formula/gladiator.rb` (the `sha256` line), and set `homepage`/`url`/`head`
to your `kayacancode`.

## Create the tap repo and add the formula
```bash
gh repo create kayacancode/homebrew-tap --public --clone
cp Formula/gladiator.rb homebrew-tap/         # tap formulae can live at the repo root
cd homebrew-tap && git add gladiator.rb && git commit -m "gladiator 0.1.0" && git push
```

## Install (what users / agents run)
```bash
brew tap kayacancode/tap
brew install gladiator          # or in one line: brew install kayacancode/tap/gladiator
gladiator --version
```

## Test the formula before publishing
```bash
brew install --build-from-source ./Formula/gladiator.rb
brew test gladiator
brew audit --strict --new gladiator   # catches common formula issues
```

## Releasing a new version
1. Bump `version` in `Cargo.toml` and the `--version` string / formula `test`.
2. `git tag vX.Y.Z && git push origin vX.Y.Z`
3. Recompute the sha256 for the new tag, update `url` + `sha256` in the tap's `gladiator.rb`, push.

## Notes
- `std_cargo_args` installs the `gladiator` binary into Homebrew's prefix and uses `Cargo.lock`
  (committed), so builds are reproducible.
- No runtime dependencies — only `rust` at build time. `curl` (used for Telegram alerts) ships with
  macOS, so it's not a formula dependency.
