# HANDOFF — Craft Studio Tablet (Galaxy Tab S8 S Pen + iPad Pro 2020)

> Cập nhật: **2026-12-19 16:58 (+07:00)**  
> **Trạng thái an toàn tắt máy:** Toàn bộ 3 repo local (`artcraft-ipad`, `forks/photocraft`, `forks/vectorcraft`) đều **sạch 100%** (`git status` trống), đã commit & push đầy đủ lên GitHub, **không còn tiến trình nền nào trên máy Windows**. Mọi bản build và auto-deploy (mỗi 15 phút) đang chạy hoàn toàn tự động trên GitHub Actions.

---

## 1. Hồ sơ thiết bị & Chiến lược chung

- **Codebase hợp nhất** cho cả **Samsung Galaxy Tab S8 (Snapdragon 8 Gen 1 · Adreno 730 · 120 Hz · S Pen Hover & nút hông · Book Cover Keyboard / DeX)** và **iPad Pro 2020 (A12Z · 6 GB RAM · iPadOS 27 · Apple Pencil 2 · Magic Keyboard)**.
- **Giao diện:** Giữ nguyên bố cục desktop kiểu Illustrator / Photoshop trên cả Tablet & DeX (`touch_workspace = false` trừ khi `?touch-ui`).
- **Ràng buộc tài nguyên:** KHÔNG chạy `cargo`, `rustc`, `trunk`, `docker` trên máy Windows; 100% build/test chạy trên GitHub Actions (đều có 16 GiB swap + Cargo cache).

---

## 2. Trạng thái Live & Cloud Builds (16:58 ngày 19/12/2026)

- **Trang Hub đang LIVE:** https://quocan3105.github.io/artcraft-ipad/
  - Đã deploy xong bản Hub mới ([#50473152489](https://github.com/quocan3105/artcraft-ipad/actions/runs/50473152489), commit `367fabe`):
    - **Service Worker v3 (`Stale-While-Revalidate`)** trong `site/sw.js` → mở app lần sau tức thì (<10 ms) & dùng offline hoàn toàn.
    - Nút **Tải sẵn offline (Pre-warm)** trên Hub tải trước cả VectorCraft & PhotoCraft vào cache.
    - **Ô kiểm tra S Pen / Apple Pencil trực tiếp (Probe)** đo `pointerType`, `pressure`, `tiltX/Y`, `button`, `buttons`, Hover.
    - Bảng theo dõi trạng thái GitHub Actions live + lịch auto-deploy **mỗi 15 phút** (`*/15 * * * *`, tự bỏ qua sau ~5s nếu chưa có release mới).

| Repo | Nhánh | Commit | Workflow Run đang chạy | Điểm mới trong đợt build này |
|---|---|---|---|---|
| [quocan3105/photocraft](https://github.com/quocan3105/photocraft/tree/ipad-2020) | `ipad-2020` | `26273ca` | [#50473324677](https://github.com/quocan3105/photocraft/actions/runs/50473324677) (`in_progress`) | **WASM `+simd128,+bulk-memory`**, `opt-level=2` + `wasm-opt -O2`, **Single-WASM Native Code Cache** (<1s launch), **Viewport Lock** (`viewport_lock.rs`: Khóa Góc theo độ / Khóa Zoom / Khóa Khung), **S Pen Hover + `?spen=eraser`**, chặn `contextmenu`, chống vuốt Back Android, Keyboard Lock fullscreen (`Ctrl+T/W/N/R`), trần RAM theo thiết bị (iPad 2200 MiB, Android 2600–3000 MiB), `?perf` HUD. |
| [quocan3105/vectorcraft](https://github.com/quocan3105/vectorcraft/tree/ipad-2020) | `ipad-2020` | `ac1fd07` | [#50473465113](https://github.com/quocan3105/vectorcraft/actions/runs/50473465113) (`pending`/`running`) | **Instant non-blocking boot** (đẩy `load_startup_fonts` ra nền), **WASM `+simd128,+bulk-memory` + `wasm-opt -O2`**, **Viewport Lock** (`viewport_lock.rs`: Khóa Góc theo độ / Khóa Zoom / Khóa Khung), **S Pen `?spen=eraser`**, chặn `contextmenu`, Keyboard Lock fullscreen, `HighPerformance` GPU, sửa `-R` cho job `publish` + 16 GiB swap. |

---

## 3. Lệnh kiểm tra nhanh khi mở lại máy

```powershell
# 1. Xem kết quả 2 build cloud
gh run list -R quocan3105/photocraft -L 3
gh run list -R quocan3105/vectorcraft -L 3
gh run list -R quocan3105/artcraft-ipad -L 3

# 2. Nếu build nào lỗi, xem log bước fail
gh run view 50473324677 -R quocan3105/photocraft --log-failed
gh run view 50473465113 -R quocan3105/vectorcraft --log-failed

# 3. Kiểm tra phiên bản đang live trên Pages
(Invoke-WebRequest "https://quocan3105.github.io/artcraft-ipad/versions.txt" -UseBasicParsing).Content

# 4. Nếu release mới đã có nhưng chưa tới chu kỳ 15 phút, kích hoạt deploy ngay
gh workflow run deploy.yml -R quocan3105/artcraft-ipad
```

---

## 4. Việc tiếp theo (vòng sau)

1. Mở https://quocan3105.github.io/artcraft-ipad/ trên **Galaxy Tab S8** (và/hoặc iPad Pro 2020):
   - Chạm/Hover S Pen + bấm nút hông trong ô **Kiểm tra S Pen** để xác nhận mã `button`/`buttons` thực tế.
   - Bấm **Tải sẵn offline (Pre-warm)** để cache cả 2 app trước khi dùng offline.
   - Test **Khóa góc** (`0°`, nhập số độ bất kỳ, `Góc hiện tại`), **Khóa Zoom**, **Khóa Khung** ở thanh nổi góc dưới trái của cả 2 app.
   - Test **`PhotoCraft (Perf HUD)`** để kiểm tra bước nhảy FPS sau khi bật `+simd128` + `-O2` + Single-WASM Code Cache.
2. Triển khai tiếp Giai đoạn 4 & 5B còn lại trong kế hoạch (`ke_hoach_tab_s8_spen.md` và `DESIGN_PHOTOCRAFT_AUTOSAVE.md`):
   - **PhotoCraft `Services::pen_barrel`** (`BarrelRightClick` cho Alt+nút hông kéo đổi cỡ cọ trên S Pen) và cơ chế `pen_seen` tách bút/ngón tay.
   - **Web Share API** (`navigator.share({ files })` fallback `<a download>`) cho PhotoCraft & VectorCraft.
   - **IndexedDB Autosave** cho PhotoCraft theo [DESIGN_PHOTOCRAFT_AUTOSAVE.md](file:///c:/ARTCRAFT/DESIGN_PHOTOCRAFT_AUTOSAVE.md).
   - **Pre-warm GPU compositor** sau frame đầu (PhotoCraft) + quản lý `?dpr=1.5` chống nóng 120 Hz.


---

## Cập nhật LightCraft (2026-12-20)
- **Fork & nhánh:** `quocan3105/lightcraft` (`ipad-2020`, `c:\ARTCRAFT\forks\lightcraft`, commit `a3645dd`).
- **Tối ưu web tablet:**
  - `.cargo/config.toml`: bật WASM `+simd128,+bulk-memory,+nontrapping-fptoint,+sign-ext` cho Web Workers RAW/develop và toàn bộ pipeline.
  - `Cargo.toml` (`[profile.web.package]`): nâng `egui`, `epaint`, `eframe`, `egui_glow`, `lightcraft-ui-egui`, `lightcraft-engine`, `lightcraft-film`, `lightcraft-denoise-core`, `lightcraft-inpaint`, `lightcraft-merge`, `lightcraft-catalog` lên `opt-level = 2` (giữ các crate per-pixel/RAW/codec ở `opt-level = 3`).
  - `xtask/src/web.rs`: bổ sung `--enable-simd` cho `wasm-opt -O2`.
  - `apps/lightcraft-web/index.html`: meta PWA + safe-area + `touch-action: none` + `overscroll-behavior: none`; chỉ tải font tiếng Trung ~16 MB (`lightcraft_zh_hans.otf`) khi trình duyệt ưu tiên `zh` hoặc có `?cjk`, giảm >50% dung lượng mở app lần đầu.
  - `apps/lightcraft-web/src/viewport_lock.rs` & `tablet.rs`: thanh nổi `🔒 Zoom` / `🔒 Khung` (`?lock-zoom`, `?lock-view`), `?scale=0.75..1.75`, `?perf` HUD, `animation_time = 0.14`, số Web Workers & preview cache tự điều chỉnh theo RAM (2 worker trên iPad 6 GB tránh Jetsam, 3 trên Tab S8), chặn `contextmenu`, palm rejection khi dùng S Pen/Apple Pencil, chặn vuốt Back cạnh trái Android, Fullscreen Keyboard Lock (`navigator.keyboard.lock`) và bảo vệ phím tắt `Cmd/Ctrl`.
  - `.github/workflows/ipad-web.yml`: chạy song song `test-web` + `build-web` (16 GiB swap + `binaryen` `wasm-opt -O2`) → phát hành release `ipad-latest` (`lightcraft-web-ipad.zip`).
  - Lượt build cloud đầu tiên: `https://github.com/quocan3105/lightcraft/actions/runs/50521931612`.
- **Hub & MCP:**
  - `quocan3105/artcraft-ipad` (`main`, `776233d`): thêm thẻ LightCraft (`/light/`), icon `lightcraft-256.png`, Service Worker `v4` (SWR cho file không hash của LightCraft + prewarm cả 3 app), `deploy.yml` có fallback tự lấy bản stable upstream `v0.23.0` trong lúc chờ `ipad-latest`.
  - `c:\ARTCRAFT\tools\artcraft-mcp\server.js` (`v1.1.0`): bổ sung `lightcraft` vào `artcraft_status`, `artcraft_build_logs`, `artcraft_trigger`.


---

## Cập nhật MCP HTTP/LAN Gateway, Thiết kế lại Hub & CADCraft (2026-12-20)
- **ArtCraft MCP HTTP/LAN Gateway (`v1.2.0`, `C:\ARTCRAFT\tools\artcraft-mcp\`):**
  - `server.js` (cập nhật qua OpenCode worker): thêm `cadcraft` (đủ 4 app + Hub), export `handleJsonRpc` & `callTool`, giữ nguyên 100% stdio MCP.
  - `gateway.js` + `dashboard.html`: cổng HTTP Streamable MCP (`POST /mcp`) + SSE (`GET /sse` + `POST /messages`) + Dashboard Web Dark Studio (`GET /`, mặc định cổng `4789`), tự dò IP LAN (`192.168.1.143`, v.v.), có tùy chọn xác thực Bearer/`?token=`, **Ô Prompt copy-paste cho AI Agent** với 4 preset + ô nhập thêm yêu cầu, tab JSON cấu hình 1 chạm (Antigravity, Cursor, OpenCode, Stdio), và panel trạng thái live `/api/status`.
  - Launcher 1 chạm: `start-gateway.cmd` (Local `127.0.0.1:4789`) và `start-gateway-lan.cmd` (Local + LAN `0.0.0.0:4789`).
- **Hub Craft Studio Tablet thiết kế lại (`quocan3105/artcraft-ipad`, `main`, commit `7be1b40`):**
  - `site/index.html`: giao diện Dark Creative Studio chuyên nghiệp, siêu nhẹ (pure CSS + vanilla JS, 0 blur/animation nền nặng), lưới 2×2 cho **VectorCraft · PhotoCraft · LightCraft · CADCraft** (mỗi card tích hợp preset nhanh gọn), thanh 4 tab phía dưới (**MCP & AI Prompt**, **Cloud Build 4 Apps**, **Kiểm tra S Pen / Pencil**, **Phần cứng & Mẹo**).
  - `site/sw.js` (`v5`): pre-warm offline cả 4 app (`VC/PC/LC/CAD`).
  - `.github/workflows/deploy.yml`: tích hợp CADCraft (`/cad/`) với fallback `v0.22.1` tự động nâng cấp lên `ipad-latest` khi build cloud xong.
- **CADCraft (`quocan3105/cadcraft`, `ipad-2020`, `c:\ARTCRAFT\forks\cadcraft`, commit `0c44297`):**
  - Bật WASM `+simd128,+bulk-memory,+nontrapping-fptoint,+sign-ext`, `data-wasm-opt="2"`, `PowerPreference::HighPerformance`, `?scale=`, `?perf` HUD, `animation_time = 0.14`, Viewport Lock (`🔒 Góc twist / Zoom / Khung`), palm rejection & phím tắt tablet.
  - Cloud build đầu tiên: `https://github.com/quocan3105/cadcraft/actions/runs/50524763141`.
- **LightCraft rebuild (`quocan3105/lightcraft`, `ipad-2020`, commit `c78c229`):**
  - Sửa lỗi `raw.modifiers` trên egui 0.37; lượt rebuild với cache nóng: `https://github.com/quocan3105/lightcraft/actions/runs/50524490689`.


---

## Cập nhật LightCraft Slider Fix & GitHub Cloud Workspace (2026-12-20)
- **LightCraft (`quocan3105/lightcraft`, `ipad-2020`, `4aa6e26`, build `#50528305775` XANH):**
  - Sửa kéo thanh thông số (slider) bằng ngón tay / Apple Pencil / S Pen (`crates/ui-egui/src/widgets/slider.rs` `row_engaged`, `apps/lightcraft-web/src/tablet.rs` `RightPanelTouchFilter`).
  - Bỏ sạch ảnh mẫu khi mở LightCraft (`seed_demo = false`) + tự dọn ảnh mẫu cũ (`crates/engine/src/demo.rs` `demo::purge`) không đụng ảnh người dùng import.
  - Giới hạn preview khung xem `1600px` trên tablet (`?hd` để tắt) + hoãn `save()` lúc đang kéo slider.
- **GitHub Cloud Workspace không cần laptop (`quocan3105/artcraft-ipad`, `main`):**
  - Mở ngay trên Tab S8 / iPad / mọi trình duyệt: `https://codespaces.new/quocan3105/artcraft-ipad`
  - `.devcontainer/devcontainer.json` + `post-create.sh`: cài sẵn Rust `1.100.0` + `wasm32`, `trunk`, `wasm-bindgen-cli`, `binaryen`, Node 22, `gh`, **Claude Code CLI** (`claude`), tự clone cả 4 fork `ipad-2020` vào `forks/`, mở sẵn cổng `4789` (MCP Gateway HTTPS).
  - `artcraft.code-workspace`, `CLAUDE.md`, `AGENTS.md`, `.mcp.json`, `.vscode/mcp.json`, `tools/artcraft-mcp/` (`v1.3.0` đa nền tảng Windows + Linux Codespaces HTTPS), `scripts/{sync-forks.sh, cloud.sh, start-mcp.sh}`, `docs/{HANDOFF.md, DESIGN_PHOTOCRAFT_AUTOSAVE.md, CLOUD_WORKSPACE_GUIDE.md, plans/*}`.


---

## Cập nhật Native ARM64 Android APKs cho Galaxy Tab S8 (2026-12-23)
- **Chia việc zero-conflict:**
  - **Antigravity:** `quocan3105/lightcraft` (`android-tab-s8`), `quocan3105/cadcraft` (`android-tab-s8`), `quocan3105/artcraft-ipad` (`main`).
  - **Claude Code:** `quocan3105/photocraft` (`android-tab-s8`), `quocan3105/vectorcraft` (`android-tab-s8`).
  - Cả 4 bản Web trên nhánh `ipad-2020` được giữ nguyên vẹn và hoạt động độc lập.
- **2 APK Native ARM64 do Antigravity phụ trách đã build XANH 100% trên GitHub Actions & phát hành lên GitHub Release `android-tab-s8-latest`:**
  1. **LightCraft Native ARM64 (`quocan3105/lightcraft`, `android-tab-s8`, commit `21bb6a1`, run `#51296014588` XANH):**
     - Asset: `LightCraft-TabS8-arm64.apk` (~142,6 MB / `149,557,054` bytes)
     - Direct URL: `https://github.com/quocan3105/lightcraft/releases/download/android-tab-s8-latest/LightCraft-TabS8-arm64.apk`
     - Tối ưu Snapdragon 8 Gen 1 (`+neon,+fp16,+dotprod,+lse,+rcpc`, `opt-level=3`, thin LTO), Adreno 730 Vulkan/GL, 120 Hz `preferredDisplayModeId`, Samsung DeX, `GameActivity 4.4.0`, SAF picker + `Inbox/`, kéo slider mượt bằng tay/S Pen, bỏ ảnh mẫu khởi động, `ViewportLock` & thanh công cụ gọn cho tablet.
  2. **CADCraft Native ARM64 (`quocan3105/cadcraft`, `android-tab-s8`, commit `6020c20`, run `#51293788087` XANH):**
     - Asset: `CADCraft-TabS8-arm64.apk` (~105,9 MB / `111,030,880` bytes)
     - Direct URL: `https://github.com/quocan3105/cadcraft/releases/download/android-tab-s8-latest/CADCraft-TabS8-arm64.apk`
     - Tối ưu Snapdragon 8 Gen 1 (`+neon,+fp16,+dotprod,+lse,+rcpc`, `opt-level=3`, thin LTO), Adreno 730 Vulkan/GL, 120 Hz, Samsung DeX, `GameActivity 4.4.0`, SAF picker + `Inbox/`, `ViewportLock` (khóa góc theo độ / khóa zoom / khóa khung).
- **Hub (`quocan3105/artcraft-ipad`, `main`, commit `44dd269`):** Đã tích hợp tab **APK Native Tab S8 (4 Apps)** dẫn thẳng tới link tải `android-tab-s8-latest` của cả 4 app.
- **Trạng thái Claude Code (read-only lúc 2026-12-23T09:40Z):** `quocan3105/photocraft` đã chạy workflow `Android Tab S8 APK Build` (`#51292599782`, `in_progress`); `quocan3105/vectorcraft` chưa có run `android-tab-s8`.


---

## Cập nhật Stress-Test & Tối ưu Triệt để trên Galaxy Tab S8 Thực Tế (2026-12-24)
- **Thiết bị kiểm chứng live qua ADB (`R52W40BNMSH`):** Samsung Galaxy Tab S8 (`SM-X700`, Android 16 / SDK 36, Snapdragon 8 Gen 1, Adreno 730, 120 Hz, `7.12 GiB` MemTotal).
- **CADCraft Native v2 (`quocan3105/cadcraft`, `android-tab-s8`, commit `e5bc8fb`, build `#51499950811` XANH, `versionCode = 2`):**
  - Kiểm chứng thực tế bản vẽ **20,000 thực thể DXF (`stress_20k.dxf`)**: `GL mtrack` **216 MB → 51.6 MB (-76%)**, `Graphics` **344.6 MB → 180.2 MB (-48%)**, `TOTAL PSS` **454.4 MB → 301.0 MB (-34%)**, GPU 99th = `5 ms`, sửa lỗi `data_dir` & bật hardware stencil (`Stencil8`).
- **LightCraft Native v7 (`quocan3105/lightcraft`, `android-tab-s8`, commit `ed0f012`, build `#51556275807` XANH, `versionCode = 7`):**
  - Sửa tận gốc `RwLock` self-deadlock trong `crates/ui-egui/src/widgets/slider.rs` (`ui.input` lồng trong `ctx.data_mut`) khiến app đơ cứng ngay khi chọn ảnh đầu tiên.
  - Mặc định **Zero-Copy Window Vulkan GPU** (1 Vulkan device duy nhất trên Adreno 730), `with_fs()` native decoders, ngân sách RAM `384 MiB`, `2` worker threads, trần VRAM thumbnail `96` ảnh, `preview_limit = 1600px`, tắt background prep churn toàn thư viện (`ahead = 1`), tự trim GPU pool về `16 MiB` + Scudo `mallopt(M_PURGE_ALL, 0)` mỗi 6 giây rảnh & `onTrimMemory`, sửa mặc định thư mục Export + tự đồng bộ ảnh xuất thẳng vào **Samsung Gallery (`Pictures/LightCraft` qua `MediaStore`)**, thanh batch 1 chạm (`Import · All · Auto · Copy · Paste · Prev · AutoSync · Export · Lock Zoom · Lock Frame · UI-/+ · FPS`).
  - **Kết quả stress-test trên Tab S8:** Idle `GL mtrack = 36.3 MB` (**-84%**), `TOTAL PSS = 292.8 MB` (**-38%**); **60 ảnh 12MP (~150 MB)** cuộn nhanh `TOTAL PSS = 435.9 MB`; Detail 30 ảnh + Filmstrip `TOTAL PSS = 742 MB`; **Batch Export 10 ảnh 12MP** `<10s` (`TOTAL PSS = 559 MB`), 10/10 ảnh tự xuất hiện trong `/sdcard/Pictures/LightCraft/` (Samsung Gallery), `0` đơ/crash.
- **LightCraft Native v8 (`quocan3105/lightcraft`, `android-tab-s8`, commit `c12d4ca`, build `#51566388623` XANH, `versionCode = 8`, `142.8 MB`):**
  - Sửa tận gốc lỗi thanh trượt chỉ click được chứ không kéo được trên cảm ứng: tắt `DragScroll::OnTouch` (`TOUCH_SAFE_SCROLL`) để egui không tước `Sense::DRAG` của `craft::ui` (`drag_elsewhere`), thay bằng cuộn dọc theo hướng có quán tính mượt (`step_touch_scroll`), bỏ qua `MemoView` trên cảm ứng và tăng cỡ nút kéo `ControlSize::Md`, gỡ `RightPanelTouchFilter` cũ.
  - Bổ sung cử chỉ vuốt một ngón ở Detail (vuốt trái/phải đổi ảnh, vuốt xuống đóng về Grid), prefetch trước `2` ảnh kề nhau ở `1600px`, và nút nhanh `Grid · < · > · B/A` trên thanh tablet.
  - Đã kiểm chứng thực tế qua ADB trên Tab S8: kéo mượt **9/9 thanh trượt** liên tiếp sau khi đã chạm màn hình (`Exposure +3.4`, `Contrast +54`, `Highlights -68`, `Shadows +73`, `Whites +44`, `Temp +59`, `Tint -58`, `Vibrance +68`, `Saturation -50`), cuộn dọc không nhảy thông số (`76 fps`), vuốt chuyển ảnh & vuốt xuống đóng về Grid hoạt động tức thì.
- **PhotoCraft Native Android (`quocan3105/photocraft`, `android-tab-s8`, commit `d806873`, build `#51575378295` XANH, `versionCode = 7`, `211.9 MB`):**
  - Tối ưu nhiệt độ, hiệu năng & thao tác S Pen: tự điều chỉnh tần số quét **120 Hz ↔ 60 Hz** theo `PowerManager.OnThermalStatusChangedListener`, tự nhả nhân Cortex-X2 nóng nhất khi máy ấm (`cores [4, 5, 6]`), giới hạn Rayon `4` luồng, `wgpu::MemoryHints::MemoryUsage`, trần RAM `35%` trên tablet ≤8 GB, `onTrimMemory` autosave, giảm poll rảnh `120 → 500 ms`, Palm Rejection cả khi hover + 250 ms sau khi nhấc S Pen, lọc rung hover `< 0.6 px`, chặn `Event::Zoom` khi khóa khung, nút nhanh **`Undo` / `Redo`** + HUD `RAM & Nhiệt độ`.
  - Kiểm chứng live qua ADB trên Tab S8: `Adreno 730 (Vulkan)`, `4 worker threads`, idle `GL mtrack = 65.6 MB` (`TOTAL PSS = 395.7 MB`), vẽ cọ trực tiếp trên ảnh 12MP ở `71 FPS` (`UI 9.3 ms`, `tải 0.0 ms`, `159M` heap, `Mát`, GPU 99th = `2 ms`), `Undo` (`vẽ 4.9 ms`) & `Redo` (`vẽ 5.1 ms`) chuẩn xác 100%.


---

## Cập nhật Tối ưu Toàn diện Web App cho iPad Pro 2020 & Unified Cloud Build (2026-12-25)

> Chi tiết đầy đủ xem tại [`docs/NOTES_IPAD_PRO_2020_WEB_2026-12-25.md`](./NOTES_IPAD_PRO_2020_WEB_2026-12-25.md).

- **Tổng dung lượng 4 WASM live trên GitHub Pages:** giảm từ **`527.3 MiB → 329.6 MiB` raw (-37.5%, tiết kiệm 197.7 MiB)** và **`185.9 → 137.6 MiB` gzip (-26.0%)**; **0 lỗi console, 0 lỗi HTTP 404, 0 che khuất UI** trên cả 5 trang khi kiểm chứng ở `1194×834`.
- **Chi tiết 4 fork (nhánh `ipad-2020`) & Hub (`main`):**
  1. **PhotoCraft (`quocan3105/photocraft@ipad-2020`, `bf95f5b72`, run `#51702819664` XANH — 39/39 unit tests PASS):** `139.0 → 103.6 MiB` raw (`39.5 MiB` zip), Binaryen `version_133` + `wasm-opt -Os` SIMD128, 240 Hz `getCoalescedEvents`, chạm 2/3 ngón Undo/Redo, IndexedDB autosave & crash recovery (`indexed_autosave.rs`, `first_dirty_ms`), Web Share API, `?dpr=`, `MemoryUsage`, sửa 404 `fonts/manifest.txt` & gọn Perf HUD không chạm thanh Lock.
  2. **VectorCraft (`quocan3105/vectorcraft@ipad-2020`, `1c4429ded9`, run `#51697532384` XANH):** **`265.4 → 133.2 MiB` raw (-49.8%, -132.2 MiB!)**, boot `27.5s → 6.5s` (>4.2×), `[profile.wasm-release]` giữ `vello_cpu`/`render`/`brush`/`effects`/`linesweeper` ở `-O3`, backport `readout_interval` (0.12s) + `GeometryShown` từ `android-tab-s8`, `MemoryUsage`, `?dpr=`, `?perf` HUD, guard hạn mức 5 MiB `localStorage`, Web Share API.
  3. **LightCraft (`quocan3105/lightcraft@ipad-2020`, `7ebc679ec`, run `#51698810967` XANH):** `61.8 → 53.4 MiB` raw, zip **`100.7 → 35.3 MiB` (-64.9%)**, backport toàn bộ fix từ `android-tab-s8` (sửa slider `RwLock` deadlock, bỏ `MemoView` cảm ứng, `TOUCH_SAFE_SCROLL` + cuộn quán tính, vuốt Loupe, trần 96 thumb GPU, tắt `background_prep` churn), flush OPFS/IDB khi ẩn tab, Web Share API, `?dpr=`, `wasm-opt -Os`.
  4. **CADCraft (`quocan3105/cadcraft@ipad-2020`, `156b64c2`, run `#51702823226` XANH):** `61.1 → 39.4 MiB` raw (-35.6%, `18.1 MiB` zip), `[profile.wasm-release]` + Binaryen `version_133` + `wasm-opt -Os` SIMD128, `MemoryUsage`, `?dpr=`, Web Share API, sửa palm rejection không chặn stylus & keyboard guard, đưa thanh Lock (`RIGHT_TOP -10, 31`) và Perf HUD (`RIGHT_TOP -10, 59`) vào vùng trống menu/tab — 0% che khuất.
  5. **Hub PWA & Unified CI (`quocan3105/artcraft-ipad@main`, `15a87e3`, deploy `#51704931836` XANH):** SW `v6`, `/favicon.ico` (hết 404), tab **iPad Pro 2020 Studio** (`navigator.storage.persist()`, quota live, preset `iPad 120Hz Mát` `?dpr=1.5`), Stylus Probe 240 Hz, và workflow thống nhất `.github/workflows/ipad-web-build.yml` build song song 4 fork lên release `ipad-web-latest` (do GitHub Actions trên 4 repo fork bị HTTP 422) rồi tự gọi `deploy.yml`.

