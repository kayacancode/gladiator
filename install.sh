#!/usr/bin/env bash
# Build Gladiator and install the binary on PATH. Run from the repo root.
#   ./install.sh            # installs to /usr/local/bin (may prompt for sudo)
#   ./install.sh ~/.local/bin
set -euo pipefail
cd "$(dirname "$0")"

if ! command -v cargo >/dev/null 2>&1; then
  echo "Rust not found. Install it first:" >&2
  echo "  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh" >&2
  exit 1
fi

echo "Building release binary (zero deps, ~1s)..."
cargo build --release

DEST="${1:-/usr/local/bin}"
echo "Installing to $DEST ..."
if [ -w "$DEST" ]; then
  cp target/release/gladiator "$DEST/"
else
  sudo cp target/release/gladiator "$DEST/"
fi

echo "Installed: $(command -v gladiator)"
gladiator --version
echo
echo "Next:"
echo "  gladiator hook openclaw --type openclaw --budget <N>"
echo "  gladiator alert telegram --token <T> --chat <ID> && gladiator alert test"
echo "  gladiator install-daemon --auto-restore"
