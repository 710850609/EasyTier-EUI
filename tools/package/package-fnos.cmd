@echo off
chcp 65001 >nul
rem EasyTier-EUI fnOS fpk packaging (cmd entry, shared logic in package-fnos.py)
setlocal
set "DIR=%~dp0"
where python >nul 2>nul
if %errorlevel%==0 (
  python "%DIR%package-fnos.py" %*
  exit /b %errorlevel%
)
where py >nul 2>nul
if %errorlevel%==0 (
  py -3 "%DIR%package-fnos.py" %*
  exit /b %errorlevel%
)
echo [package-fnos] ERROR: python not found in PATH 1>&2
exit /b 1
