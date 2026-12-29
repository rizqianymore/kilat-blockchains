# Kilat Wallet Windows Installer (per-user, no admin required)
$ErrorActionPreference = "Stop"

$InstallDir = Join-Path $env:LOCALAPPDATA "KilatWallet"
New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null

$SrcExe = "target\x86_64-pc-windows-gnu\release\wallet-cli.exe"
if (-not (Test-Path $SrcExe)) {
    $SrcExe = "target\release\wallet-cli.exe"
}
if (-not (Test-Path $SrcExe)) {
    Write-Host "Build wallet-cli.exe terlebih dahulu:" -ForegroundColor Yellow
    Write-Host "  cargo build --release --bin wallet-cli"
    exit 1
}

$DstExe = Join-Path $InstallDir "wallet-cli.exe"
Copy-Item -Force -Path $SrcExe -Destination $DstExe

# Add to user PATH if not already present
$UserPath = [Environment]::GetEnvironmentVariable("Path", "User")
if ($UserPath -notlike "*$InstallDir*") {
    [Environment]::SetEnvironmentVariable("Path", "$UserPath;$InstallDir", "User")
    Write-Host "Added $InstallDir to user PATH."
}

# Create Desktop shortcut "Kilat Wallet"
$Desktop = [Environment]::GetFolderPath("Desktop")
$ShortcutPath = Join-Path $Desktop "Kilat Wallet.lnk"
$WshShell = New-Object -ComObject WScript.Shell
$Shortcut = $WshShell.CreateShortcut($ShortcutPath)
$Shortcut.TargetPath = $DstExe
$Shortcut.WorkingDirectory = $InstallDir
$Shortcut.Description = "Kilat Blockchain Wallet CLI"
$Shortcut.Save()

Write-Host ""
Write-Host "Kilat Wallet berhasil terinstall!" -ForegroundColor Green
Write-Host "  Lokasi   : $DstExe"
Write-Host "  Shortcut : $ShortcutPath"
Write-Host "Sekarang tinggal double-click ikon 'Kilat Wallet' di Desktop."
