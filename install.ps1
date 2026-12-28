# Torn Bar, by dszarek04
# Installs the widget into WinRust and starts it. Run it again to update; -Uninstall removes everything.
# Uses the ready "app" folder of the release zip. Without it, builds from src (needs Rust).
param([switch]$Uninstall)
$ErrorActionPreference = 'Stop'
$mods = "$env:APPDATA\WinRust\mods"
$dest = "$env:LOCALAPPDATA\WinRust\torn-bar"
$exe = "$dest\torn-bar.exe"

function Fail($text) { Write-Host $text -ForegroundColor Red; exit 1 }

function Stop-Widget {
    if (Test-Path $exe) { & $exe --close }
    $session = (Get-Process -Id $PID).SessionId
    for ($i = 0; $i -lt 30; $i++) {
        if (-not (Get-Process torn-bar -ErrorAction SilentlyContinue | Where-Object { $_.SessionId -eq $session })) { return }
        Start-Sleep -Milliseconds 200
    }
    Get-Process torn-bar -ErrorAction SilentlyContinue | Where-Object { $_.SessionId -eq $session } | Stop-Process -Force
}

$admin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
if ($admin) { Fail 'Run this as your normal user, not as administrator: the widget is installed for you only.' }

if ($Uninstall) {
    Stop-Widget
    Remove-Item "$mods\torn-bar.txt" -ErrorAction SilentlyContinue
    if (Test-Path $dest) { Remove-Item $dest -Recurse -Force }
    Write-Host 'Torn Bar was removed, with its settings and your API key.'
    exit 0
}

if (-not (Test-Path $mods)) { Fail 'WinRust was not found. Install WinRust (with topbar and rust-search) first: https://github.com/HuhDept/WinRust' }

$ready = Join-Path $PSScriptRoot 'app\torn-bar.exe'
if (-not (Test-Path $ready)) {
    if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { Fail 'No "app" folder here and Rust is not installed. Download Torn-Bar.zip from https://github.com/dszarek04/torn-bar/releases instead.' }
    Write-Host 'Building from source...'
    Push-Location $PSScriptRoot
    try { cargo build --release; if ($LASTEXITCODE -ne 0) { Fail 'The build failed.' } } finally { Pop-Location }
    $ready = Join-Path $PSScriptRoot 'target\release\torn-bar.exe'
}

Stop-Widget
New-Item -ItemType Directory -Force $dest | Out-Null
Copy-Item $ready $exe -Force                                    # settings.ini and the icons folder stay as they are
Copy-Item (Join-Path $PSScriptRoot 'torn-bar.txt') "$mods\torn-bar.txt" -Force
Start-Process $exe
Write-Host 'Torn Bar is installed and running. Right-click it on the taskbar to set your API key.'
