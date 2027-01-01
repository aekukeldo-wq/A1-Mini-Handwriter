@echo off
title Build A1MiniHandwriter.exe (Rust)
cd /d "%~dp0"

where cargo >nul 2>&1
if errorlevel 1 (
    echo [ERROR] Rust (cargo) is not installed.
    echo Install rustup from https://rustup.rs/
    pause
    exit /b 1
)

echo Building release EXE...
cargo build --release
if errorlevel 1 (
    echo [ERROR] Cargo build failed.
    pause
    exit /b 1
)

if exist "target\release\a1mini-handwriter.exe" (
    copy /y "target\release\a1mini-handwriter.exe" "A1MiniHandwriter.exe" >nul
    echo [DONE] Ready: A1MiniHandwriter.exe
) else (
    echo [ERROR] EXE not found.
)
pause
