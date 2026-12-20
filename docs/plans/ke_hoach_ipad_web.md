# Kế hoạch: PhotoCraft + VectorCraft bản web tối ưu cho iPad Pro 2019

> [!IMPORTANT]
> Nguyên tắc theo yêu cầu: **máy Windows chỉ dùng để đọc mã/sửa văn bản**. Toàn bộ biên dịch Rust → WebAssembly, đóng gói, lưu trữ, kiểm thử đều chạy **trên cloud** (GitHub Actions + Cloudflare Pages/GitHub Pages). Không chạy `cargo`, `trunk`, Docker trên máy cho tới khi bạn đồng ý.

## 1. Những gì tôi tìm thấy trên máy

| | PhotoCraft (`photocraft-main`) | VectorCraft (`vectorcraft-main`) |
|---|---|---|
| Loại app | Sửa ảnh kiểu Photoshop, v0.24.6 | Vẽ vector kiểu Illustrator, v0.25.3 |
| Ngôn ngữ / UI | 100% Rust, egui/eframe trên wgpu | Giống vậy |
| Bản web có sẵn | ✅ `apps/photocraft-web` (+ `photocraft-web-boot`), build bằng `trunk` | ✅ `apps/vectorcraft-web` (+ `vectorcraft-plugin-worker`) |
| Renderer web | WebGPU → tự lùi WebGL2 → `?cpu` | WebGPU → WebGL2 |
| Apple Pencil | ⚠️ Chỉ có `pen_rotation.rs` (xoay bút), chưa có lớp xử lý Pencil/ngón tay riêng | ✅ `pencil.rs` (34 KB): áp lực, hover, chống chạm lòng bàn tay, ngón tay để pan/zoom, đầu tẩy |
| Phím tắt Cmd trên Safari | `web_keys.rs` | `keys.rs` (Cmd+Z, Cmd+= không bị Safari chiếm) |
| Kích thước wasm | ~24 MB (≈11 MB gzip) | tương tự |
| Giới hạn đã biết | Web **không đa luồng**; trần bộ nhớ 2 GiB, tự nhận tối đa 1 GiB/tác vụ; **không autosave trên web**; chỉ 2 font nhúng | Cần Safari ≥ 16.4 (WASM SIMD) |
| Hướng dẫn host | [README.md](file:///c:/ARTCRAFT/photocraft-main/packaging/web/README.md) | `packaging/web/README.md` |

**Kết luận:** không phải "port" từ đầu — cả hai đã chạy trên trình duyệt. Việc cần làm là **(a) dựng pipeline build/host trên cloud** và **(b) tinh chỉnh cho Safari iPadOS + Apple Pencil + màn hình cảm ứng + RAM 4 GB**.

## 2. Ràng buộc của iPad Pro 2019 (A12X, 4 GB RAM)

- **Bộ nhớ:** Safari thường "kill" tab khi vượt ~1–1.5 GB → phải hạ ngân sách bộ nhớ của PhotoCraft (hiện 1 GiB tự nhận / 2 GiB trần) xuống mức an toàn (~600–800 MB), giới hạn kích thước tài liệu, cảnh báo sớm.
- **WebGPU:** chỉ bật mặc định từ Safari 26 (iPadOS 26). Trên iPadOS 17/18 app sẽ chạy WebGL2 — vẫn được nhưng chậm hơn. → *Cần biết phiên bản iPadOS của bạn.*
- **CPU:** không có thread trên web → bộ lọc nặng (Gaussian lớn, Oil Paint…) sẽ chậm; cần giới hạn/preview độ phân giải thấp.
- **HTTPS bắt buộc** để có WebGPU, clipboard, cài PWA → host trên Cloudflare/GitHub Pages là đủ.
- **Lưu file:** Save = tải xuống vào Files › Downloads. Safari xoá dữ liệu web sau 7 ngày không dùng, trừ khi cài dạng PWA ("Thêm vào MH chính").
- **Debug:** Web Inspector của Safari iPad chỉ nối được với **Safari trên Mac**. Bạn dùng Windows → dựa vào lớp chẩn đoán trong app (`diagnostics.rs` đã có) + overlay log trên màn hình, hoặc dịch vụ iPad thật trên cloud (BrowserStack, trả phí) nếu cần.

## 3. Kiến trúc mục tiêu

```mermaid
flowchart LR
  A["Mã nguồn trên máy bạn\n(chỉ sửa text)"] -->|git push| B["GitHub repo (fork)"]
  B --> C["GitHub Actions\nbuild Rust → wasm\n(trunk + package.sh)"]
  C --> D["Cloudflare Pages / GitHub Pages\nHTTPS, cache, preview mỗi nhánh"]
  D --> E["iPad Safari / PWA\nartcraft.yourdomain\n/photo  /vector"]
```

## 4. Các giai đoạn

### Giai đoạn 0 — Chuẩn bị tài khoản (≈15 phút, 0 tài nguyên máy)
- Tài khoản GitHub; fork `storytold/photocraft` và `storytold/vectorcraft` **trên web** (không cần upload zip). Nếu bản zip của bạn có sửa đổi riêng thì mới cần `git push` (nhẹ).
- Tài khoản Cloudflare (miễn phí) — hoặc dùng luôn GitHub Pages.

### Giai đoạn 1 — Baseline không cần build (≈30 phút)
- Lấy `photocraft-web-<ver>.zip` và `vectorcraft-web-<ver>.zip` **có sẵn trong GitHub Releases**, deploy thẳng lên Cloudflare Pages (kéo-thả hoặc Actions tải về rồi đẩy lên — chạy trên cloud).
- Trang hub `index.html` nhỏ có 2 nút: PhotoCraft / VectorCraft.
- **Thử trên iPad** theo checklist: mở/lưu ảnh, vẽ bằng Pencil (áp lực), pinch-zoom, bàn phím, xoay ngang/dọc, file 12 MP với 10 layer → ghi lại lỗi. Kết quả này quyết định phạm vi các giai đoạn sau.

### Giai đoạn 2 — Pipeline build trên cloud (≈1 buổi)
- Workflow GitHub Actions cho mỗi repo: cài toolchain theo `rust-toolchain.toml` + `wasm32-unknown-unknown`, `trunk`, `wasm-opt`; chạy `packaging/web/package.sh`; cache `~/.cargo` + `target/`.
- Runner chuẩn của GitHub (repo public: 4 vCPU/16 GB, miễn phí) đủ cho fat LTO; lần đầu ~30–60 phút, các lần sau nhanh hơn nhờ cache.
- Mỗi nhánh/PR → URL preview riêng để thử trên iPad; `main` → URL chính.
- Kiểm tra nhanh (`cargo check --target wasm32`, test) cũng chạy trên Actions, không chạy local.

### Giai đoạn 3 — Lớp vỏ iPad/PWA (thay đổi `index.html`, nhẹ)
- `manifest.webmanifest`, `apple-touch-icon`, `apple-mobile-web-app-capable` → chạy toàn màn hình, không thanh địa chỉ.
- CSS: `touch-action: none`, chặn double-tap zoom, rubber-band, long-press callout, `user-select: none`, `env(safe-area-inset-*)`.
- Service worker cache file wasm (~11 MB) → mở lần 2 tức thì, dùng offline.
- Lưu ý: quy tắc upstream là "không viết tay JS"; với bản fork riêng thì chấp nhận được, nhưng tôi sẽ giữ phần JS tối thiểu và tách riêng để dễ đồng bộ upstream.

### Giai đoạn 4 — Nhập liệu & giao diện cảm ứng (Rust, phần chính)
1. **Port `pencil.rs` của VectorCraft sang PhotoCraft**: áp lực/độ nghiêng Pencil vào brush engine, palm rejection, ngón tay = pan/zoom/xoay canvas, đầu tẩy.
2. **Cử chỉ:** chạm 2 ngón = Undo, 3 ngón = Redo, pinch = zoom, xoay 2 ngón = Rotate View.
3. **Chế độ "Tablet UI"** (bật tự động khi phát hiện iPad/touch): tăng `pixels_per_point`, vùng chạm ≥ 44 pt, thanh công cụ rút gọn, panel dạng ngăn kéo trượt, menu gộp vào nút ☰.
4. **Phím bổ trợ ảo** (Shift / Alt / Cmd nổi trên màn hình) cho người không gắn bàn phím — nhiều công cụ kiểu Photoshop phụ thuộc phím bổ trợ.
5. Kiểm tra nhập chữ (Type tool) với bàn phím ảo iPadOS — điểm yếu đã biết của egui trên iOS.

### Giai đoạn 5 — Bộ nhớ & hiệu năng cho A12X
- Profile build "ipad": hạ ngân sách bộ nhớ (hằng số `WASM_MAX_PEAK_BUDGET`, mức tự nhận 1 GiB), giới hạn kích thước canvas/số undo, preview bộ lọc ở độ phân giải giảm.
- Ưu tiên WebGPU; tự chuyển WebGL2 khi lỗi; đo FPS khi vẽ bằng overlay chẩn đoán.

### Giai đoạn 6 — Lưu trữ an toàn
- Autosave định kỳ vào IndexedDB (PhotoCraft web hiện chưa có), khôi phục khi tab bị Safari kill.
- "Lưu vào Files/Ảnh" qua Web Share API thay cho chỉ tải xuống.
- Font: host thêm bộ font (có hỗ trợ tiếng Việt) trong `fonts/manifest.txt`.

### Giai đoạn 7 — Kiểm thử & phát hành
- Checklist thử tay trên iPad cho mỗi bản preview; test tự động chạy trên Actions (headless Chromium/WebKit-Playwright để bắt lỗi khởi động/giao diện, không thay thế được thử thật).
- Gắn tag → bản ổn định.

## 5. Phân vai

| Việc | Nơi chạy |
|---|---|
| Đọc mã, viết kế hoạch, sửa file nguồn | Máy bạn (rất nhẹ) hoặc GitHub Codespaces |
| Biên dịch, test, đóng gói wasm | GitHub Actions |
| Host HTTPS, preview | Cloudflare Pages / GitHub Pages |
| Thử nghiệm thực tế | iPad của bạn |

> [!WARNING]
> - Nếu bạn công khai bản fork: giấy phép MIT/Apache cho phép, nhưng **phải gỡ logo/tên thương hiệu ArtCraft** (`docs/brand/`) theo `LICENSE-brand.txt`.
> - Repo private trên GitHub Free chỉ có 2.000 phút Actions/tháng (runner nhỏ hơn) — build Rust nặng nên ưu tiên repo public.

## 6. Đã chốt (19/12/2026)
- **Thiết bị:** **iPad Pro 2020 (A12Z Bionic, 8-core GPU, 6 GB RAM, 120 Hz ProMotion, không hover)**.
- **Hệ điều hành:** **iPadOS 27** → Safari có **WebGPU** mặc định, WASM SIMD, `DecompressionStream`, `getCoalescedEvents()`, Pointer Events (`pressure`/`tiltX`/`tiltY`), PWA toàn màn hình.
- **Bút:** **Apple Pencil 2** (sạc từ tính: có áp lực, độ nghiêng `tiltX`/`tiltY`, chạm đúp đổi công cụ; **không có hover, không có xoay thân bút `twist`, không có bóp squeeze**).
- **Bàn phím / Trackpad:** **Apple Magic Keyboard** (phím tắt `Cmd`/`Option` kiểu macOS, con trỏ hover, cuộn 2 ngón = pan, pinch zoom, chuột phải).
- **Giao diện:** **Giữ nguyên bố cục desktop kiểu Illustrator / Photoshop** (không tự động chuyển sang giao diện Touch tối giản). Hỗ trợ `?scale=<f32>` nếu muốn phóng to mật độ UI.
- **Build & host hoàn toàn trên cloud:** Fork `quocan3105/vectorcraft` và `quocan3105/photocraft` (nhánh `ipad-2020`), build Rust → WASM trên **GitHub Actions** (`ubuntu-latest`), phát hành qua GitHub Releases (`ipad-latest`), và phục vụ qua `quocan3105/artcraft-ipad` (https://quocan3105.github.io/artcraft-ipad/) kèm Service Worker cache offline. Máy Windows không chạy `cargo`, `trunk` hay Docker.

## 7. Định hướng tối ưu (yêu cầu 19/12, 12:18)

**Nguyên tắc giao diện:** giữ nguyên bố cục kiểu Illustrator/Photoshop của bản desktop (thanh công cụ trái, Control bar, panel phải, menu trên). Không thiết kế lại theo kiểu app iPad. Chỉ **thêm** lớp cảm ứng/Pencil/bàn phím lên trên, và có công tắc *Tablet density* để phóng to vùng chạm mà không đổi vị trí.

| Nhóm | Việc cụ thể |
|---|---|
| **Magic Keyboard** | Phím tắt giống Illustrator trên Mac (⌘ = Cmd, ⌥ = Option); chặn Safari chiếm ⌘Z/⌘=/⌘-/⌘0/⌘S/⌘O; giữ Space = Hand, ⌘Space = Zoom, giữ phím công cụ (spring-loaded). Chạy dạng PWA toàn màn hình để Safari nhường được nhiều phím hơn. Một số tổ hợp hệ thống (⌘Tab, ⌘H, ⌘Space Spotlight, Globe) **không thể** ghi đè — sẽ gán phím thay thế và ghi rõ. |
| **Trackpad** | Con trỏ hover chuẩn; 2 ngón cuộn = pan, pinch = zoom quanh con trỏ, chuột phải (2 ngón chạm) = context menu. |
| **Pencil** | Áp lực + độ nghiêng vào brush/blob brush/width tool; palm rejection; chạm đúp/đầu tẩy theo cấu hình; độ trễ thấp (vẽ nét dự đoán tạm thời trước khi engine xử lý xong). |
| **Ngón tay** | Pan/zoom/xoay canvas, 2 ngón chạm = Undo, 3 ngón = Redo; ngón tay **không vẽ** khi đã thấy Pencil (như VectorCraft đang làm); thanh phím bổ trợ nổi (Shift/Option/Cmd) chỉ hiện khi tháo bàn phím. |
| **Hiệu năng** | Bắt buộc WebGPU; ngân sách bộ nhớ theo đúng RAM máy; giới hạn undo theo MB; preview bộ lọc giảm độ phân giải; cache wasm bằng service worker; build profile riêng `ipad`. |

## 8. Còn mở
1. iPad của bạn đang chạy **iPadOS phiên bản nào**? (quyết định WebGPU hay WebGL2)
2. Bạn đã có **tài khoản GitHub / Cloudflare** chưa? Repo **public hay private**?
3. Ưu tiên app nào trước: **PhotoCraft**, **VectorCraft**, hay cả hai song song?
4. Bạn dùng iPad với **Apple Pencil (thế hệ 2)** và/hoặc **bàn phím** không?
5. Có tên miền riêng không, hay dùng `*.pages.dev` / `*.github.io`?
