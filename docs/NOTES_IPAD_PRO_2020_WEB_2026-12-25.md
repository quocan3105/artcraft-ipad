# Take Note Quá Trình Tối Ưu & Deploy Web App cho iPad Pro 2020 (2026-12-25)

> **Mục tiêu:** Rà soát toàn bộ nhánh web app (`quocan3105/artcraft-ipad@main` + 4 fork `quocan3105/{photocraft,vectorcraft,lightcraft,cadcraft}@ipad-2020`), tham khảo & backport các fix ổn định từ nhánh native `android-tab-s8*`, xử lý triệt để toàn bộ lỗi, tối ưu mạnh dung lượng WASM / RAM 6 GB / 120 Hz ProMotion / Apple Pencil 2 / Magic Keyboard / PWA cho **iPad Pro 2020 (A12Z Bionic, 6 GB RAM, iPadOS Safari)**, build cloud trên GitHub Actions, deploy live GitHub Pages và kiểm chứng mô phỏng trực tiếp ở `1194×834`.
>
> **URL Live:** https://quocan3105.github.io/artcraft-ipad/  
> **Release đóng gói 4 app:** `quocan3105/artcraft-ipad` tag `ipad-web-latest`  
> **Live `versions.txt`:** `photocraft-ipad-2020@2026-12-25T01:52:23Z · vectorcraft-ipad-2020@2026-12-25T01:29:26Z · lightcraft-ipad-2020@2026-12-25T01:23:03Z · cadcraft-ipad-2020@2026-12-25T01:43:21Z`

---

## 1. Khảo sát hiện trạng trước khi sửa (Baseline Audit)

Đo trực tiếp trên `https://quocan3105.github.io/artcraft-ipad/` và mô phỏng trình duyệt ở `1194×834`:

1. **WASM phình cực lớn gây nặng RAM 6 GB & mở app chậm:**
   - **VectorCraft**: `265.4 MiB` raw (`87.4 MiB` gzip) — không có `[profile.wasm-release]`, Trunk biên dịch toàn bộ 300+ crate ở `-O3`, không `strip`, `panic="unwind"`, boot mất `27.5s` và tốn ~1.5 GB RAM JSC JIT trên Safari.
   - **PhotoCraft**: `139.0 MiB` raw (`49.2 MiB` gzip) — nâng cả các crate UI lớn (`photocraft-ui-egui`, `egui`, `eframe`) lên `opt-level = 2` + `wasm-opt -O2`.
   - **LightCraft**: `61.8 MiB` raw (`25.2 MiB` gzip), release zip tới `100.7 MiB` vì gói thừa các file `.gz`/`.br` mà GitHub Pages không sử dụng.
   - **CADCraft**: `61.1 MiB` raw (`24.1 MiB` gzip) — chưa có `[profile.wasm-release]`.
2. **Lỗi HTTP 404 & Console:**
   - Hub `/favicon.ico` trả về `404`.
   - PhotoCraft `/photo/fonts/manifest.txt` trả về `404` lúc khởi động.
3. **Lỗi UI che khuất ở màn hình iPad 11" (`1194×834`):**
   - **CADCraft**: Perf HUD (`LEFT_TOP`) che thanh menu `File Edit View Insert Format Tools Draw`, thanh Viewport Lock che icon `Dimension` bên trái.
   - **PhotoCraft / VectorCraft / LightCraft**: Icon emoji `🔒` dễ bị lỗi tofu trên một số font hệ thống; vị trí thanh Lock/HUD dễ va chạm trên chiều ngang `1194px`.
4. **Hạn chế trải nghiệm iPad Pro 2020:**
   - Thiếu preset `?dpr=1.5` (`iPad 120Hz Mát`) để giảm ~44% số pixel GPU A12Z phải tô mỗi khung hình 120 Hz.
   - Thiếu IndexedDB Autosave chống mất bài khi iPadOS Safari JetSam kill tab ở PhotoCraft.
   - Thiếu Web Share API (`navigator.share({ files })`) để xuất file thẳng vào Apple Photos / Files.
   - Thiếu các fix cảm ứng đã kiểm chứng tốt trên nhánh native `android-tab-s8*` (deadlock slider `RwLock` & kéo mượt `TOUCH_SAFE_SCROLL` ở LightCraft; `readout_interval` giữ panel mượt ở VectorCraft; trần 96 thumbnail GPU; tắt `background_prep` churn).
   - Thiếu cảnh báo & khóa `navigator.storage.persist()` trên Hub (chống Safari tự xóa CacheStorage/IDB sau 7 ngày).

---

## 2. Chi tiết tối ưu & sửa lỗi theo từng Repo

### A. PhotoCraft — `quocan3105/photocraft` (`ipad-2020`, commits `c160e08a6` → `34fe8351b` → `bf95f5b72`)
- **Profile WASM (`Cargo.toml`):** `[profile.wasm-release]` bật `strip = true`, `panic = "abort"`, `debug = false`; crate nguội (`photocraft-doc/io/vector/text/plugins/automation`, `craft-psd/affinity/cms`, `serde_json`, `usvg`, `naga`) để `opt-level = "z"`; UI (`egui`, `epaint`, `eframe`, `egui-wgpu`, `photocraft-ui-egui`, `photocraft-gpu`) để `"s"`; giữ nguyên hot path pixel/cọ (`photocraft-raster/color/paint` = `3`, `compose/algo` = `2`).
- **Trunk & Binaryen (`apps/photocraft-web/{Trunk.toml,index.html}`):** Pin `wasm_opt = "version_133"`, `data-wasm-opt="s"`, truyền tường minh `--enable-simd --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext --enable-mutable-globals`. Giữ **0 thẻ `<script>`** trong `index.html` để giữ xanh 100% unit test upstream (`!html.contains("<script")`); tham số `?dpr=` được áp dụng bằng Rust (`js_sys::Reflect::define_property`) trước khi `runner.start()`.
- **WebGPU Memory (`crates/ui-egui/src/canvas/gpu_canvas/setup.rs`):** Đặt `memory_hints: wgpu::MemoryHints::MemoryUsage` trên `wasm32`.
- **Apple Pencil 2 240 Hz & cử chỉ (`apps/photocraft-web/src/web.rs`):**
  - `pointermove` dùng capture + passive, gom mẫu 240 Hz qua `getCoalescedEvents()`.
  - Palm rejection grace `350 ms` kiểm tra `Touch.touchType === "stylus"`.
  - Cử chỉ **chạm 2 ngón Undo / 3 ngón Redo** bơm trực tiếp trong `raw_input_hook`.
  - Chặn `Event::Zoom` / `Ctrl+Wheel` khi bật khóa Zoom.
  - Bỏ lời gọi trùng `self.save_presets(ui.ctx())`.
  - Xuất file ưu tiên **Web Share API** (`try_ipad_share`), tự fallback `<a download>`.
- **IndexedDB Autosave (`apps/photocraft-web/src/indexed_autosave.rs`):**
  - Database riêng `photocraft.autosave` (v1), giới hạn `48 MiB`, khởi động chỉ đọc metadata (không tăng RAM), banner **Khôi phục / Bỏ qua** đẩy thẳng vào `Services::inbox`.
  - `AutosaveSchedule` theo dõi `first_dirty_ms`: chờ debounce `4s` sau khi ngừng nét và ép lưu sau `30s` vẽ liên tục, flush khi `visibilitychange` (hidden) & `pagehide`, kèm kiểm tra headroom `64 MiB`.
- **UI & 404 (`apps/photocraft-web/src/{viewport_lock.rs,web.rs}`, `.github/workflows/ipad-web.yml`):**
  - Đổi icon `🔒` → `●`, chuyển sang `egui::Id::unique`, đặt thanh Lock ở `CENTER_BOTTOM (0, -28)` và rút gọn Perf HUD góc `RIGHT_BOTTOM` để dư khoảng trống >220px ở `1194px`.
  - Luôn đóng gói `fonts/manifest.txt` vào bundle.

### B. VectorCraft — `quocan3105/vectorcraft` (`ipad-2020`, commits `15d4539526` → `1c4429ded9`)
- **Profile WASM (`Cargo.toml`):** Thêm `[profile.wasm-release]` (`opt-level = "s"`, `lto = "thin"`, `codegen-units = 16`, `strip = true`, `panic = "abort"`, `debug = false`; cold format/doc/pdf/eps/affinity/cad/svg/js/plugins/3d/ui-egui/naga/serde/hayro/krilla = `"z"`; hot `vello_cpu`, `vello_common`, `vectorcraft-render`, `vectorcraft-brush`, `vectorcraft-effects`, `linesweeper` = `3`, `trace` = `2`) → **giảm WASM từ `265.4 MiB` xuống `133.2 MiB` (-49.8%, -132.2 MiB raw!)**.
- **Trunk (`apps/vectorcraft-web/index.html`):** Gắn `data-cargo-profile="wasm-release" data-wasm-opt="s"` kèm cờ SIMD128/bulk-memory tường minh cho cả `vectorcraft-web` và `vectorcraft-plugin-worker`; thêm `?dpr=` pre-boot shim, manifest, `black-translucent`, spinner mượt.
- **Backport từ `android-tab-s8` (`crates/ui-egui/src/{lib.rs,app.rs,dock.rs}`):** Backport `readout_interval` (`0.12s`) + `wait_left` + `GeometryShown` panel-hold giúp kéo đối tượng/slider không kéo tụt FPS Inspector.
- **Tối ưu Web/iPad (`apps/vectorcraft-web/src/{web.rs,viewport_lock.rs}`):** `wgpu::MemoryHints::MemoryUsage`, `animation_time = 0.14`, `?perf` HUD (`RIGHT_BOTTOM`), chặn `Event::Zoom` khi khóa, cảnh báo `beforeunload`, quản lý hạn mức 5 MiB `localStorage` của Safari trong `BrowserStore::write`, Web Share API (`try_ipad_share`), thanh Lock `CENTER_BOTTOM` dùng `●` & `egui::Id::unique`.

### C. LightCraft — `quocan3105/lightcraft` (`ipad-2020`, commits `99ca7a0a7` → `7ebc679ec`)
- **Backport từ `android-tab-s8`:**
  - `crates/ui-egui/src/widgets/slider.rs`: sửa deadlock `RwLock` trong `publish()` (đọc `ui.input(...)` trước `ctx.data_mut(...)`) và bỏ qua `MemoView` khi thiết bị có cảm ứng (`has_touch_screen()`).
  - `crates/ui-egui/src/panels/right.rs`: bật `TOUCH_SAFE_SCROLL` (`DragScroll::Never`) + `step_touch_scroll` (cuộn dọc quán tính theo hướng, nhường ngay cho kéo ngang slider & Tone Curve/Color Wheel).
  - `crates/ui-egui/src/panels/detail.rs`: cử chỉ `touch_loupe_swipe` trên `wasm32` + cảm ứng (vuốt trái/phải đổi ảnh, vuốt xuống về lưới).
  - `crates/ui-egui/src/panels/grid.rs`: giới hạn VRAM tối đa `MAX_THUMB_TEXTURES = 96` trên `wasm32` & `android` (thay vì 600).
- **Tối ưu Safari & WASM (`Cargo.toml`, `xtask/src/web.rs`, `apps/lightcraft-web/{index.html,src/web.rs,src/viewport_lock.rs}`):**
  - Tắt quét nền `background_prep` toàn thư viện lúc mở app, giữ `ahead = 1` prefetch.
  - Thêm `install_background_flush` khi `visibilitychange` (hidden) + `pagehide` bảo vệ dữ liệu OPFS/IDB trước JetSam.
  - Web Share API (`try_ipad_share`), `?dpr=` shim, `<link rel="modulepreload">` & `<link rel="preload">`, Perf HUD 1 dòng ở `RIGHT_TOP (-8, 28)`, thanh Lock ở `CENTER_BOTTOM (0, -34)`.
  - Giữ toàn bộ pixel/RAW/develop/engine ở `opt-level = 3/2`, hạ UI/cold crates về `"s"`/`"z"`, chuyển `wasm-opt` sang `-Os` và xóa `.gz`/`.br` thừa trong zip (`100.7 MiB → 35.3 MiB`, **-64.9%**).

### D. CADCraft — `quocan3105/cadcraft` (`ipad-2020`, commits `5fe594a2` → `02fcb370` → `156b64c2`)
- **Profile WASM (`Cargo.toml`, `apps/cadcraft-web/{Trunk.toml,index.html}`):** Thêm `[profile.wasm-release]` (`strip = true`, `panic = "abort"`, cold `io/doc/ui-egui/naga/serde_json/krilla/hayro-interpret` = `"z"`, hot `cadcraft-geom/render/constraints` = `3`), Binaryen `version_133` + `wasm-opt -Os` với cờ SIMD128/bulk-memory → **giảm WASM từ `61.1 MiB` xuống `39.4 MiB` (-35.6%)**.
- **Cảm ứng, bàn phím & WebGPU (`apps/cadcraft-web/src/{tablet.rs,download.rs,main.rs}`):**
  - `install_palm_rejection` không chặn `Touch.touchType === "stylus"`; `install_keyboard_guard` chạy capture phase và bỏ qua `<input>`/`<textarea>` ngoài.
  - `wgpu::MemoryHints::MemoryUsage`, `?dpr=` shim, cảnh báo `beforeunload`, Web Share API (`try_ipad_share`).
- **UI không che khuất 100% (`apps/cadcraft-web/src/{viewport_lock.rs,main.rs}`):**
  - Đặt thanh Viewport Lock ở vùng trống bên phải thanh menu (`RIGHT_TOP -10, 31`, popup ở `RIGHT_TOP -10, 62`).
  - Đặt Perf HUD ở vùng trống bên phải thanh tab tài liệu (`RIGHT_TOP -10, 59`).
  - Không đè lên thanh menu `File Edit View...`, cột `Tool Sets`/`Dimension`/`Leader`, ô lệnh `>_ Type a command`, hay bảng `Properties`.

### E. Hub PWA & Unified Cloud CI — `quocan3105/artcraft-ipad` (`main`, commits `c32f7ef` → `15a87e3`)
- **Hub PWA (`site/{index.html,sw.js,manifest.webmanifest,favicon.ico}`):**
  - Tạo `site/favicon.ico` (sửa lỗi 404).
  - Đồng bộ `manifest.webmanifest` (`#0b0d11`, icon `maskable`, shortcuts `?dpr=1.5`).
  - Service Worker `craft-studio-tablet-v6` precache đầy đủ icon, worker loader + sibling `.wasm`/`.js`, `photo/fonts/manifest.txt`, phát sự kiện `PREWARM_PROGRESS`/`PREWARM_DONE`/`APP_UPDATED`.
  - Thêm tab **iPad Pro 2020 Studio** (mặc định trên iPadOS/Desktop; Android vẫn mặc định **APK Native Tab S8**): nút **Khóa bộ nhớ bền vững** (`navigator.storage.persist()`), đo quota lưu trữ thực tế, nút khởi chạy 1 chạm `iPad 120Hz Mát` (`?dpr=1.5`) trên cả 4 card, nâng cấp Stylus Probe đếm tần số `getCoalescedEvents()`, sửa nhãn Web Share API không chứa thẻ HTML chưa escape.
- **Unified CI/CD (`.github/workflows/{ipad-web-build.yml,deploy.yml}`):**
  - Tạo workflow `ipad-web-build.yml` build + unit test song song cả 4 fork nhánh `ipad-2020` trực tiếp từ `quocan3105/artcraft-ipad` (có 16 GiB swap + `Swatinem/rust-cache@v2` + input `app` chọn `all` hoặc từng app), xuất bản lên release `ipad-web-latest` và tự động gọi `deploy.yml`.
  - Cập nhật `deploy.yml` tự so sánh `updatedAt` lấy bản mới hơn giữa `quocan3105/artcraft-ipad@ipad-web-latest` và `quocan3105/<app>@ipad-latest` (fallback upstream `storytold/*`), xóa sạch `.gz`/`.br` thừa và bảo đảm `_site/photo/fonts/manifest.txt` luôn tồn tại.

---

## 3. Các sự cố kỹ thuật phát hiện & bài học kinh nghiệm trong quá trình build/test

1. **GitHub Actions bị tắt trên 4 repo fork (`HTTP 422: Actions has been disabled for this repository`):**
   - `actions/permissions` báo `enabled: true` nhưng cả `push` lẫn `workflow_dispatch` đều không kích hoạt được trên 4 fork, trong khi `quocan3105/artcraft-ipad` chạy Actions bình thường.
   - **Giải pháp:** Tập trung build & test song song 4 fork qua `.github/workflows/ipad-web-build.yml` ngay trong `quocan3105/artcraft-ipad` (checkout `quocan3105/<app>@ipad-2020`), xuất bản lên release `ipad-web-latest` và để `deploy.yml` ưu tiên mốc thời gian mới nhất.
2. **`strip = true` làm `wasm-opt` báo lỗi `SIMD operations require SIMD [--enable-simd]`:**
   - Khi bật `strip = true` trong `[profile.wasm-release]`, custom section `target_features` bị xóa khỏi `.wasm`, nên Binaryen (`wasm-opt`) không tự nhận ra module có lệnh `v128.load`/`v128.store`.
   - **Giải pháp:** Pin `wasm_opt = "version_133"` trong `Trunk.toml` và truyền tường minh `data-wasm-opt-params="--enable-simd --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext --enable-mutable-globals"` trong `index.html` của PhotoCraft, VectorCraft và CADCraft.
3. **Unit test `indexed_autosave::tests::debounces_and_forces_autosave` bắt bug thực tế:**
   - Bản đầu tiên đặt `since_save = FORCE_SAVE_MS` khi `last_save_ms == 0.0`, khiến nét vẽ đầu tiên kích hoạt autosave ngay lập tức giữa nét thay vì chờ debounce 4s.
   - **Giải pháp:** Thay bằng `first_dirty_ms` để luôn chờ debounce `4s` lúc ngừng vẽ hoặc `30s` kể từ đầu chuỗi vẽ liên tục → `39/39` unit tests của `photocraft-web` pass.
4. **Kiểm chứng trực quan ở `1194×834` bắt 3 lỗi hiển thị nhỏ và đã sửa dứt điểm:**
   - Nhãn `Web Share API` trên Hub chứa chuỗi `<a download>` bị `innerHTML` parse thành `()` → đổi thành `(tải file trực tiếp)`.
   - Perf HUD PhotoCraft quá dài chạm mép phải thanh Lock ở `1194px` → rút gọn định dạng, tạo khoảng trống >220px.
   - Thanh Lock & Perf HUD CADCraft lúc đầu ở đáy chạm ô lệnh `>_ Type a command` và hàng `Annotation scale` của `Properties` → đưa lên vùng trống góc phải của thanh menu (`y=31`) và thanh tab (`y=59`), kiểm chứng ảnh thực tế 0 pixel che khuất.

---

## 4. Bảng tổng hợp kết quả cuối cùng (Live Production)

| Hạng mục | Trước | Sau | Chênh lệch | CI Run / Commit |
|---|---|---|---|---|
| **PhotoCraft WASM (raw / gzip)** | `139.0 / 49.2 MiB` | **`103.6 / 39.8 MiB`** | **`-25.5%` / `-19.0%`** | `bf95f5b72` · [#51702819664](https://github.com/quocan3105/artcraft-ipad/actions/runs/51702819664) |
| **VectorCraft WASM (raw / gzip)** | `265.4 / 87.4 MiB` | **`133.2 / 57.1 MiB`** | **`-49.8%` / `-34.6%`** | `1c4429ded9` · [#51697532384](https://github.com/quocan3105/artcraft-ipad/actions/runs/51697532384) |
| **VectorCraft Boot (`1194×834`)** | `27.5s` | **`6.5s`** | **Nhanh gấp >4.2×** | Live browser QA |
| **LightCraft WASM / Zip** | `61.8 MiB` / `100.7 MiB` | **`53.4 MiB` / `35.3 MiB`** | **`-13.6%` / `-64.9%`** | `7ebc679ec` · [#51698810967](https://github.com/quocan3105/artcraft-ipad/actions/runs/51698810967) |
| **CADCraft WASM (raw / gzip)** | `61.1 / 24.1 MiB` | **`39.4 / 18.2 MiB`** | **`-35.6%` / `-24.5%`** | `156b64c2` · [#51702823226](https://github.com/quocan3105/artcraft-ipad/actions/runs/51702823226) |
| **Tổng 4 WASM chính (raw / gzip)** | `527.3 / 185.9 MiB` | **`329.6 / 137.6 MiB`** | **`-37.5% (-197.7 MiB)`** | Deploy [#51704931836](https://github.com/quocan3105/artcraft-ipad/actions/runs/51704931836) |
| **HTTP 404 & Console Errors (5 trang)** | 2 lỗi 404 (`/favicon.ico`, `fonts/manifest.txt`) | **0 lỗi 404 / 0 console error** | **Sạch 100%** | Live browser QA (`1194×834`) |

---

## 5. Cách rebuild từng app hoặc toàn bộ khi cần về sau

```bash
# Build lại toàn bộ 4 app từ nhánh ipad-2020 và tự deploy lên GitHub Pages
gh workflow run ipad-web-build.yml --ref main -R quocan3105/artcraft-ipad -f app=all

# Hoặc build riêng từng app (tận dụng Cargo cache >1 GB, xong trong ~5-15 phút)
gh workflow run ipad-web-build.yml --ref main -R quocan3105/artcraft-ipad -f app=photocraft
gh workflow run ipad-web-build.yml --ref main -R quocan3105/artcraft-ipad -f app=vectorcraft
gh workflow run ipad-web-build.yml --ref main -R quocan3105/artcraft-ipad -f app=lightcraft
gh workflow run ipad-web-build.yml --ref main -R quocan3105/artcraft-ipad -f app=cadcraft
```
