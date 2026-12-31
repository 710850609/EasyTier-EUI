@echo off
chcp 65001 >nul
rem EasyTier-EUI unified package dispatcher (cmd entry)
setlocal
set "DIR=%~dp0"
if "%~1"=="" (
  echo usage: %~nx0 ^<android^|desktop^|linux^|fnos^|openwrt^|info^> [args...] 1>&2
  exit /b 2
)
set "TARGET=%~1"
set "ALL=%*"
set "REST="
if not "%~2"=="" set "REST=%ALL:* =%"
if "%TARGET%"=="android" (
  call "%DIR%package-android.cmd" %REST%
  exit /b %errorlevel%
)
if "%TARGET%"=="desktop" (
  call "%DIR%package-desktop.cmd" %REST%
  exit /b %errorlevel%
)
if "%TARGET%"=="linux" (
  call "%DIR%package-linux.cmd" %REST%
  exit /b %errorlevel%
)
if "%TARGET%"=="windows" (
  echo [package] Windows only provides desktop artifact; use "desktop" target 1>&2
  exit /b 2
)
if "%TARGET%"=="macos" (
  echo [package] macOS only provides desktop artifact; use "desktop" target 1>&2
  exit /b 2
)
if "%TARGET%"=="fnos" (
  call "%DIR%package-fnos.cmd" %REST%
  exit /b %errorlevel%
)
if "%TARGET%"=="openwrt" (
  call "%DIR%package-openwrt.cmd" %REST%
  exit /b %errorlevel%
)
if "%TARGET%"=="info" (
  where python >nul 2>nul
  if %errorlevel%==0 (
    python "%DIR%version_info.py" %REST%
    exit /b %errorlevel%
  )
  where py >nul 2>nul
  if %errorlevel%==0 (
    py -3 "%DIR%version_info.py" %REST%
    exit /b %errorlevel%
  )
  echo [package] ERROR: python not found in PATH 1>&2
  exit /b 1
)
echo [package] unknown target: %TARGET% 1>&2
exit /b 2
