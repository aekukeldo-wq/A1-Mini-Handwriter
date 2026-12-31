@echo off
title Build A1MiniHandwriter.exe
cd /d "%~dp0"

set "PY="
where python >nul 2>&1 && set "PY=python"
if not defined PY (
    where py >nul 2>&1 && set "PY=py -3"
)
if not defined PY (
    echo [ERROR] Python 3 is not installed or not in PATH.
    echo Download Python 3.12 from https://www.python.org/downloads/
    pause
    exit /b 1
)

echo Using: %PY%
echo Installing dependencies...
%PY% -m pip install --upgrade pip
%PY% -m pip install -r requirements.txt pyinstaller
if errorlevel 1 (
    echo [ERROR] Failed to install dependencies.
    pause
    exit /b 1
)

echo Building A1MiniHandwriter.exe...
%PY% -m PyInstaller --noconfirm a1mini_handwriter.spec
if errorlevel 1 (
    echo [ERROR] PyInstaller build failed.
    pause
    exit /b 1
)

echo.
if exist "dist\A1MiniHandwriter.exe" (
    echo [DONE] Ready: dist\A1MiniHandwriter.exe
) else (
    echo [ERROR] EXE file not found after build.
)
pause
