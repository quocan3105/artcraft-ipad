# ArtCraft Cloud MCP Server & HTTP/LAN Gateway (`v1.2.0`)

Cổng MCP quản lý 4 ứng dụng web tối ưu cho tablet (**VectorCraft, PhotoCraft, LightCraft, CADCraft**) + **Hub GitHub Pages** (`https://quocan3105.github.io/artcraft-ipad/`).

## 1. Khởi chạy nhanh (Có Dashboard + Ô Prompt cho AI Agent)
- **Chỉ dùng trên máy này (Localhost):** nhấp đúp `start-gateway.cmd`
  - Dashboard & Ô Prompt: `http://127.0.0.1:4789/`
  - MCP Streamable HTTP:  `http://127.0.0.1:4789/mcp`
  - MCP SSE (tương thích): `http://127.0.0.1:4789/sse`
- **Kết nối từ máy khác chung Wi-Fi / LAN:** nhấp đúp `start-gateway-lan.cmd`
  - Lắng nghe `0.0.0.0:4789`, tự động hiển thị địa chỉ IP LAN (ví dụ `http://192.168.1.143:4789/mcp`) ngay trên Dashboard để copy 1 chạm.
  - Có thể thêm mật khẩu bảo vệ qua biến môi trường hoặc cờ CLI:
    `node gateway.js --lan --port 4789 --token <MAT_KHAU> --open`

## 2. Chế độ Stdio (đã đăng ký sẵn trong Antigravity)
- Chạy tự động bởi Antigravity qua `C:\Users\admin\.gemini\config\mcp_config.json`:
  `node C:/ARTCRAFT/tools/artcraft-mcp/server.js`

## 3. 5 công cụ MCP khả dụng
- `artcraft_status`: Kiểm tra lượt build cloud của 4 app + Hub, HTTP 200 live của `/`, `/photo/`, `/vector/`, `/light/`, `/cad/`, và `git status` local.
- `artcraft_build_logs`: Lấy chi tiết job/step và log lỗi cuối cho `photocraft`, `vectorcraft`, `lightcraft`, `cadcraft`, `hub`.
- `artcraft_trigger`: Kích hoạt build/deploy trên GitHub Actions (`hub_deploy`, `photocraft_build`, `vectorcraft_build`, `lightcraft_build`, `cadcraft_build`).
- `artcraft_handoff`: Đọc hoặc ghi bổ sung vào `C:\ARTCRAFT\HANDOFF_NEXT_SESSION.md`.
- `artcraft_tablet_usb`: Kiểm tra `adb devices` cho Galaxy Tab S8 và hướng dẫn debug nhanh.
