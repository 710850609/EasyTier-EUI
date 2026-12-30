@echo off
chcp 65001 >nul
rem EasyTier-EUI Tauri 2 desktop packaging (cmd entry, shared logic in package-desktop.py)
setlocal
set "DIR=%~dp0"
where python >nul 2>nul
if %errorlevel%==0 (
  python "%DIR%package-desktop.py" %*
  exit /b %errorlevel%
)
where py >nul 2>nul
if %errorlevel%==0 (
  py -3 "%DIR%package-desktop.py" %*
  exit /b %errorlevel%
)
echo [package-desktop] ERROR: python not found in PATH 1>&2
exit /b 1
