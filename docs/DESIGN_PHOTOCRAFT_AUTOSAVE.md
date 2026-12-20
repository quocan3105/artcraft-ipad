# Thiết kế: IndexedDB Autosave & Crash Recovery cho PhotoCraft Web (iPad Pro 2020)

> Nguồn phân tích: `opencode-worker` · Session: `ses_d7322fe09ffehYWicwRBAICEEo` · Model: `opencode/mimo-v2.6-flash-free` · Agent: `plan` (read-only)  
> Mục tiêu: Bảo vệ tài liệu đang chỉnh sửa trên **iPad Pro 2020 (A12Z, 6 GB RAM, iPadOS 27 Safari)** trước nguy cơ Safari JetSam tự kill tab khi chạy nền hoặc RAM cao.

## 1. Hiện trạng `crates/format/src/autosave.rs` & phần tái dùng trên `wasm32`

- **Phụ thuộc native (không dùng trên web):** `Autosaver` spawn thread qua `mpsc::channel` + `JoinHandle`, `RecoveryStore` bị `#[cfg(not(target_arch = "wasm32"))]`, ghi atomic file qua `crate::atomic`, `read_dir` / `DirSource` / `sweep_orphans`.
- **Tái sử dụng được trên `wasm32`:**
  - `RecoveryInfo` và `UpdateRecoveryFile` (serde) → làm metadata record trong IndexedDB.
  - Quy ước `sanitize(key)`, vòng đời `adopt` / `discard`, và bất biến **"manifest ghi sau cùng = commit marker"**.
  - `PcraftWriter`: sinh manifest + **tile chunks đã nén zstd** → tách thành `RecoverySink` để ghi incremental theo hash tile (chỉ ghi các tile thay đổi giữa hai lần autosave).

## 2. Schema IndexedDB (`photocraft.autosave`, version 1)

Tách thành **DB riêng** với `photocraft.presets` (tránh chặn migration phiên bản và không tranh transaction lúc khởi động), mượn nguyên mẫu `Listeners` / `request() → Promise` / `before(deadline 10s)` của `apps/photocraft-web/src/indexed_presets.rs`.

| Object Store | Key | Nội dung |
|---|---|---|
| `meta` | `key` (1 record/tài liệu) | `{ key, document_name, revision, saved_at, format_version, tab_id, session, state: "writing"\|"committed"\|"adopted"\|"clean", dirty, heartbeat_ms, chunk_count, total_bytes }` |
| `manifests` | `key` | Bytes manifest của revision đã cam kết (**commit marker**) |
| `tiles` | `hash` | Tile đã nén zstd dạng `Blob` (content-addressed, tái sử dụng giữa các revision) |

- **Giao thức commit:** put `tiles` → put `manifest` → cập nhật `meta.state = "committed"` → GC tile mồ côi. Bản đang `writing` dở dang bị bỏ qua và dọn dẹp.
- **Quyền sở hữu tab:** `tab_id` sinh từ `crypto.getRandomValues`; cập nhật `heartbeat_ms` mỗi **5 giây** khi còn `dirty`. Tab bị JetSam kill sẽ để lại `dirty = true` + heartbeat cũ (> 15 giây) → khôi phục an toàn mà không tranh với tab đang mở khác.
- **Giới hạn dung lượng:** tối đa **1 revision hiện tại + 1 revision trước** mỗi doc, tối đa **~10 docs**; dùng `navigator.storage.estimate()`, vượt **80% quota** hoặc trần cứng **200 MiB** → xóa doc cũ nhất. Gặp `QuotaExceededError` → xóa revision cũ, thử lại 1 lần, thất bại thì hiện banner cảnh báo. Khi user lưu/tải xuống hoặc đóng doc → đặt `state = "clean"` và xóa entry.

## 3. Tránh đơ UI & an toàn RAM 6 GB iPad

Không có thread trên `wasm32`, nên **không bao giờ serialize trong frame `logic()`**:
- **Kích hoạt ghi:**
  - Debounce **2 giây** sau thao tác sửa cuối → đẩy vào `requestIdleCallback` (fallback `setTimeout(0)`).
  - Bắt `visibilitychange` → `hidden` (flush ngay trước khi Safari đóng băng tab nền) và `pagehide` (gắn cạnh `guard_unload` trong `web.rs`).
  - Giới hạn mất mát tối đa: **forced save mỗi 30 giây** khi tài liệu còn `dirty` (vì JetSam kill không bắn event nào).
- **Bảo vệ RAM:**
  - Gọi `photocraft_raster::headroom::ensure(...)` trước khi serialize; thiếu RAM → bỏ qua chu kỳ ghi và hiện notice *"Autosave tạm dừng: thiếu bộ nhớ"*.
  - Trần mỗi snapshot: **128 MiB** (vượt → hủy, xóa tile ghi dở, không nâng `state` lên `committed`).
  - Tile đã nén zstd sẵn → không nén lại; ghi theo lô ~4 MiB và `drop` buffer ngay sau mỗi `put`; giữ đúng 1 `Arc<Document>` đang ghi.

## 4. Luồng khôi phục (Recovery UX)

1. Lúc `start()` trong `apps/photocraft-web/src/web.rs`, mở `photocraft.autosave` **song song** với `indexed_presets::load()` (deadline 10s; nếu bị từ chối/timeout vẫn mở session bình thường).
2. Chỉ đọc store `meta` (rất nhẹ, chưa tải tile): nếu thấy bản `state ∈ {committed, adopted} && dirty` có `tab_id` khác và heartbeat cũ → gọi `notices::post(...)` hiện thông báo kèm nút **"Khôi phục"**.
3. **Không tự mở ngay lúc startup** để tránh tăng đột biến RAM khi vừa khởi động. Khi người dùng bấm **"Khôi phục"**, đọc async `manifest` + `tiles` → ráp `.pcraft` → đẩy thẳng vào **`Services::inbox`** (y hệt luồng kéo-thả file, không đụng kiến trúc desktop).

## 5. File cần tạo / sửa & Lints

- **Tạo mới:** `apps/photocraft-web/src/indexed_autosave.rs` (và `recovery_notice.rs` hoặc gộp chung).
- **Sửa:**
  - `apps/photocraft-web/src/web.rs` (`start`, `WebShell`, `logic`, `visibilitychange`/`pagehide`, notice khôi phục).
  - `apps/photocraft-web/src/main.rs` (`mod indexed_autosave;`).
  - `apps/photocraft-web/Cargo.toml`: thêm `web-sys` features: `"VisibilityState"`, `"PageTransitionEvent"`, `"StorageManager"`, `"Crypto"` (và `"IdleDeadline"` nếu dùng `request_idle_callback`, hoặc `setTimeout`).
  - `crates/format/src/autosave.rs` (nếu `PcraftWriter` chưa có sink ghi ra memory/callback): thêm `save_recovery_to(&doc, &mut dyn RecoverySink, ...)` tách riêng nhánh native.
- **Lints bắt buộc:** `#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]` và `unsafe_code = "forbid"`.
