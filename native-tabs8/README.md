# Craft Studio Native — Galaxy Tab S8 Edition (4 Standalone Apps)

4 ứng dụng Android **độc lập hoàn toàn** (không dùng chung crate, không dùng chung Dart package, 4 `applicationId` riêng, 4 CI workflow riêng), thiết kế và tối ưu riêng cho phần cứng **Samsung Galaxy Tab S8** (`Snapdragon 8 Gen 1 · Adreno 730 Vulkan 1.3 · 120 Hz · 8/12 GB RAM · S Pen 240 Hz Air View Hover & Nút hông · Samsung DeX`).

## 4 Ứng dụng độc lập (Zero Cross-Coupling)

| Ứng dụng | Thư mục | Android `applicationId` | Engine Rust Vulkan (`arm64-v8a`) | Workflow CI |
|---|---|---|---|---|
| **PhotoCraft S8** | `native-tabs8/photocraft-android/` | `com.craftstudio.tabs8.photocraft_tabs8` | `libphotocraft_vulkan.so` (`wgpu` Vulkan + Dirty-Rect Multi-Layer + 240Hz S Pen Brush) | `.github/workflows/android-photocraft.yml` |
| **LightCraft S8** | `native-tabs8/lightcraft-android/` | `com.craftstudio.tabs8.lightcraft_tabs8` | `liblightcraft_vulkan.so` (`wgpu` WGSL GPU Develop Pipeline + Film Presets + RGB Histogram) | `.github/workflows/android-lightcraft.yml` |
| **VectorCraft S8** | `native-tabs8/vectorcraft-android/` | `com.craftstudio.tabs8.vectorcraft_tabs8` | `libvectorcraft_vulkan.so` (`lyon_tessellation` + `wgpu` Vulkan + RDP S Pen + SVG Export) | `.github/workflows/android-vectorcraft.yml` |
| **CADCraft S8** | `native-tabs8/cadcraft-android/` | `com.craftstudio.tabs8.cadcraft_tabs8` | `libcadcraft_vulkan.so` (`wgpu` Vulkan `LineList` CAD + OSNAP/ORTHO + Command Bar + DXF R12) | `.github/workflows/android-cadcraft.yml` |

## Kiến trúc tối ưu hiệu năng & nhiệt độ cho Snapdragon 8 Gen 1

1. **Zero-Copy Flutter Impeller + Rust Vulkan Canvas (`SurfaceProducer` → `ANativeWindow`):**
   - Flutter chạy Impeller Vulkan 120 Hz, cấp `TextureRegistry.SurfaceProducer` (`AHardwareBuffer`).
   - Rust nhận trực tiếp `ANativeWindow_fromSurface` qua JNI và dựng `wgpu` Vulkan surface (`PresentMode::Fifo`). **0 byte pixel copy qua CPU/Dart**.
2. **S Pen 240 Hz Direct-to-Rust (Bypass Dart):**
   - `SpenInputController.kt` giải nén toàn bộ `MotionEvent.getHistorical*` (`pressure`, `AXIS_TILT`, `orientation`, `ACTION_HOVER_MOVE`, `BUTTON_STYLUS_PRIMARY`) và gọi thẳng JNI primitive xuống Rust.
   - Chống chạm lòng bàn tay phần cứng (`TOOL_TYPE_STYLUS` khóa ngón tay trong cửa sổ 280 ms) nhưng vẫn mở 2 ngón tay Pinch-Zoom-Rotate khi nhấc bút.
3. **Snapdragon 8 Gen 1 Thermal Governor + ADPF:**
   - **0 FPS khi đứng yên:** Luồng render Vulkan ngủ hoàn toàn trên `Condvar` khi `!dirty` → máy mát và tiết kiệm pin tối đa.
   - **Android `PowerManager` + `getThermalHeadroom(10)` + ADPF `PerformanceHintManager` (API 31+):**
     - `COOL`: `120 Hz` · Scale `100%` · Tối đa `6` luồng `rayon` (tránh ghim 100% nhân Cortex-X2 gây quá nhiệt).
     - `WARM`: `90 Hz` · Scale `88–92%` · `4` luồng.
     - `HOT`: `60 Hz` · Scale `75–82%` · `2` luồng.
     - `CRITICAL`: `30 Hz` · Scale `65–72%` · `1` luồng.
   - 3 chế độ chuyển trực tiếp trên thanh công cụ: **`Eco` (60 Hz mát nhất)** · **`Auto` (Cân bằng 120 Hz)** · **`120Hz` (Turbo)**.
4. **Biên dịch thuần ARM64 Tab S8 (`arm64-v8a`):**
   - `rustflags = ["-C", "target-feature=+neon,+fp16,+dotprod", "-C", "link-arg=-Wl,-z,max-page-size=16384"]`.
   - Đọc/ghi trực tiếp bộ nhớ trong, thẻ microSD, SSD USB-C qua Android SAF (`ACTION_OPEN_DOCUMENT` / `ACTION_CREATE_DOCUMENT`).

## Build từng app độc lập

```bash
bash native-tabs8/photocraft-android/build_android.sh
bash native-tabs8/lightcraft-android/build_android.sh
bash native-tabs8/vectorcraft-android/build_android.sh
bash native-tabs8/cadcraft-android/build_android.sh
```
