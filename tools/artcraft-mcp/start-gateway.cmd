@echo off
title ArtCraft MCP Gateway (Local)
cd /d "%~dp0"
chcp 65001 >nul 2>nul
echo ============================================================
echo   ArtCraft MCP Gateway - che do LOCAL (127.0.0.1)
echo.
echo   Dashboard : http://127.0.0.1:4789/
echo   MCP HTTP  : http://127.0.0.1:4789/mcp
echo   MCP SSE   : http://127.0.0.1:4789/sse
echo   Health    : http://127.0.0.1:4789/health
echo ============================================================
echo   Dang khoi dong server... se tu mo trinh duyet sau khi len cong.
echo   Nhan Ctrl+C de dung, hoac dong cua so nay.
echo ============================================================
node "%~dp0gateway.js" --host 127.0.0.1 --port 4789 --open
pause
