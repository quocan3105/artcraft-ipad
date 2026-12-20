#!/usr/bin/env bash
# One-command setup for Google Cloud Shell (5 GB persistent $HOME, zero laptop, Google AI Pro + agy CLI)
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/quocan3105/artcraft-ipad/main/scripts/setup-cloudshell.sh | bash
set -euo pipefail

BIN_DIR="$HOME/.local/bin"
WORKSPACE="$HOME/artcraft-ipad"
mkdir -p "$BIN_DIR" "$HOME/.gemini/config"
export PATH="$BIN_DIR:$PATH"

echo "==> [1/5] Configuring persistent environment (~/.bashrc)..."
append_once() {
  local line="$1"
  grep -Fqx "$line" "$HOME/.bashrc" 2>/dev/null || echo "$line" >> "$HOME/.bashrc"
}
append_once 'export PATH="$HOME/.local/bin:$HOME/.opencode/bin:$PATH"'
append_once 'export ARTCRAFT_ROOT="$HOME/artcraft-ipad"'
append_once 'export CARGO_TARGET_DIR="/tmp/cargo-target"'
export PATH="$HOME/.local/bin:$HOME/.opencode/bin:$PATH"
export ARTCRAFT_ROOT="$WORKSPACE"
export CARGO_TARGET_DIR="/tmp/cargo-target"

echo "==> [2/6] Installing Google Antigravity CLI (agy) into ~/.local/bin..."
if ! command -v agy >/dev/null 2>&1; then
  curl -fsSL https://antigravity.google/cli/install.sh | bash
else
  echo "  agy already installed: $(command -v agy)"
fi

echo "==> [3/6] Installing OpenCode CLI (free models) into ~/.opencode/bin..."
if ! command -v opencode >/dev/null 2>&1; then
  curl -fsSL https://opencode.ai/install | bash || curl -fsSL https://opencode.ai/v2/install | bash || echo "  (skipped opencode install; run 'curl -fsSL https://opencode.ai/install | bash' manually)"
else
  echo "  opencode already installed: $(command -v opencode)"
fi

echo "==> [4/6] Installing persistent GitHub CLI (gh) into ~/.local/bin..."
if [[ ! -x "$BIN_DIR/gh" ]]; then
  GH_TAG="$(curl -fsSL https://api.github.com/repos/cli/cli/releases/latest | grep -oE '"tag_name":\s*"v[^"]+"' | head -n1 | cut -d'"' -f4)"
  GH_VER="${GH_TAG#v}"
  if [[ -n "$GH_VER" ]]; then
    TMP_GH="$(mktemp -d)"
    curl -fsSL "https://github.com/cli/cli/releases/download/v${GH_VER}/gh_${GH_VER}_linux_amd64.tar.gz" \
      | tar -xz -C "$TMP_GH"
    cp "$TMP_GH/gh_${GH_VER}_linux_amd64/bin/gh" "$BIN_DIR/gh"
    chmod +x "$BIN_DIR/gh"
    rm -rf "$TMP_GH"
    echo "  gh v${GH_VER} installed to $BIN_DIR/gh"
  else
    echo "  (could not detect latest gh release; using system gh if available)"
  fi
else
  echo "  gh already installed in $BIN_DIR/gh"
fi

echo "==> [5/6] Syncing Hub + 4 Craft forks (shallow --depth=10 to save 5 GB \$HOME)..."
if [[ -d "$WORKSPACE/.git" ]]; then
  git -C "$WORKSPACE" pull --ff-only origin main || true
else
  git clone --depth 10 https://github.com/quocan3105/artcraft-ipad.git "$WORKSPACE"
fi
mkdir -p "$WORKSPACE/forks"
for app in photocraft vectorcraft lightcraft cadcraft; do
  dir="$WORKSPACE/forks/$app"
  if [[ -d "$dir/.git" ]]; then
    git -C "$dir" fetch origin ipad-2020 --depth=10 || true
    git -C "$dir" checkout ipad-2020 || git -C "$dir" checkout -b ipad-2020 origin/ipad-2020
    git -C "$dir" pull --ff-only origin ipad-2020 || true
  else
    git clone --depth 10 --branch ipad-2020 "https://github.com/quocan3105/${app}.git" "$dir"
  fi
done
chmod +x "$WORKSPACE"/scripts/*.sh 2>/dev/null || true

echo "==> [6/6] Registering artcraft-cloud + opencode-worker MCPs in ~/.gemini/config/mcp_config.json..."
node -e '
const fs = require("fs");
const p = process.env.HOME + "/.gemini/config/mcp_config.json";
let cfg = { mcpServers: {} };
if (fs.existsSync(p)) {
  try { cfg = JSON.parse(fs.readFileSync(p, "utf8")); } catch (_) {}
}
if (!cfg.mcpServers || typeof cfg.mcpServers !== "object") cfg.mcpServers = {};
cfg.mcpServers["artcraft-cloud"] = {
  command: "node",
  args: [process.env.HOME + "/artcraft-ipad/tools/artcraft-mcp/server.js"],
  env: { ARTCRAFT_ROOT: process.env.HOME + "/artcraft-ipad" }
};
cfg.mcpServers["opencode-worker"] = {
  command: "node",
  args: [process.env.HOME + "/artcraft-ipad/tools/opencode-mcp/server.js"],
  env: { ARTCRAFT_ROOT: process.env.HOME + "/artcraft-ipad" }
};
fs.writeFileSync(p, JSON.stringify(cfg, null, 2) + "\n", "utf8");
console.log("  Updated " + p);
'

echo ""
df -h "$HOME" | tail -n 1 | awk '{print "Disk usage ($HOME 5GB): " $3 " / " $2 " (" $5 ")"}'
cat <<'EOF'

======================================================================
  Google Cloud Shell + Antigravity (agy) READY!
======================================================================
  Buoc tiep theo (chi lam 1 lan duy nhat, duoc luu vinh vien trong $HOME):
    1) Nap PATH moi:
         source ~/.bashrc
    2) Dang nhap Antigravity bang goi Google AI Pro (0 dong API):
         agy login --no-browser
    3) Dang nhap GitHub de push code & kich hoat GitHub Actions:
         gh auth login
    4) Mo Antigravity trong thu muc du an:
         cd ~/artcraft-ipad && agy

  Luu y quan trong: KHONG chay cargo build/test nang trong $HOME (chi 5 GB);
  sua code xong git push len nhanh ipad-2020 de GitHub Actions build tren cloud!
======================================================================
EOF
