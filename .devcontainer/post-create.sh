#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

echo "==> [1/6] Installing Linux build/test tools (binaryen wasm-opt, zip, pkg-config, X11/GL dev libs)..."
sudo apt-get update -qq
sudo apt-get install -y --no-install-recommends \
  binaryen zip unzip curl jq pkg-config \
  libxkbcommon-dev libfontconfig1-dev libfreetype-dev libgl1-mesa-dev >/dev/null

echo "==> [2/6] Ensuring Rust 1.100.0 + wasm32-unknown-unknown..."
rustup target add wasm32-unknown-unknown >/dev/null 2>&1 || true

echo "==> [3/6] Installing prebuilt trunk (0.21.14) and wasm-bindgen-cli (0.21.129 -> 0.2.129)..."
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

echo "==> [4/6] Installing Google Antigravity CLI (agy), OpenCode CLI & registering MCPs..."
export PATH="$HOME/.local/bin:$HOME/.opencode/bin:$PATH"
if ! command -v agy >/dev/null 2>&1; then
  curl -fsSL https://antigravity.google/cli/install.sh | bash || echo "  (skipped agy install; run 'curl -fsSL https://antigravity.google/cli/install.sh | bash' manually)"
fi
if ! command -v opencode >/dev/null 2>&1; then
  curl -fsSL https://opencode.ai/install | bash || curl -fsSL https://opencode.ai/v2/install | bash || echo "  (skipped opencode install; run 'curl -fsSL https://opencode.ai/install | bash' manually)"
fi
if ! grep -q '\.opencode/bin' "$HOME/.bashrc" 2>/dev/null; then
  echo 'export PATH="$HOME/.local/bin:$HOME/.opencode/bin:$PATH"' >> "$HOME/.bashrc"
fi
mkdir -p "$HOME/.gemini/config"
if [[ ! -f "$HOME/.gemini/config/mcp_config.json" ]]; then
  cat > "$HOME/.gemini/config/mcp_config.json" <<JSON
{
  "mcpServers": {
    "artcraft-cloud": {
      "command": "node",
      "args": ["$ROOT/tools/artcraft-mcp/server.js"],
      "env": {
        "ARTCRAFT_ROOT": "$ROOT"
      }
    },
    "opencode-worker": {
      "command": "node",
      "args": ["$ROOT/tools/opencode-mcp/server.js"],
      "env": {
        "ARTCRAFT_ROOT": "$ROOT"
      }
    }
  }
}
JSON
fi

echo "==> [5/6] Installing Claude Code CLI (@anthropic-ai/claude-code)..."
if ! command -v claude >/dev/null 2>&1; then
  npm install -g @anthropic-ai/claude-code >/dev/null 2>&1 || echo "  (skipped npm install claude-code; run 'npm i -g @anthropic-ai/claude-code' manually if needed)"
fi

echo "==> [6/6] Syncing 4 Craft forks on branch ipad-2020..."
chmod +x "$ROOT"/scripts/*.sh 2>/dev/null || true
bash "$ROOT/scripts/sync-forks.sh"

cat <<'EOF'

======================================================================
  Craft Studio Cloud Workspace READY!
======================================================================
  • Google Antigravity CLI (Google AI Pro, 0 ton API):
      1) Dang nhap lan dau:   agy login --no-browser
      2) Chay Antigravity:    agy
  • Claude Code CLI:          claude
  • Multi-repo VS Code:       artcraft.code-workspace
  • Cong MCP + AI Prompt UI:  ./scripts/start-mcp.sh  (port 4789)
  • Kiem tra/build/deploy:    ./scripts/cloud.sh status | build <app> | deploy
  • Live Hub (4 apps):        https://quocan3105.github.io/artcraft-ipad/
======================================================================
EOF
