@echo off
chcp 65001 >nul
rem EasyTier-EUI Linux packaging (cmd entry, shared logic in package-linux.py)
setlocal
set "DIR=%~dp0"
where python >nul 2>nul
if %errorlevel%==0 (
  python "%DIR%package-linux.py" %*
  exit /b %errorlevel%
)
where py >nul 2>nul
if %errorlevel%==0 (
  py -3 "%DIR%package-linux.py" %*
  exit /b %errorlevel%
)
echo [package-linux] ERROR: python not found in PATH 1>&2
exit /b 1
