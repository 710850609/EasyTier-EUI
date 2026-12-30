@echo off
chcp 65001 >nul
rem EasyTier-EUI Android 统一打包（Windows cmd）
rem 逻辑统一在 package-android.py，本脚本仅作为 cmd 入口。
setlocal
set "DIR=%~dp0"
where python >nul 2>nul
if %errorlevel%==0 (
  python "%DIR%package-android.py" %*
  exit /b %errorlevel%
)
where py >nul 2>nul
if %errorlevel%==0 (
  py -3 "%DIR%package-android.py" %*
  exit /b %errorlevel%
)
echo [package-android] ERROR: python not found in PATH 1>&2
exit /b 1
