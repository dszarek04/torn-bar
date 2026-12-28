# Builds the release and makes Torn-Bar.zip: the ready program, the installer and the mod file.
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
cargo build --release
if ($LASTEXITCODE -ne 0) { exit 1 }
$stage = Join-Path $PSScriptRoot 'target\pack\Torn-Bar'
if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory -Force "$stage\app" | Out-Null
Copy-Item 'target\release\torn-bar.exe' "$stage\app\"
Copy-Item 'install.ps1', 'torn-bar.txt', 'README.md', 'LICENSE' $stage
$zip = Join-Path $PSScriptRoot 'Torn-Bar.zip'
if (Test-Path $zip) { Remove-Item $zip }
Compress-Archive -Path "$stage\*" -DestinationPath $zip
Write-Host "Made $zip"
