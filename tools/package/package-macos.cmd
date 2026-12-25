@echo off
rem EasyTier-EUI macOS packaging (cmd entry, shared logic in package-macos.py)
setlocal
set "DIR=%~dp0"
where python >nul 2>nul
if %errorlevel%==0 (
  python "%DIR%package-macos.py" %*
  exit /b %errorlevel%
)
where py >nul 2>nul
if %errorlevel%==0 (
  py -3 "%DIR%package-macos.py" %*
  exit /b %errorlevel%
)
echo [package-macos] ERROR: python not found in PATH 1>&2
exit /b 1
