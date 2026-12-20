# Phương án khắc phục lag, giật, khựng và thiếu animation cho PhotoCraft Web trên iPad Pro 2020

> **Kết quả chẩn đoán trực tiếp từ mã nguồn** (kết hợp phân tích của `opencode-worker`, session `ses_d72c1d8a5ffed76XBSGAicA76L`, model `opencode/mimo-v2.6-flash-free`, chỉ đọc).  
> Toàn bộ khâu biên dịch & test tiếp tục chạy **100% trên GitHub Actions** (Cargo cache của `photocraft` đã ấm sau lượt build xanh vừa rồi nên các lượt build tiếp theo sẽ nhanh hơn nhiều).

---

## 1. Vì sao PhotoCraft đang bị lag, giật, khựng và "không có animation"?

| # | Nguyên nhân gốc (đã xác minh trong mã nguồn) | Vị trí | Tác động thực tế trên iPad |
|---|---|---|---|
| **1** | **Toàn bộ UI & compositor bị biên dịch ở `opt-level = "z"` + `wasm-opt -Oz`** (`egui`, `epaint`, `eframe`, `photocraft-ui-egui`, `photocraft-gpu`, `photocraft-compose`, `photocraft-algo`). | [Cargo.toml](file:///c:/ARTCRAFT/forks/photocraft/Cargo.toml#L293-L358), [index.html](file:///c:/ARTCRAFT/forks/photocraft/apps/photocraft-web/index.html#L12) | Chậm **2×–4×** trên mỗi frame WASM 1 luồng. Vì mỗi frame mất 80–250 ms, mọi hiệu ứng ~83–200 ms (`animated_zoom`, `flick_panning`, đóng mở menu) bị "nuốt" trong 1–2 frame → **cảm giác không có animation, nhảy cóc**. |
| **2** | **Listener `listen_pen` gắn `capture + non-passive` cho mọi `pointermove` và gọi `feed.set()` lặp lại ở 240 Hz.** | [web.rs](file:///c:/ARTCRAFT/forks/photocraft/apps/photocraft-web/src/web.rs#L225-L337) | Buộc Safari chờ đồng bộ WASM trên từng bước di bút/ngón tay/trackpad, cộng thêm ghi đè slot đơn liên tục gây tốn CPU vô ích. |
| **3** | **Khựng đầu frame & overhead lặp mỗi frame.** `start_compositor` là no-op trên `wasm32` nên shader WGSL biên dịch đồng bộ ngay lần composite đầu tiên; `WebShell::logic` chạy `save_presets` / `serve_fonts` / `active_find_bindings` mọi frame. | [gpu_canvas.rs](file:///c:/ARTCRAFT/forks/photocraft/crates/ui-egui/src/canvas/gpu_canvas.rs#L265-L278), [gpu_canvas.rs](file:///c:/ARTCRAFT/forks/photocraft/crates/ui-egui/src/canvas/gpu_canvas.rs#L802-L812), [web.rs](file:///c:/ARTCRAFT/forks/photocraft/apps/photocraft-web/src/web.rs#L607-L745) | Khựng dài khi vừa mở/sửa ảnh và cộng thêm độ trễ cho mỗi frame UI. |
| **4** | **Vẽ cọ đồng bộ 1 luồng trên WASM + độ phân giải Retina `@2x` đầy đủ.** Trên `wasm32` không có luồng nền (`thread = None`); màn hình iPad Pro @2x là 4–5.6 triệu pixel/frame. | [paint_thread.rs](file:///c:/ARTCRAFT/forks/photocraft/crates/ui-egui/src/canvas/paint_thread.rs#L160-L186) | Kéo cọ nhanh bị khựng theo từng nhịp dab; GPU/WebGL2 trên A12Z phải tô quá nhiều pixel mỗi frame. |
| **5** | **Chưa đo được trên máy thật app đang chạy WebGPU, WebGL2 hay bị fallback về CPU compositor (`CpuReason`),** và `wgpu` chưa yêu cầu `PowerPreference::HighPerformance`. | [web.rs](file:///c:/ARTCRAFT/forks/photocraft/apps/photocraft-web/src/web.rs#L72-L90), [setup.rs](file:///c:/ARTCRAFT/forks/photocraft/crates/ui-egui/src/canvas/gpu_canvas/setup.rs#L60-L120) | Nếu trình duyệt lùi về WebGL2 hoặc CPU compositor, cả canvas vẽ lại bằng CPU 1 luồng ở `-Oz` → siêu lag. |

---

## 2. Phương án sửa (theo thứ tự tác động lớn → nhỏ)

### Đợt 1 — Tăng tốc tức thì 2×–4× & khôi phục animation (ưu tiên làm ngay)

1. **Bật biên dịch tốc độ cho toàn bộ đường nóng WASM (`Cargo.toml` + `index.html`):**
   - Trong `[profile.wasm-release]`: nâng `egui`, `epaint`, `eframe`, `egui-wgpu`, `photocraft-ui-egui`, `photocraft-gpu`, `photocraft-compose`, `photocraft-algo` từ `"z"` lên **`opt-level = 2`** (giữ `photocraft-raster`, `photocraft-color`, `photocraft-paint` ở `3`; giữ các parser ít chạy như `craft-psd`, `craft-affinity`, `naga`, `usvg`, `serde_json` ở `"z"`).
   - Đổi `data-wasm-opt="z"` → **`data-wasm-opt="2"`** trong [index.html](file:///c:/ARTCRAFT/forks/photocraft/apps/photocraft-web/index.html).
   - *An toàn dung lượng:* `packaging/web/package.sh` đã gzip và cắt thành các mảnh ≤ 20 MiB (`part-aa`, `part-ab`), kết hợp Service Worker cache offline trên hub nên chỉ tải 1 lần.

2. **Tối ưu `listen_pen` và vòng lặp `WebShell::logic` (`apps/photocraft-web/src/web.rs`):**
   - Gỡ `set_capture(true)` + `set_passive(false)` khỏi `pointermove` thường; chỉ chặn non-passive ở `touchstart`/`touchmove` khi `pen_active == true` (giữ palm rejection cho Apple Pencil 2 mà không bóp nghẹt luồng sự kiện Safari).
   - Bỏ vòng lặp ghi đè `feed.set(...)` dư thừa cho coalesced samples (chỉ đẩy mẫu cuối cùng có giá trị).
   - Chỉ chạy `save_presets` / cập nhật `find_bindings` khi revision thay đổi; bỏ qua `serve_fonts` khi không có font đang chờ.

3. **Tối ưu GPU & thêm tùy chọn mật độ pixel (`?dpr=`) + Perf HUD (`?perf`):**
   - Yêu cầu `PowerPreference::HighPerformance` cho adapter `wgpu` trên web để khai thác hết GPU 8 nhân A12Z.
   - Bổ sung tham số **`?dpr=1.5`** (tùy chọn giảm mật độ render canvas trên màn Retina `@2x` xuống 1.5× — giảm ~44% số pixel tô mỗi frame mà vẫn rất sắc nét) + thêm lối tắt trên hub `PhotoCraft (Mượt · 1.5x)`.
   - Bổ sung **Perf HUD** gọn ở góc màn hình (bật bằng `?perf`): hiện trực tiếp **FPS**, **ms/frame**, **Backend (`WebGPU` / `WebGL2` / `CPU`)**, và **lý do fallback GPU nếu có** (`CpuReason`) để chẩn đoán ngay trên iPad không cần Mac.

4. **Khôi phục cảm giác mượt & animation:**
   - Xác nhận bật `animated_zoom = true`, `enable_flick_panning = true`, `touch_gestures = true`, và bật thêm `rotate_view_with_trackpad = true` mặc định trên iPad.
   - Tăng `style.animation_time` trên web từ `0.083s` lên **`0.14s`** để hiệu ứng mở menu, hover nút, chuyển panel/tab có chuyển động mượt thấy rõ.
   - Khi canvas đang easing hoặc đang có tương tác cọ/zoom, đảm bảo `request_repaint()` liên tục theo nhịp `requestAnimationFrame`.

### Đợt 2 — Chống khựng đầu frame & tối ưu kéo cọ trên WASM 1 luồng (sau khi đo bằng Perf HUD)

5. **Pre-warm GPU compositor sau frame UI đầu tiên:** tách biên dịch pipeline WGSL khỏi thao tác mở/sửa ảnh đầu tiên để không bị khựng bất ngờ.
6. **Gộp điểm cọ theo thời gian frame trên WASM (`paint_thread.rs`):** khi frame time > 16 ms trong lúc kéo nét cọ nhanh, gộp bớt các điểm quá sát nhau (< 1.5 px) và chỉ refresh vùng damage cục bộ thay vì làm mới rộng.
7. *(Tiếp nối vòng 2 đã thiết kế)* Triển khai **IndexedDB Autosave** theo [DESIGN_PHOTOCRAFT_AUTOSAVE.md](file:///c:/ARTCRAFT/DESIGN_PHOTOCRAFT_AUTOSAVE.md) và **Web Share API** cho nút Lưu/Xuất.

---

## 3. Hai kiểm tra nhanh trên iPad trước khi tôi đẩy bản sửa Đợt 1 (tùy chọn)

Bạn chỉ cần cho tôi biết nhanh (hoặc bấm **Proceed** để tôi triển khai ngay Đợt 1):
1. Khi bạn bấm nút **`PhotoCraft (WebGL2)`** trên trang Hub, cảm giác lag có **đỡ hơn** hay **vẫn y hệt** bản mặc định? *(Giúp biết ngay có phải do driver WebGPU trên Safari iPadOS 27 hay do CPU WASM `-Oz`.)*
2. Lag xảy ra **ngay cả lúc bấm menu / kéo thanh trượt UI**, hay **chỉ khi zoom/pan/vẽ trên ảnh**?
