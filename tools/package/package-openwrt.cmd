@echo off
chcp 65001 >nul
rem EasyTier-EUI OpenWrt ipk packaging (cmd entry, shared logic in package-openwrt.py)
setlocal
set "DIR=%~dp0"
where python >nul 2>nul
if %errorlevel%==0 (
  python "%DIR%package-openwrt.py" %*
  exit /b %errorlevel%
)
where py >nul 2>nul
if %errorlevel%==0 (
  py -3 "%DIR%package-openwrt.py" %*
  exit /b %errorlevel%
)
echo [package-openwrt] ERROR: python not found in PATH 1>&2
exit /b 1
