# Hướng dẫn Toàn tập: Cloud Workspace, Google Cloud Shell, Antigravity (`agy`) & OpenCode trên Tab S8 (Không cần Laptop)

Tài liệu này tổng hợp đầy đủ cách vận hành dự án **Craft Studio Tablet** (4 app: **VectorCraft · PhotoCraft · LightCraft · CADCraft** + **Hub GitHub Pages**) hoàn toàn trên cloud từ **Samsung Galaxy Tab S8 (Chrome / Samsung DeX)**, **iPad Pro** hoặc bất kỳ thiết bị nào — **không cần laptop**, tận dụng gói **Google AI Pro** (0 đồng API) kết hợp **OpenCode bản Free** làm worker phụ tiết kiệm hạn mức.

---

## 1. Liên kết nhanh của dự án
- **Hub Web live 4 ứng dụng:** https://quocan3105.github.io/artcraft-ipad/
  - VectorCraft: `/vector/` (`quocan3105/vectorcraft`, nhánh `ipad-2020`)
  - PhotoCraft: `/photo/` (`quocan3105/photocraft`, nhánh `ipad-2020`)
  - LightCraft: `/light/` (`quocan3105/lightcraft`, nhánh `ipad-2020`)
  - CADCraft: `/cad/` (`quocan3105/cadcraft`, nhánh `ipad-2020`)
- **Google Cloud Shell (dùng chính hàng ngày, miễn phí ~50h/tuần):** https://shell.cloud.google.com
- **GitHub Codespaces (máy ảo dự phòng 32 GB, VS Code Web đầy đủ):** https://codespaces.new/quocan3105/artcraft-ipad
- **Quản lý Codespaces đang mở (để Stop khi nghỉ):** https://github.com/codespaces

---

## 2. Google Cloud Shell + Antigravity (`agy`) + OpenCode (Khuyên dùng hàng ngày)

### 2.1. Cài đặt trọn bộ bằng 1 dòng lệnh (chỉ làm 1 lần duy nhất)
Trên **Galaxy Tab S8** (khuyên bật **Samsung DeX** hoặc Chrome chế độ **Trang web cho máy tính**), vào https://shell.cloud.google.com và dán dòng sau vào Terminal:

```bash
curl -fsSL https://raw.githubusercontent.com/quocan3105/artcraft-ipad/main/scripts/setup-cloudshell.sh | bash
source ~/.bashrc
```

Script tự động thực hiện 6 việc (lưu vĩnh viễn trong ổ `$HOME` 5 GB, không mất khi tắt máy ảo):
1. Cấu hình `~/.bashrc` (`PATH`, `ARTCRAFT_ROOT=~/artcraft-ipad`, `CARGO_TARGET_DIR=/tmp/cargo-target` để chống đầy ổ 5 GB).
2. Cài **Google Antigravity CLI (`agy`)** vào `~/.local/bin/agy`.
3. Cài **OpenCode CLI** vào `~/.opencode/bin/opencode`.
4. Cài **GitHub CLI (`gh`)** bản static vào `~/.local/bin/gh`.
5. Clone gọn (`--depth 10`) Hub `artcraft-ipad` và cả 4 fork nhánh `ipad-2020` vào `~/artcraft-ipad/forks/`.
6. Tự động đăng ký **cả 2 MCP server** (`artcraft-cloud` và `opencode-worker`) vào `~/.gemini/config/mcp_config.json`.

### 2.2. Đăng nhập lần đầu (lưu vĩnh viễn cho các lần sau)
1. **Đăng nhập Antigravity bằng gói Google AI Pro (0 đồng API):**
   ```bash
   agy login --no-browser
   ```
   - Mở đường link hiện ra trên tab Chrome của Tab S8 → chọn **Continue with Google** (tài khoản có gói **Google AI Pro**) → copy mã xác nhận dán lại vào Terminal.
2. **Đăng nhập GitHub (để push code & kích hoạt GitHub Actions):**
   ```bash
   gh auth login
   ```
   - Chọn: `GitHub.com` → `HTTPS` → `Yes` → `Login with a web browser` → nhập mã 8 ký tự trên tab Chrome.

### 2.3. Khởi chạy hằng ngày
Mỗi lần mở lại `shell.cloud.google.com`, bạn **không cần cài hay đăng nhập lại**, chỉ cần gõ:
```bash
cd ~/artcraft-ipad && agy
```
- Muốn xem/sửa file dạng giao diện VS Code Web: bấm nút **Open Editor** ở thanh trên cùng của Cloud Shell → mở thư mục `artcraft-ipad`.

### 2.4. Cách tắt đúng cách khi dùng xong
1. Trong khung chat của `agy`, gõ `/exit` *(hoặc bấm `Ctrl+D` hai lần)*.
2. Trong Terminal Cloud Shell, gõ `exit` rồi đóng tab Chrome.
3. Cloud Shell tự dừng phiên và không tính giờ nữa; mọi cài đặt, đăng nhập và code trong `$HOME` đều được giữ nguyên.

### 2.5. Quy tắc vàng để không bao giờ đầy ổ 5 GB của Cloud Shell
- **Không chạy `cargo build` / `cargo test` nặng lưu trong `$HOME`.**
- Quy trình chuẩn: sửa code bằng `agy` / `opencode` → `git commit && git push origin ipad-2020` → **GitHub Actions tự build WASM + test trên cloud với 16 GiB swap** → Hub tự cập nhật sau tối đa 15 phút (hoặc chạy `./scripts/cloud.sh deploy`).
- Kiểm tra dung lượng trống bất kỳ lúc nào: `df -h $HOME`.

---

## 3. Liên kết & sử dụng OpenCode (Bản Free) trên Tab S8

OpenCode đã được gắn sẵn thành MCP server **`opencode-worker`** (`tools/opencode-mcp/server.js`) trong `~/.gemini/config/mcp_config.json` (cho `agy`) và `.mcp.json` (cho `claude`).

### 3.1. Cách A — Dùng OpenCode làm Worker cho Antigravity (`agy`) để tiết kiệm quota Pro
1. Mở `agy` (`cd ~/artcraft-ipad && agy`).
2. Gõ `/mcp` để xác nhận 2 MCP đang hoạt động:
   - `artcraft-cloud` (`artcraft_status`, `artcraft_build_logs`, `artcraft_trigger`, `artcraft_handoff`, `artcraft_tablet_usb`)
   - `opencode-worker` (`opencode_status`, `opencode_run`)
3. Gõ `/usage` để theo dõi hạn mức gói Google AI Pro.
4. Giao việc nặng về đọc/viết/phân tích cho OpenCode bằng tiếng Việt tự nhiên, ví dụ:
   > *"Gọi `opencode_status` kiểm tra worker, sau đó giao `opencode_run` (model `opencode/mimo-v2.6-flash-free`) rà soát file X trong `forks/lightcraft`..."*

### 3.2. Cách B — Mở trực tiếp OpenCode để chat riêng bằng model miễn phí
```bash
cd ~/artcraft-ipad
opencode
```
- Gõ `/models` để chọn model miễn phí.
- Gõ `/connect` nếu muốn đăng nhập tài khoản OpenCode.
- Thoát: `/exit` hoặc `Ctrl+C` hai lần.

### 3.3. Danh sách Model Free của OpenCode & mẹo xử lý khi nghẽn
- Mặc định: `opencode/deepseek-v4.1-flash-free`
- Các model dự phòng tốt:
  - `opencode/mimo-v2.6-flash-free`
  - `opencode/nemotron-3.5-lightning-free`
  - `opencode/nemotron-3.5-super-vl-free`
  - `opencode/big-pickle`, `opencode/flint-v1.1-free`, `opencode/hy4-flash-free`, `opencode/iceman-free`, `opencode/muse-ember-1.1-free`, `opencode/subq-savant-1.4-free`, `opencode/tidepool-alpha-free`
- **Mẹo:** Vì là bản free nên giờ cao điểm có thể bị timeout hoặc xếp hàng. Hãy chia nhỏ yêu cầu (1–2 file mỗi lần gọi `opencode_run`), lưu `session` (`ses_...`) để hỏi tiếp, và đổi sang model free khác nếu model hiện tại chậm.

---

## 4. GitHub Codespaces Cloud Workspace (Khi cần IDE đầy đủ & ổ đĩa 32 GB)

### 4.1. Mở Workspace 1 chạm trên Tab S8 / iPad
1. Vào **https://codespaces.new/quocan3105/artcraft-ipad** *(hoặc bấm nút **Cloud Workspace ↗** trên góc phải Hub)*.
2. Chọn **2-core** (tiết kiệm 60 giờ miễn phí/tháng) hoặc **4-core · 8 GB RAM · 32 GB** → bấm **Create codespace**.
3. Lần đầu chờ 2–4 phút để `.devcontainer/post-create.sh` tự cài sẵn:
   - Rust `1.100.0` + `wasm32-unknown-unknown`, `trunk` `0.21.14`, `wasm-bindgen-cli` `0.2.129`, `binaryen` (`wasm-opt`).
   - Node.js 22, `gh` CLI, **Antigravity CLI (`agy`)**, **OpenCode CLI (`opencode`)**, **Claude Code CLI (`claude`)**.
   - Clone sẵn cả 4 fork nhánh `ipad-2020` vào `forks/` và tự gắn sẵn MCP `artcraft-cloud` + `opencode-worker`.
4. Để mở cả 5 repo trong cột Explorer: menu `☰` → **File** → **Open Workspace from File…** → chọn `artcraft.code-workspace`.

### 4.2. Các công cụ AI dùng được ngay trong Codespaces
- **Antigravity (`agy` — dùng gói Google AI Pro):** `agy login --no-browser` → `agy`
- **OpenCode (model free):** `opencode` (hoặc gọi qua MCP `opencode-worker` từ `agy`/`claude`)
- **Claude Code:** `claude` (tự đọc `CLAUDE.md` và `.mcp.json`)

### 4.3. Cách tắt Codespace để không bị trừ giờ miễn phí
- Vào **https://github.com/codespaces** → bấm **`•••`** → chọn **Stop codespace** (tuyệt đối **không chọn Delete** để giữ nguyên đăng nhập và cache; lần sau mở lại chỉ mất ~10 giây).

---

## 5. Bộ lệnh quản lý nhanh & Cổng MCP HTTP/LAN Gateway

### 5.1. Lệnh CLI 1 dòng (dùng được trên cả Cloud Shell và Codespaces)
```bash
./scripts/cloud.sh status               # Xem phiên bản live & trạng thái build 4 app + Hub
./scripts/cloud.sh build lightcraft     # Kích hoạt build cloud (photocraft|vectorcraft|lightcraft|cadcraft|all)
./scripts/cloud.sh deploy               # Deploy lại Hub GitHub Pages ngay lập tức
./scripts/cloud.sh logs lightcraft      # Xem 80 dòng log lỗi cuối cùng nếu build đỏ
./scripts/sync-forks.sh                 # Kéo cập nhật mới nhất của cả 4 fork nhánh ipad-2020
```

### 5.2. Bật Cổng MCP HTTP/SSE + Dashboard Ô Prompt AI Agent (cổng `4789`)
- **Trong Cloud Shell / Codespaces:**
  ```bash
  MCP_TOKEN=matkhaucuaban ./scripts/start-mcp.sh
  ```
  - Trên **Codespaces**: mở tab **PORTS** → bấm biểu tượng 🌐 ở cổng `4789` → có ngay địa chỉ HTTPS (`https://<codespace>-4789.app.github.dev/mcp`) điền sẵn vào **Ô Prompt cho AI Agent** để copy-paste cho bất kỳ AI client nào ở máy khác.
  - Trên **Cloud Shell**: bấm nút **Web Preview** (góc trên phải) → **Change port** → `4789`.
- **Trên PC Windows (nếu sau này có mở lại):**
  - Chế độ Local: chạy `C:\ARTCRAFT\tools\artcraft-mcp\start-gateway.cmd` (`http://127.0.0.1:4789/`).
  - Chế độ LAN (máy khác chung Wi-Fi): chạy `C:\ARTCRAFT\tools\artcraft-mcp\start-gateway-lan.cmd` (`0.0.0.0:4789`).

---

## 6. Tham số URL tối ưu nhanh trên Galaxy Tab S8 & iPad Pro 2020
| Tham số | Tác dụng | Áp dụng cho |
|---|---|---|
| `?scale=0.95` / `?scale=1.15` | Co giãn tỷ lệ UI giữ nguyên bố cục desktop | Cả 4 app |
| `?lock-angle=0` | Khóa góc xoay khung vẽ (nhận mọi số độ `-180..180`) | VectorCraft, PhotoCraft, CADCraft |
| `?lock-zoom` / `?lock-view` | Khóa Zoom hoặc khóa cứng toàn bộ khung xem | Cả 4 app |
| `?spen=eraser` | Gán nút hông S Pen thành tẩy thay vì chuột phải | VectorCraft, PhotoCraft |
| `?perf` | Hiện thanh HUD FPS / frame ms / RAM / Workers | PhotoCraft, LightCraft, CADCraft |
| `?webgl` | Ép chạy WebGL2 nếu muốn so sánh với WebGPU | VectorCraft, PhotoCraft, CADCraft |
| `?hd` / `?demo` / `?cjk` | Tắt giới hạn preview 1600px / bật lại ảnh mẫu / tải font tiếng Trung | LightCraft |
| `?sample` | Mở sẵn bản vẽ CAD mẫu | CADCraft |
