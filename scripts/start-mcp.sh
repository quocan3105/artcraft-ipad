#!/usr/bin/env bash
# Start the ArtCraft MCP HTTP/SSE Gateway + Dashboard + AI Prompt Box (port 4789).
# In GitHub Codespaces, port 4789 is auto-forwarded over HTTPS so you can open it on Tab S8
# or connect Antigravity / Claude / Cursor from another device.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PORT="${MCP_PORT:-4789}"
ARGS=(--lan --port "$PORT")
if [[ -n "${MCP_TOKEN:-}" ]]; then
  ARGS+=(--token "$MCP_TOKEN")
fi

exec node "$ROOT/tools/artcraft-mcp/gateway.js" "${ARGS[@]}"
