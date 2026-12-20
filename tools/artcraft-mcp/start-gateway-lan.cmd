@echo off
title ArtCraft MCP Gateway (Local + LAN)
cd /d "%~dp0"
chcp 65001 >nul 2>nul
echo ============================================================
echo   ArtCraft MCP Gateway - mo cong cho MAY KHAC trong LAN
echo   Bind 0.0.0.0:4789 (may khac cung Wi-Fi/LAN ket noi duoc)
echo.
echo   Dashboard : http://127.0.0.1:4789/   (hoac http://<IP-LAN>:4789/)
echo   MCP HTTP  : http://<IP-LAN>:4789/mcp
echo   MCP SSE   : http://<IP-LAN>:4789/sse
echo.
echo   Neu may khac KHONG noi duoc, mo cong TCP 4789 tren Windows Firewall:
echo     netsh advfirewall firewall add rule name="ArtCraft MCP 4789" dir=in action=allow protocol=TCP localport=4789
echo   (Hoac: Windows Security -^> Firewall -^> Allow an app -^> Them cong 4789)
echo ============================================================
echo   Dang khoi dong server... se tu mo trinh duyet sau khi len cong.
echo   Nhan Ctrl+C de dung, hoac dong cua so nay.
echo ============================================================
node "%~dp0gateway.js" --lan --port 4789 --open
pause
