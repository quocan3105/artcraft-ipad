# Kế hoạch tối ưu PhotoCraft + VectorCraft Web cho Samsung Galaxy Tab S8 & S Pen

> [!IMPORTANT]
> **Chiến lược chung:** Không tách thành 2 bản code riêng biệt. Cả **iPad Pro 2020** và **Galaxy Tab S8** sẽ dùng **chung một codebase web** (nhánh `tablet-pro` hoặc tiếp nối `ipad-2020`), **tự động nhận diện thiết bị & trình duyệt** (iPadOS Safari vs Android Chrome / Samsung Internet / Samsung DeX) để áp dụng đúng hồ sơ phím tắt, bút, cảm ứng và bộ nhớ. Toàn bộ biên dịch & test tiếp tục chạy **100% trên GitHub Actions**.

---

## 1. Phân tích phần cứng Galaxy Tab S8 vs iPad Pro 2020

| Hạng mục | Galaxy Tab S8 (SM-X700/X706) | Điểm cần tối ưu riêng (khác iPad) |
|---|---|---|
| **Chip & GPU** | Snapdragon 8 Gen 1 · Adreno 730 · **120 Hz** | WebGPU bật sẵn trên Chrome Android; GPU rất mạnh nhưng **dễ nóng & throttle** nếu chạy liên tục 120 FPS ở full `2560×1600` → cần chế độ quản lý nhiệt/DPR (`?dpr=1.5`) và chỉ repaint khi cần. |
| **RAM** | **8 GB** (hoặc 12 GB bản 256 GB) | Chrome Android không kill tab gắt như Safari JetSam → nới trần bộ nhớ PhotoCraft lên **2800 MiB** (8 GB) / **3400 MiB** (12 GB) so với 2200 MiB của iPad 6 GB. |
| **Màn hình** | 11" `2560×1600` (16:10), DPR `~2.0–2.25` | Viewport CSS nhỏ hơn iPad 12.9" (`~1138×711` đến `1280×800`) → giữ bố cục desktop Illustrator/Photoshop nhưng cần preset tỷ lệ UI gọn (`?scale=0.95` / `1.0` ở Tablet và `1.0` ở DeX). |
| **S Pen (Wacom EMR)** | **4096 mức lực**, **độ nghiêng (`tiltX`/`tiltY`)**, **Air View Hover thật (~12 mm)**, **nút hông vật lý** | Khác Apple Pencil 2: S Pen có **Hover** + **nút hông thật**! Khai thác nút hông làm **Chuột phải / Alt+Kéo đổi cỡ cọ / Tẩy nhanh** và con trỏ cọ theo bút khi lơ lửng. |
| **Bàn phím & Trackpad** | Book Cover Keyboard / Bluetooth · **Samsung DeX** | Dùng hệ phím **`Ctrl`** (không phải `Cmd`); Chrome Android hỗ trợ **`navigator.keyboard.lock()`** ở chế độ toàn màn hình → **chặn được cả `Ctrl+T` (Free Transform), `Ctrl+W`, `Ctrl+N`, `Ctrl+R`!** |
| **Cảm ứng & Hệ điều hành** | Android / One UI (Chrome hoặc Samsung Internet) | Cần chặn **pull-to-refresh**, chặn **menu `contextmenu` mặc định** khi giữ tay/bấm nút S Pen, chặn **vuốt Back cạnh màn hình** thoát nhầm app, tránh xung đột **S Pen to Text**. |
| **Debug từ Windows** | ✅ **Cắm USB debug trực tiếp qua `chrome://inspect`** | Lợi thế cực lớn so với iPad: đo trực tiếp sự kiện `PointerEvent` thật của S Pen, FPS, WebGPU và RAM ngay trên máy Windows! |

---

## 2. Những hạng mục kỹ thuật cần triển khai (5 giai đoạn)

### Giai đoạn 1 — Nhận diện nền tảng & Tối ưu trình duyệt Android / Chrome / DeX
1. **Tự động nhận diện hồ sơ thiết bị** (thay cho hàm chỉ nhận iPad hiện tại):
   - Phân biệt `PlatformProfile`: `IPad` (2200 MiB, `Cmd`), `AndroidTablet` (2800 MiB mặc định / 3400 MiB nếu `navigator.deviceMemory >= 8`, `Ctrl`), `Desktop` (DeX màn ngoài / PC).
   - Giữ nguyên bố cục **Illustrator / Photoshop desktop** trên cả Tablet lẫn Samsung DeX (đảm bảo `touch_workspace = false` trên VectorCraft cho mọi màn hình cảm ứng trừ khi truyền `?touch-ui`).
2. **PWA & Chống thoát/tải lại nhầm trên Android Chrome (`index.html`, `manifest.webmanifest`, `web.rs`):**
   - Khai báo `display: "fullscreen"` + `display_override: ["window-controls-overlay", "fullscreen", "standalone"]` trong `manifest.webmanifest` (tương thích cả chế độ Tablet toàn màn hình lẫn cửa sổ Samsung DeX).
   - Chặn **pull-to-refresh** (`overscroll-behavior: none` trên `html, body` và canvas).
   - Chặn **`contextmenu`** trên `<canvas>` (`e.preventDefault()`) để bấm nút hông S Pen / chuột phải trackpad mở đúng menu chuột phải của PhotoCraft & VectorCraft thay vì menu của Chrome.
   - Chặn **vuốt Back thoát nhầm app** khi có tài liệu đang mở: đẩy trạng thái `history.pushState` + lắng nghe `popstate` (hiện xác nhận hoặc trả lại trạng thái) kết hợp `beforeunload`.
   - Thêm nút **Toàn màn hình (Fullscreen)** ngay trên thanh hub / phím tắt để kích hoạt `requestFullscreen()` + `navigator.keyboard.lock()`.

### Giai đoạn 2 — Khai thác tối đa S Pen (Hover + Nút hông + 4096 lực + Nghiêng + Palm Rejection)
1. **PhotoCraft (`apps/photocraft-web/src/web.rs`):**
   - **Nối `Services::pen_barrel` (`BarrelRightClick` đã có sẵn ở [pen_barrel.rs](file:///c:/ARTCRAFT/forks/photocraft/crates/ui-egui/src/input/pen_barrel.rs))!**
     - Đọc trạng thái nút hông S Pen từ `PointerEvent` (`e.button() == 2` / `e.buttons() & 2` hoặc `e.button() == 5` / `e.buttons() & 32`) và truyền `BarrelInput { held, pressed, clicked, tipless }` vào `Services::pen_barrel`.
     - Khi đó trên Tab S8: **bấm nút hông S Pen (kể cả khi hover)** = mở menu chuột phải / Brush Preset picker; **giữ Alt + nút hông S Pen + kéo** = đổi nhanh cỡ cọ & độ cứng (y như Wacom trên Windows/Mac!).
   - **Tùy chọn chế độ nút hông S Pen (`?spen=right|eraser`):**
     - `right` (mặc định): nút hông = Chuột phải (tận dụng `BarrelRightClick`).
     - `eraser`: giữ nút hông khi chạm = chuyển nhanh sang công cụ **Eraser** (Tẩy), nhả ra tự quay về cọ đang dùng (`PenSample.eraser = true`).
   - **Hỗ trợ S Pen Hover (Air View):** trên `pointermove` với `pointerType === "pen"` và `buttons === 0`, giữ nguyên vị trí con trỏ để vòng tròn kích thước cọ (brush cursor) di chuyển mượt theo đầu bút lơ lửng mà không bị `feed.set(None)` xóa trạng thái bút.
   - **Chống chạm lòng bàn tay & Tách bút/ngón tay:** port cơ chế `pen_seen` của VectorCraft sang PhotoCraft — sau khi đã chạm S Pen trong phiên, ngón tay trên canvas ưu tiên điều hướng (pan/zoom/undo-redo) thay vì vô tình vẽ vệt cọ khi đặt tay trước bút.
2. **VectorCraft (`apps/vectorcraft-web/src/pencil.rs`):**
   - Đã có sẵn **Hover**, **240 Hz coalesced**, **pressure**, **tilt** (vừa bổ sung), **palm rejection**, **ngón tay điều hướng**.
   - Bổ sung tùy chọn **`?spen=eraser`** ánh xạ `button == 2` (Android Samsung hay phát cho nút hông S Pen) sang `ERASER_BUTTON` nếu người dùng muốn giữ nút hông để tẩy nét thay vì chuột phải; mặc định giữ `button == 2` = chuột phải (`PointerButton::Secondary`) chuẩn Illustrator.
   - Đảm bảo `pointerdown` của nút hông khi đang hover (`tipless`) mở đúng context menu trên canvas.
3. **Khóa khung xem — Khóa góc xoay (tùy chọn số độ) · Khóa Zoom · Khóa cứng khung vẽ (cả PhotoCraft & VectorCraft):**
   - Hai app dùng chung cơ chế `CanvasView { center, zoom, rotation }` và `NavigationOptions` (`crates/ui-egui/src/canvas.rs` của VectorCraft; `crates/ui-egui/src/canvas/document_display.rs` của PhotoCraft), nên triển khai đồng bộ cho cả hai (hưởng lợi trên cả **Tab S8** lẫn **iPad Pro 2020**):
   - **Khóa góc xoay (`Lock Angle`):**
     - Khóa khung xem cố định ở **0°** (thẳng đứng, không bị xoay nhầm khi chụm 2 ngón zoom) HOẶC khóa ở **một góc tùy chọn bất kỳ** (`−180°..360°`, kèm nút chọn nhanh `0°`, `±15°`, `±30°`, `±45°`, `±90°`, và nút **"Khóa góc hiện tại"**).
     - Khi bật: vô hiệu hóa xoay từ cảm ứng 2 ngón / trackpad (`trackpad_rotate = false`) và giữ cứng `cv.rotation = locked_angle_rad` sau bước navigation, vẫn cho zoom và pan bình thường.
   - **Khóa Zoom (`Lock Zoom`):**
     - Chặn hoàn toàn **zoom in / zoom out** ngoài ý muốn từ cử chỉ chụm/mở 2 ngón, trackpad pinch và con lăn zoom (`pinch_zooms = false`, khóa `cv.zoom = locked_zoom`), nhưng vẫn cho kéo pan (2 ngón / phím `Space`) để di chuyển trên bản vẽ.
   - **Khóa cứng toàn bộ khung (`Lock View` = Góc + Zoom + Pan):**
     - Chế độ "kẹp giấy bàn vẽ" khi đang đi nét / tô chi tiết bằng S Pen hoặc Apple Pencil: cố định đồng thời `center`, `zoom` và `rotation` — mọi cú chạm/tỳ tay hay vuốt nhầm không làm trôi, xoay hay phóng to/thu nhỏ khung xem cho tới khi bấm mở khóa.
   - **Giao diện & lối tắt gọn (không phá bố cục Illustrator/Photoshop):**
     - Một cụm điều khiển nhỏ gọn trên **Status Bar** (hoặc pill nổi cạnh la bàn Rotate View): `[🔒 Góc: 0° ▾]` (bấm mở popup chọn/nhập số độ + nút Reset 0°), `[🔒 Zoom]`, `[🔒 Khung]`.
     - Hỗ trợ phím tắt nhanh trên Book Cover / Magic Keyboard và tham số URL mặc định từ Hub (`?lock-angle=0`, `?lock-angle=30`, `?lock-zoom`, `?lock-view`), tùy chọn ghi nhớ trạng thái khóa theo phiên.

### Giai đoạn 3 — Bàn phím Book Cover Keyboard + Trackpad + Samsung DeX
1. **Chrome Keyboard Lock ở chế độ Toàn màn hình (`apps/photocraft-web/src/web.rs` & `apps/vectorcraft-web/src/keys.rs`):**
   - Khi app vào fullscreen trên Chromium Android, gọi `navigator.keyboard.lock(["KeyT", "KeyW", "KeyN", "KeyR", "KeyS", "KeyO", "KeyZ", "Equal", "Minus", "Digit0", "Escape"])`.
   - Mở rộng `should_prevent_browser_chord` (PhotoCraft) và `browser_chord` (VectorCraft) cho phép chặn thêm **`Ctrl+T`** (Free Transform / Type), **`Ctrl+W`** (đóng tab tài liệu), **`Ctrl+N`** (tạo file mới), **`Ctrl+R`** (Rulers) **khi đang ở fullscreen** (giữ nguyên cho trình duyệt khi chạy trong tab thường để không mất nút tải lại/đóng tab).
2. **Xác nhận hệ phím `Ctrl` trên Android:**
   - Kiểm tra `egui::os::OperatingSystem::Android` map sang `Platform::Linux`/`Windows` (`Ctrl` là phím chính, không phải `Cmd`); giữ `e.is_composing()` để gõ **tiếng Việt Telex/VNI** trên Samsung Keyboard / Gboard không bị nuốt dấu.
3. **Trackpad Book Cover Keyboard & DeX:**
   - Đảm bảo cuộn 2 ngón = pan, chụm 2 ngón trên trackpad (`wheel` + `ctrlKey`) = zoom quanh con trỏ, chạm 2 ngón = chuột phải (`contextmenu` đã chặn mặc định của Chrome).
   - Chống **Samsung S Pen to Text**: đảm bảo `<input>` ẩn của egui có `autocomplete="off" autocorrect="off" autocapitalize="off" spellcheck="false"` để One UI không tự mở ô chữ viết tay đè lên canvas.

### Giai đoạn 4 — Cảm ứng (Touch Gestures) & Lưu/Mở File chuẩn Android
1. **Cử chỉ cảm ứng thống nhất cho cả PhotoCraft và VectorCraft:**
   - 2 ngón chụm/mở = Zoom, 2 ngón kéo = Pan, 2 ngón xoay = Rotate View.
   - Chạm 2 ngón = **Undo**, chạm 3 ngón = **Redo** (VectorCraft đã có sẵn; bổ sung tương đương cho PhotoCraft ở lớp web/touch nếu chưa bật).
   - Thanh **phím bổ trợ nổi gọn** (`Shift` / `Alt` / `Ctrl` / `Space`) tùy chọn bật qua nút hoặc `?touch-bar` khi tháo bàn phím Book Cover Keyboard để dùng máy dạng bảng vẽ thuần.
2. **Lưu/Chia sẻ file & Autosave bền vững trên Android Chrome:**
   - Triển khai **Web Share API** (`navigator.share({ files })` fallback `<a download>`) cho PhotoCraft (và VectorCraft nếu chưa có) → xuất ảnh gửi thẳng vào Samsung Gallery, Quick Share, Google Drive hoặc My Files / thẻ nhớ microSD.
   - Triển khai **IndexedDB Autosave** cho PhotoCraft theo thiết kế đã duyệt tại [DESIGN_PHOTOCRAFT_AUTOSAVE.md](file:///c:/ARTCRAFT/DESIGN_PHOTOCRAFT_AUTOSAVE.md) (trên Chrome Android quota lưu trữ rộng và không bị xóa sau 7 ngày như Safari!).

### Giai đoạn 5 — Tối ưu mở app nhanh nhất có thể & Hiệu năng cực đại (cả Tab S8 lẫn iPad Pro 2020)

#### A. Mở app tức thì (mục tiêu: lần mở sau < 0.5–1.0 giây, mở offline không cần mạng)
1. **Bật Native WASM Code Cache cho PhotoCraft (tác động lớn nhất — bỏ qua 1–4 giây biên dịch lại mỗi lần mở):**
   - *Phát hiện trong mã nguồn:* [photocraft-web-boot/src/main.rs](file:///c:/ARTCRAFT/forks/photocraft/apps/photocraft-web-boot/src/main.rs) hiện tải các mảnh `.part-*` nén gzip rồi giải nén qua `DecompressionStream` thành stream tổng hợp. Cách này giúp vượt giới hạn 25 MiB của Cloudflare Pages nhưng **làm V8 (Chrome Android) và JSC (Safari iPadOS) không lưu được mã máy ARM64 đã biên dịch (WASM code cache)** → mỗi lần mở lại đều phải giải nén + biên dịch lại 25–30 MB WASM từ đầu!
   - *Giải pháp:* GitHub Pages cho phép file đơn tới **100 MiB** (và tự nén gzip/Brotli khi truyền mạng). Đóng gói PhotoCraft chạy thẳng **1 file `photocraft-web-<hash>_bg.wasm` trực tiếp với `Content-Type: application/wasm`** (trên nhánh Pages) + `WebAssembly.instantiateStreaming` → trình duyệt **lưu cache mã máy ARM64 trực tiếp trên ổ cứng**, lần mở thứ 2 bỏ qua cả tải mạng, giải nén lẫn biên dịch WASM! *(Nếu vẫn dùng dạng tách mảnh cho Cloudflare Pages, nâng cấp `feed()` trong `photocraft-web-boot` tải song song tất cả các mảnh cùng lúc thay vì nối đuôi tuần tự, và cache Response đã giải nén trong Service Worker).*
2. **Service Worker chiến lược `Stale-While-Revalidate` + Tải trước (Prefetch) từ Hub (`site/sw.js` & `site/index.html`):**
   - Đổi `index.html`, `parts.txt`, `photocraft-web.js` từ *network-first* (phải chờ mạng GitHub mỗi lần bấm mở app, tốn 300–1500 ms) sang **Stale-While-Revalidate**: mở ngay bản đã cache trong **< 10 ms**, âm thầm kiểm tra cập nhật nền và hiện thông báo gọn *"Đã có bản mới — Tải lại"* khi sẵn sàng.
   - Thêm `<link rel="preload" as="fetch" crossorigin>` cho file `.wasm` và `<link rel="modulepreload">` cho file `.js` loader trong `index.html` của cả hai app để trình duyệt tải song song ngay từ byte HTML đầu tiên.
   - Thêm nút **"Tải sẵn offline (Pre-warm)"** trên trang Hub (tự động hoặc bấm 1 lần) để cache trước toàn bộ WASM + font của cả VectorCraft và PhotoCraft khi có Wi-Fi.
3. **Loại bỏ chặn tuần tự lúc khởi động (`web.rs` & `fonts.rs`):**
   - **VectorCraft** ([fonts.rs](file:///c:/ARTCRAFT/forks/vectorcraft/apps/vectorcraft-web/src/fonts.rs#L57-L65)): `load_startup_fonts().await` hiện tải từng font startup **tuần tự** và **chặn trước khi khởi động app** (timeout 20s/font) → đổi sang tải **song song** hoặc đẩy font không thuộc ngôn ngữ hiện tại (ví dụ tiếng Ả Rập) sang luồng nền `spawn_background_fonts` để vẽ frame đầu tiên ngay lập tức.
   - **PhotoCraft** ([web.rs](file:///c:/ARTCRAFT/forks/photocraft/apps/photocraft-web/src/web.rs#L90-L105)): chạy `indexed_presets::load()` song song với khởi tạo `wgpu` (`requestAdapter`/`requestDevice`) thay vì chờ nối đuôi nhau.

#### B. Hiệu năng runtime cực đại (60–120 FPS mượt, chống nóng Snapdragon 8 Gen 1 & A12Z)
1. **Bật WASM 128-bit SIMD + Bulk Memory cho PhotoCraft (tăng tốc CPU/raster 2×–4×!):**
   - *Phát hiện quan trọng trong mã nguồn:* [vectorcraft/.cargo/config.toml](file:///c:/ARTCRAFT/forks/vectorcraft/.cargo/config.toml#L8-L9) đã bật `target-feature=+simd128` (tăng tốc render `vello_cpu` ~2.4×), trong khi **[photocraft/.cargo/config.toml](file:///c:/ARTCRAFT/forks/photocraft/.cargo/config.toml) CHƯA bật SIMD** → toàn bộ cọ vẽ, blend pixel, blur, bộ lọc và chuyển màu trên PhotoCraft Web đang chạy vô hướng (scalar)!
   - *Giải pháp:* bật `rustflags = ["-C", "target-feature=+simd128,+bulk-memory,+nontrapping-fptoint,+sign-ext"]` cho `[target.wasm32-unknown-unknown]` ở **cả PhotoCraft và VectorCraft** (hỗ trợ đầy đủ trên Chrome Android 91+ và Safari iPadOS 16.4+/27, khai thác trực tiếp tập lệnh ARM64 NEON trên cả Snapdragon 8 Gen 1 và A12Z) + giữ `opt-level = 2/3` và `wasm-opt -O2 --enable-simd --enable-bulk-memory --enable-nontrapping-float-to-int`.
2. **Pre-warm GPU Compositor & chống khựng thao tác đầu tiên (PhotoCraft):**
   - Hiện `start_compositor` trên `wasm32` là no-op nên toàn bộ shader WGSL bị biên dịch đồng bộ ngay khi bạn chạm nét cọ đầu tiên → gây khựng 1 nhịp dài. Chuyển sang khởi tạo/biên dịch shader GPU ngay sau frame UI đầu tiên (khi màn hình đã lên) để thao tác đầu tiên mượt tức thì.
3. **Quản lý DPR & chống nóng / throttle trên màn 120 Hz:**
   - Bổ sung tham số **`?dpr=<1.0..2.0>`** (kèm preset **Cân bằng pin/nhiệt 1.5×** trên Hub): giảm ~44–55% số pixel tô mỗi frame trên màn 2560×1600 120 Hz của Tab S8 và Retina của iPad Pro → giữ ổn định 60–120 FPS lâu dài mà không tụt xung nhiệt trên Snapdragon 8 Gen 1.
   - Trên đường vẽ cọ đơn luồng WASM (`paint_thread.rs`): gộp các điểm cọ quá sát nhau (`< 1.5 px`) và giới hạn thời gian xử lý dab mỗi frame (~10–12 ms) để không làm tụt FPS khi kéo bút nhanh.
4. **Trang Hub đa thiết bị & Kiểm thử USB DevTools (`quocan3105/artcraft-ipad`):**
   - Nâng cấp bảng chẩn đoán trên [index.html](file:///c:/ARTCRAFT/artcraft-ipad/site/index.html) tự nhận diện **iPadOS** hay **Android / Galaxy Tab / Samsung DeX**, hiển thị thêm: `deviceMemory`, `Keyboard Lock API`, `Web Share API`, **thời gian khởi động (boot ms)**, và **`S Pen Pointer Test`** (ô chạm/hover kiểm tra `pointerType`, `pressure`, `tiltX/Y`, `button`, `buttons` thật).
   - Thêm các lối tắt phù hợp Tab S8: `Mở toàn màn hình`, `UI 95% (màn 11")`, `Mượt 1.5x (mát máy)`, `S Pen nút hông = Tẩy`, `Perf HUD`.
   - Cắm cáp USB Tab S8 vào Windows → mở `chrome://inspect/#devices` để đo trực tiếp `PointerEvent` nút hông S Pen, WebGPU backend (`Adreno 730`), FPS và mức RAM thực tế.

---

## 3. Lộ trình thực hiện đề xuất

```mermaid
flowchart LR
  P1["1. Hub + S Pen Probe\n+ SW Stale-While-Revalidate\n+ Prefetch offline"] --> P2["2. Tốc độ cực đại\nPhotoCraft +simd128 + Single-WASM\nCode Cache + Non-blocking Boot"]
  P2 --> P3["3. S Pen + Khóa Khung Xem\nHover + Barrel + Lock Angle/Zoom/View\n+ Keyboard Lock (Ctrl+T/W/N/R)"]
  P3 --> P4["4. Web Share API\n+ IndexedDB Autosave\n+ Adaptive DPR/Nhiệt 120Hz"]
```

---

## 4. Cần bạn xác nhận trước khi bắt đầu

1. **Bản Tab S8 của bạn là RAM 8 GB hay 12 GB**, và bạn thường dùng trình duyệt **Google Chrome** hay **Samsung Internet**, ở chế độ **Tablet thường** hay **Samsung DeX** (hay cả hai)?
2. **Nút hông S Pen:** bạn muốn mặc định khi bấm/giữ nút hông là **Chuột phải (context menu + Alt+kéo đổi cỡ cọ)** hay **Tẩy nhanh (Eraser)**? *(Chúng ta vẫn sẽ có công tắc đổi qua lại).*
3. **Ưu tiên thực hiện:** bạn muốn tôi:
   - **(Khuyên dùng)** Thêm ngay **ô test S Pen + chẩn đoán Android/DeX** lên trang Hub (chỉ mất ~1 phút deploy) để bạn chạm thử S Pen 10 giây báo đúng mã nút hông, **sau đó** giao `opencode-worker` + GitHub Actions triển khai luôn Giai đoạn 1–3 cho cả PhotoCraft và VectorCraft?
   - Hay triển khai thẳng toàn bộ Giai đoạn 1–3 trước theo chuẩn chung rồi test sau?
