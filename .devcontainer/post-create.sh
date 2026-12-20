#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

echo "==> [1/5] Installing Linux build/test tools (binaryen wasm-opt, zip, pkg-config, X11/GL dev libs)..."
sudo apt-get update -qq
sudo apt-get install -y --no-install-recommends \
  binaryen zip unzip curl jq pkg-config \
  libxkbcommon-dev libfontconfig1-dev libfreetype-dev libgl1-mesa-dev >/dev/null

echo "==> [2/5] Ensuring Rust 1.100.0 + wasm32-unknown-unknown..."
rustup target add wasm32-unknown-unknown >/dev/null 2>&1 || true

echo "==> [3/5] Installing prebuilt trunk (0.21.14) and wasm-bindgen-cli (0.2.129)..."
ARCH="$(uname -m)"
if [[ "$ARCH" == "x86_64" ]]; then
  if ! command -v trunk >/dev/null 2>&1; then
    curl -fsSL "https://github.com/trunk-rs/trunk/releases/download/v0.21.14/trunk-x86_64-unknown-linux-gnu.tar.gz" \
      | sudo tar -xz -C /usr/local/bin trunk || true
  fi
  if ! command -v wasm-bindgen >/dev/null 2>&1; then
    curl -fsSL "https://github.com/rustwasm/wasm-bindgen/releases/download/0.2.129/wasm-bindgen-0.2.129-x86_64-unknown-linux-musl.tar.gz" \
      | sudo tar -xz --strip-components=1 -C /usr/local/bin --wildcards '*/wasm-bindgen' || true
  fi
fi

echo "==> [4/5] Installing Claude Code CLI (@anthropic-ai/claude-code)..."
if ! command -v claude >/dev/null 2>&1; then
  npm install -g @anthropic-ai/claude-code >/dev/null 2>&1 || echo "  (skipped npm install claude-code; run 'npm i -g @anthropic-ai/claude-code' manually if needed)"
fi

echo "==> [5/5] Syncing 4 Craft forks on branch ipad-2020..."
chmod +x "$ROOT"/scripts/*.sh 2>/dev/null || true
bash "$ROOT/scripts/sync-forks.sh"

cat <<'EOF'

======================================================================
  Craft Studio Cloud Workspace READY!
======================================================================
  • Multi-repo VS Code workspace:  artcraft.code-workspace
  • Chay Claude Code ngay:         claude
  • Bat cong MCP + AI Prompt UI:   ./scripts/start-mcp.sh  (port 4789)
  • Kiem tra build/deploy cloud:   ./scripts/cloud.sh status
  • Trigger build 1 app:           ./scripts/cloud.sh build lightcraft
  • Deploy lai Hub Pages:          ./scripts/cloud.sh deploy
  • Live Hub (4 apps):             https://quocan3105.github.io/artcraft-ipad/
======================================================================
EOF
