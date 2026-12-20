# Craft Studio Tablet — AI Agent Instructions (Claude Code / Antigravity / OpenCode)

You are working inside the **Craft Studio Tablet** cloud workspace (`quocan3105/artcraft-ipad`), managing web-optimized tablet builds of 4 open-source Rust/egui creative apps + their GitHub Pages Hub.

## Live Hub & Repositories
- **Live Hub URL:** https://quocan3105.github.io/artcraft-ipad/
  - `/vector/` — VectorCraft (`quocan3105/vectorcraft`, branch `ipad-2020`, local path `forks/vectorcraft`)
  - `/photo/`  — PhotoCraft  (`quocan3105/photocraft`, branch `ipad-2020`, local path `forks/photocraft`)
  - `/light/`  — LightCraft  (`quocan3105/lightcraft`, branch `ipad-2020`, local path `forks/lightcraft`)
  - `/cad/`    — CADCraft    (`quocan3105/cadcraft`, branch `ipad-2020`, local path `forks/cadcraft`)
- **Hub Repo:** `quocan3105/artcraft-ipad` (branch `main`, Pages deploys `site/` + downloads `ipad-latest` from the 4 forks automatically every 15 minutes or on `deploy.yml`).

## Target Hardware & UX Rules (STRICT)
1. **Samsung Galaxy Tab S8** (Snapdragon 8 Gen 1, Adreno 730, 120 Hz, 8/12 GB RAM, Chrome Android / Samsung DeX, S Pen with Air View Hover + side barrel button + tilt + pressure, Book Cover Keyboard).
2. **iPad Pro 2020** (A12Z Bionic, 6 GB RAM, iPadOS 27 Safari, Apple Pencil 2nd gen magnetic charging — pressure/tilt/double-tap, NO hover/twist/squeeze, Magic Keyboard + Trackpad).
3. **Keep Desktop UI Intact:** Preserve full Illustrator / Photoshop / Lightroom / CAD desktop layouts; never auto-switch to simplified Touch workspaces. Support `?scale=<0.75..1.75>` instead.
4. **Brand Rule:** Keep Hub branded as **Craft Studio Tablet** with open-source attribution to ArtCraft (MIT/Apache-2.0), never claiming official ArtCraft product branding.

## Build & Engineering Rules
- **Prefer GitHub Actions Cloud Builds:** Push changes to branch `ipad-2020` in the relevant fork under `forks/<app>/` to trigger `.github/workflows/ipad-web.yml` (runs parallel `test-web` + `build-web` with 16 GiB swap + WASM SIMD128 + `wasm-opt -O2` and publishes release `ipad-latest`).
- **In GitHub Codespaces VM:** You may also run targeted `cargo test -p <app>-web --locked` or `cargo check` directly inside the cloud VM, or use `./scripts/cloud.sh` and the built-in `artcraft-cloud` MCP server (`.mcp.json`).
- **Workspace Rust Lints:** All 4 Craft repos strictly deny `unsafe_code`, `clippy::unwrap_used`, `clippy::expect_used`, `clippy::panic`, `todo`, `unimplemented`, `unreachable`, `cognitive_complexity`, `too_many_arguments`, and `wildcard_imports` in non-test code.
- **egui 0.37 Fork APIs:** `CornerRadius::same(u8)`, `Margin::same(i8)`, `Frame::NONE`, `egui::Id::unique(...)`, `RawInput` has NO top-level `.modifiers` field (read `modifiers` on `Event::MouseWheel { modifiers, .. }`).

## Built-in MCP Server & Scripts
- **MCP Server (`.mcp.json` / `.vscode/mcp.json`):** `artcraft-cloud` (`node tools/artcraft-mcp/server.js`) provides:
  - `artcraft_status`, `artcraft_build_logs`, `artcraft_trigger`, `artcraft_handoff`, `artcraft_tablet_usb`.
- **MCP HTTP/SSE Gateway (port 4789):** `./scripts/start-mcp.sh` exposes `/mcp`, `/sse`, and the Web Control Dashboard + AI Prompt Box (in Codespaces, GitHub auto-forwards port `4789` over HTTPS!).
- **Helper Scripts:**
  - `./scripts/sync-forks.sh` — clone or pull all 4 forks on `ipad-2020`.
  - `./scripts/cloud.sh status | build <app|all> | deploy | logs <app>` — quick CLI control.
- **Full Handoff & Plans:** See `docs/HANDOFF.md`, `docs/DESIGN_PHOTOCRAFT_AUTOSAVE.md`, and `docs/plans/`.
