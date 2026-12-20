# Hướng dẫn làm việc 100% trên Cloud không cần Laptop (Galaxy Tab S8 / iPad / Mọi thiết bị)

Toàn bộ dự án **Craft Studio Tablet** (Hub + 4 app: VectorCraft, PhotoCraft, LightCraft, CADCraft + MCP Gateway + cấu hình Claude Code / Antigravity) đã được gom thành một **Cloud Workspace** chuẩn GitHub Codespaces ngay trong repo `quocan3105/artcraft-ipad`.

---

## 1. Mở Workspace trực tiếp trên Galaxy Tab S8 / iPad (1 chạm, không cần laptop)
1. Mở Chrome (hoặc Samsung DeX trên Galaxy Tab S8 / Safari trên iPad) và truy cập:
   **https://codespaces.new/quocan3105/artcraft-ipad**
   *(Hoặc vào `https://github.com/quocan3105/artcraft-ipad` → bấm **Code** → tab **Codespaces** → **Create codespace on main**).*
2. Máy ảo cloud Linux trên GitHub (4 CPU, 8 GB RAM, 32 GB SSD — miễn phí 60 giờ/tháng trên tài khoản GitHub cá nhân) sẽ tự khởi động và chạy `.devcontainer/post-create.sh`:
   - Cài sẵn **Rust `1.100.0` + `wasm32-unknown-unknown`**, **`trunk`**, **`wasm-bindgen-cli`**, **`wasm-opt` (binaryen)**, **Node.js 22**, **`gh` CLI**, và **Claude Code CLI** (`claude`).
   - Tự động clone sẵn cả 4 fork (`photocraft`, `vectorcraft`, `lightcraft`, `cadcraft`) nhánh `ipad-2020` vào thư mục `forks/`.
3. Để mở cả 5 repo cùng lúc trong thanh Explorer của VS Code Web: bấm `File → Open Workspace from File…` → chọn **`artcraft.code-workspace`**.

---

## 2. Dùng Google Antigravity (`agy` CLI — dùng thẳng gói Google AI Pro, không tốn thêm API!)
Google Antigravity chưa có app Android `.apk` riêng, nhưng **Antigravity CLI (`agy`)** chạy 100% độc lập ngay trong máy ảo GitHub Codespaces — dùng trực tiếp gói **Google AI Pro** (Gemini 4 Neon, Carbon, Hydrogen, Orchestrator), **không cần mua API key**, **không cần laptop**:
1. Trong Terminal của GitHub Codespaces (mở ngay trên Chrome / Samsung DeX của Tab S8), đăng nhập Google lần đầu:
   ```bash
   agy login --no-browser
   ```
2. Copy link đăng nhập hiện ra mở trong tab Chrome trên Tab S8 → đăng nhập tài khoản Google có gói **Google AI Pro** → copy mã xác nhận dán lại vào Terminal.
3. Gõ lệnh sau để dùng Antigravity đầy đủ (đọc/sửa file, chạy lệnh, đã gắn sẵn MCP `artcraft-cloud` trong `~/.gemini/config/mcp_config.json`):
   ```bash
   agy
   ```
   *(Kiểm tra gói/hạn mức bất cứ lúc nào bằng `/usage` và kiểm tra MCP bằng `/mcp` bên trong `agy`).*

*(Ngoài ra bạn cũng có thể cài thêm extension **Antigravity for Visual Studio Code** ngay trong VS Code Web của Codespaces, hoặc chạy song song `claude` nếu dùng Claude Code).*

---

## 2b. Dùng Claude Code ngay trong Workspace trên Tab S8 (tùy chọn)
Trong Terminal của GitHub Codespaces:
```bash
claude
```
- **Claude Code tự động đọc:**
  - `CLAUDE.md` (toàn bộ ngữ cảnh dự án, thông số Tab S8 & iPad Pro 2020, quy tắc UI desktop & lint Rust).
  - `.mcp.json` (tự kết nối sẵn MCP `artcraft-cloud` với đủ 5 công cụ: `artcraft_status`, `artcraft_build_logs`, `artcraft_trigger`, `artcraft_handoff`, `artcraft_tablet_usb`).
- Bạn chỉ cần đăng nhập Claude (OAuth hoặc `ANTHROPIC_API_KEY`) một lần rồi ra lệnh trực tiếp bằng tiếng Việt ngay trên Tab S8!

---

## 3. Dùng Antigravity / Cursor / AI Agent từ thiết bị khác kết nối vào Cloud Workspace
Có **2 cách** cực tiện:

### Cách A — Qua Cổng MCP HTTPS của Codespaces (nhanh nhất, dùng được từ mọi thiết bị)
1. Trong Terminal Codespaces, chạy:
   ```bash
   MCP_TOKEN=matkhaucuaban ./scripts/start-mcp.sh
   ```
   *(Nên đặt `MCP_TOKEN` nếu bạn định chuyển port 4789 sang Public; nếu để Private chỉ tài khoản GitHub của bạn truy cập được).*
2. Mở tab **Ports** trong Codespaces → thấy cổng **`4789` (ArtCraft MCP Gateway & AI Prompt)** với link dạng:
   `https://<ten-codespace>-4789.app.github.dev/`
3. Mở link đó sẽ thấy ngay **Dashboard + Ô Prompt sẵn cho AI Agent** đã điền sẵn địa chỉ HTTPS `/mcp` và `/sse` để copy-paste vào Antigravity, Cursor, Claude hoặc OpenCode!

### Cách B — Nối Antigravity / VS Code Desktop trực tiếp vào máy ảo Codespaces (Remote SSH)
- Cài extension **GitHub Codespaces** (hoặc dùng `gh codespace ssh`) để mở thẳng thư mục `/workspaces/artcraft-ipad` trên máy ảo GitHub, mọi file `AGENTS.md`, `CLAUDE.md`, `.vscode/mcp.json`, `forks/*` đều sẵn sàng.

---

## 4. Build & Deploy ngay trên máy ảo GitHub (không dùng máy cá nhân)
- **Kiểm tra trạng thái cả 4 app + Hub:**
  ```bash
  ./scripts/cloud.sh status
  ```
- **Build & Test nhanh trên máy ảo Codespace VM:**
  ```bash
  cd forks/lightcraft && cargo test -p lightcraft-web --locked
  ```
- **Build Release WASM tối ưu (16 GiB swap + SIMD128 + `wasm-opt -O2`) trên GitHub Actions:**
  - Chỉ cần `git commit && git push origin ipad-2020` trong `forks/<app>/`, hoặc chạy:
    ```bash
    ./scripts/cloud.sh build lightcraft   # hoặc photocraft | vectorcraft | cadcraft | all
    ```
- **Deploy lại Hub GitHub Pages ngay lập tức:**
  ```bash
  ./scripts/cloud.sh deploy
  ```
- **Đồng bộ lại cả 4 fork mới nhất:**
  ```bash
  ./scripts/sync-forks.sh
  ```
