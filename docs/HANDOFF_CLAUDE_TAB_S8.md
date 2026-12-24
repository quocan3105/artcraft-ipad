# Bàn giao phần Claude Code: VectorCraft và CADCraft trên Galaxy Tab S8

> Cập nhật: 2026-12-25, rạng sáng (giờ Việt Nam).
> Dành cho: phiên chat trên cloud tiếp tục việc này, và chủ dự án khi xem trên điện thoại.
> Phần của Antigravity (LightCraft, PhotoCraft, Hub) nằm ở [HANDOFF.md](./HANDOFF.md). File này không lặp lại phần đó.

## 1. Đang ở đâu

| App | Nhánh chứa mã | Commit | Bản build | Trên Tab S8 | Release `android-tab-s8-latest` |
|---|---|---|---|---|---|
| VectorCraft | `vectorcraft` / `android-tab-s8` | `1b9d483` | [51562743220](https://github.com/quocan3105/photocraft/actions/runs/51562743220), xanh | Đã cài bản này | Đã phát hành bản này |
| CADCraft (bản của Claude) | `cadcraft` / `android-tab-s8-input` | `d62e906` | [51632377495](https://github.com/quocan3105/cadcraft/actions/runs/51632377495), đang chạy lúc viết | Đang cài bản cũ hơn (`688e477`) | Chưa phát hành |
| CADCraft (bản của Antigravity) | `cadcraft` / `android-tab-s8` | `e5bc8fb` | 51499950811, xanh | Đã gỡ | Đang là bản phát hành |
| PhotoCraft | `photocraft` / `android-tab-s8` | `d806873` | Antigravity phụ trách | Xem HANDOFF.md | Xem HANDOFF.md |
| LightCraft | `lightcraft` / `android-tab-s8` | `c12d4ca` | Antigravity phụ trách | Xem HANDOFF.md | Xem HANDOFF.md |

Mọi thứ đã nằm trên GitHub. Không còn commit nào chỉ có trên laptop.

## 2. Việc cần làm tiếp

1. **Cài bản CADCraft mới (`d62e906`) lên Tab S8 và thử tay.** Cách cài ở mục 5. Những chỗ cần thử:
   - Nhấn giữ một ngón khoảng nửa giây rồi chờ thêm một nhịp: phải mở menu, không lặp lại lệnh cũ.
   - Nút bên của S Pen khi bút lơ lửng: bấm nhanh là Enter, giữ rồi thả là menu.
   - Lăn chuột ngay khi vừa mở app, chưa di chuột: phải phóng to, thu nhỏ được.
   - Thanh nút: kéo chỗ chấm để dời, bấm mũi tên để gập (gập rồi vẫn còn Esc, Enter, Keys). Tắt mở lại app, vị trí phải giữ nguyên.
   - Nút Keys: phải bật được bàn phím ảo cả khi đang gắn bàn phím bao da.
   - Tự lưu: vẽ vài nét, không lưu, về màn hình chính, vuốt tắt app rồi mở lại. App phải hiện danh sách khôi phục bản vẽ.
   - Kê tay lên màn hình khi viết bằng bút, và chuột hoặc touchpad thật trong DeX.
   - Mở và lưu file DWG, DXF.
2. **Nếu bản đó chạy tốt:** hỏi chủ dự án rồi mới gộp `android-tab-s8-input` vào `android-tab-s8` và phát hành. Nhánh `android-tab-s8` của CADCraft là của Antigravity, và đẩy lên đó sẽ tự ghi đè release.
3. **Khóa ký cố định (nên làm sớm, cần chủ dự án đồng ý).** Hiện mỗi lần build dùng một khóa tạm khác nhau, nên phải gỡ app cũ trước khi cài bản mới, và gỡ app là mất dữ liệu bên trong. Cách sửa: tạo một khóa rồi lưu vào secret `ANDROID_KEYSTORE_B64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`, `ANDROID_KEY_PASSWORD` của từng repo. Workflow đã đọc sẵn các secret này. Không ghi khóa hay mật khẩu vào mã nguồn hoặc vào chat.
4. **Tiếng Việt cho CADCraft:** app có sẵn bản dịch, nhưng vỏ Android chưa báo ngôn ngữ của máy nên giao diện hiện tiếng Anh.
5. **VectorCraft** chưa mở và lưu được DWG, hãy dùng DXF.

## 3. CADCraft: đã làm gì, đã đo gì

Mã nằm trong `apps/cadcraft-android/` (vỏ Android) và `crates/ui-egui/src/canvas.rs` (cử chỉ hai ngón).

| Phần | File |
|---|---|
| Ngón tay và bút: chạm, kéo, nhấn giữ, hai ngón | `src/touch.rs` |
| Chuột, bút lơ lửng, nút bên, bàn phím ảo, phím bổ trợ | `src/input.rs`, cùng `MainActivity.java` gửi qua ống `input.fifo` |
| Thanh nút nổi | `src/bar.rs` |
| Chọn nhân nhanh cho luồng giao diện | `src/cores.rs` |
| Tự lưu, khôi phục, thoát app | `src/lib.rs` |

**Đã thử trên Tab S8 với bản `688e477`:**

- Bản vẽ 20.000 đối tượng: 121–125 FPS khi di và phóng, RAM khoảng 192–208 MB.
- Chạm để đặt điểm, kéo một ngón để quét chọn, hai ngón để di và phóng, gõ lệnh, tọa độ, Ctrl+Z: đều đúng.
- S Pen giả lập: chạm chọn điểm, lơ lửng thấy con trỏ và đường kéo theo: đúng.

**Lỗi tìm thấy trong lần thử đó, đã sửa ở `0516e52` và `d62e906` nhưng chưa thử lại trên máy:**

- Nhấn giữ thì lặp lại lệnh trước thay vì mở menu.
- Lăn chuột không có tác dụng nếu chưa di chuột.
- Thanh nút che ô lệnh, và dòng FPS che thanh menu.
- Tự lưu chưa bao giờ được bật, nên Android tắt app là mất bản vẽ chưa lưu.
- Nút Keys không bật được bàn phím ảo khi đang gắn bàn phím bao da.
- Lệnh thoát trong menu không đóng app.

**Kiểm tra tự động của `d62e906`:** đang chạy lúc viết, xem kết quả ở [lần build 51632377495](https://github.com/quocan3105/cadcraft/actions/runs/51632377495).

## 4. VectorCraft: đã làm gì, đã đo gì

- Vẽ bằng bút chì trên Tab S8: 62–95 FPS. Bản đầu tiên là 31–34 FPS.
- Trên máy đo ARM64: vẽ trong tài liệu nhẹ từ 22,7 xuống 17,2 ms mỗi khung, tài liệu nặng từ 15,5 xuống 10,1 ms, nhờ biên dịch theo bản ghi mã nào chạy nhiều (PGO).
- Kiểm tra giao diện: [51571033202](https://github.com/quocan3105/photocraft/actions/runs/51571033202), xanh hết.
- **GitHub không chạy Actions cho repo `vectorcraft`** (từ 2026-12-23, chưa rõ nguyên nhân). APK vì vậy được build bằng `.github/workflows/vectorcraft-apk.yml` trong repo `photocraft`, nhánh `android-tab-s8`.

## 5. Làm tiếp không cần laptop

**Build lại** (cần `gh` đã đăng nhập, hoặc bấm nút "Re-run all jobs" trên trang của lần chạy):

```bash
# CADCraft: chỉ cần đẩy commit lên nhánh android-tab-s8-input, build tự chạy.
# Ghi [test] trong nội dung commit nếu chỉ muốn chạy kiểm tra, không build APK.

# VectorCraft: đẩy commit lên vectorcraft/android-tab-s8, rồi chạy lại lần build này.
# Nó luôn lấy commit mới nhất của nhánh.
gh run rerun 51562743220 -R quocan3105/photocraft
```

GitHub chỉ cho chạy lại trong 30 ngày kể từ lần chạy đầu. Sau đó, hãy sửa và đẩy file `vectorcraft-apk.yml` để tạo lần chạy mới. Nhánh đó Antigravity cũng dùng, nên phải `git fetch` và xem trước khi đẩy.

**Cài lên Tab S8 bằng chính máy tính bảng:**

1. VectorCraft: tải APK từ [trang release](https://github.com/quocan3105/vectorcraft/releases/tag/android-tab-s8-latest).
2. CADCraft bản mới: mở [lần build 51632377495](https://github.com/quocan3105/cadcraft/actions/runs/51632377495) khi đã đăng nhập GitHub, tải mục `CADCraft-TabS8-arm64` ở phần Artifacts, rồi giải nén. Artifact được giữ 30 ngày.
3. Lưu bản vẽ ra ngoài app, gỡ app cũ, rồi mở APK để cài.

Phiên cloud không nối được với Tab S8. Phần thử trên máy phải do người dùng làm, hoặc làm từ laptop qua adb.

## 6. Quy tắc

- Không chạy `cargo`, `rustc`, `gradle` hay NDK trên laptop. Mọi thứ build bằng GitHub Actions.
- Không đụng nhánh `main` và `ipad-2020` của các app: bản web đang chạy lấy từ đó.
- Antigravity phụ trách LightCraft, PhotoCraft, Hub và nhánh `android-tab-s8` của CADCraft. Trước khi đẩy lên nơi Antigravity cũng làm, hãy `git fetch` và xem commit mới. Không force-push.
- Chỉ cài lên Tab S8 khi chủ dự án bảo. Antigravity cũng dùng máy đó qua adb.
- Hỏi chủ dự án trước khi phát hành, gộp nhánh, tạo secret hoặc xóa bất cứ thứ gì.
- Theo `AGENTS.md` của từng repo: không thêm `unsafe`, không bỏ hay nới kiểm tra, sửa cảnh báo thay vì tắt nó.
