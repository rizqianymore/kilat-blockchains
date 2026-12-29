@echo off
title Kilat Wallet
cd /d "%~dp0"
if exist "target\x86_64-pc-windows-gnu\release\wallet-cli.exe" (
    "target\x86_64-pc-windows-gnu\release\wallet-cli.exe" %*
) else if exist "wallet-cli.exe" (
    "wallet-cli.exe" %*
) else (
    echo wallet-cli.exe tidak ditemukan.
)
echo.
pause
