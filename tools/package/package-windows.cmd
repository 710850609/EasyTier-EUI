@echo off
rem EasyTier-EUI Windows packaging (cmd entry, shared logic in package-windows.py)
setlocal
set "DIR=%~dp0"
where python >nul 2>nul
if %errorlevel%==0 (
  python "%DIR%package-windows.py" %*
  exit /b %errorlevel%
)
where py >nul 2>nul
if %errorlevel%==0 (
  py -3 "%DIR%package-windows.py" %*
  exit /b %errorlevel%
)
echo [package-windows] ERROR: python not found in PATH 1>&2
exit /b 1
