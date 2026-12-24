# AGENTS.md — Craft Studio Tablet Cloud Workspace

See [`CLAUDE.md`](./CLAUDE.md) for the complete workspace specification, target tablet hardware (Galaxy Tab S8 + S Pen/DeX & iPad Pro 2020 + Apple Pencil 2/Magic Keyboard), Rust/egui 0.37 constraints, MCP tools (`tools/artcraft-mcp/`), and cloud build workflows.

Quick orientation for any AI Agent (Antigravity, Claude Code, OpenCode, Codex):
1. Run `artcraft_status` (MCP) or `./scripts/cloud.sh status` to check all 4 forks (`photocraft`, `vectorcraft`, `lightcraft`, `cadcraft`) + live Hub (`https://quocan3105.github.io/artcraft-ipad/`).
2. Read `docs/HANDOFF.md` for full historical context and pending Round-2/3 roadmap items. For VectorCraft and CADCraft on the Galaxy Tab S8 (native APKs), read `docs/HANDOFF_CLAUDE_TAB_S8.md` first.
3. Ensure forks are synced via `./scripts/sync-forks.sh` before editing under `forks/<app>/`.
4. Commit & push fork changes to branch `ipad-2020` to run GitHub Actions cloud builds (`ipad-web.yml`), and push Hub changes to `main` (`deploy.yml`).
