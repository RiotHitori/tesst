#!/bin/bash
set -euo pipefail

cd "$(dirname "$0")"

echo "🚀 TikTok Live → Roblox (EulerStream + production API)"
echo ""

export ROBLOX_BRIDGE_URL="${ROBLOX_BRIDGE_URL:-https://live.taphoado.com/api}"
export LICENSE_API_URL="${LICENSE_API_URL:-https://live.taphoado.com/api}"

if [[ -f ../.env ]]; then
  # shellcheck disable=SC1091
  set -a
  source ../.env
  set +a
fi

if [[ -f .env ]]; then
  # shellcheck disable=SC1091
  set -a
  source .env
  set +a
fi

echo "🌐 Roblox/License API: $ROBLOX_BRIDGE_URL"
if [[ -n "${EULER_API_KEY:-}" ]]; then
  echo "🔑 Euler API key: (from env)"
else
  echo "⚠️  EULER_API_KEY chua set — nhap trong GUI (eulerstream.com)"
fi
echo ""

if ! command -v cargo >/dev/null; then
  echo "❌ Can Rust/Cargo"
  exit 1
fi

echo "🦀 Building..."
cargo build --release --bin tiktok-live-gui

echo "🎮 Starting GUI..."
exec cargo run --release --bin tiktok-live-gui
