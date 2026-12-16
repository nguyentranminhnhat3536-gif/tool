# Build a clean shareable zip without secrets / venv / local data
$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
Set-Location $Root

$Version = "4.0.0"
$Dist = Join-Path $Root "dist"
$Stage = Join-Path $Dist "nuoi-kenh-facebook-pro-v$Version"
$Zip = Join-Path $Dist "nuoi-kenh-facebook-pro-v$Version.zip"

if (Test-Path $Stage) { Remove-Item $Stage -Recurse -Force }
if (Test-Path $Zip) { Remove-Item $Zip -Force }
New-Item -ItemType Directory -Path $Stage | Out-Null

$excludeDirs = @(
    ".venv", "venv", ".git", "dist", "data", "__pycache__",
    ".mypy_cache", ".pytest_cache", ".idea", ".vscode"
)

Get-ChildItem -Force $Root | ForEach-Object {
    $name = $_.Name
    if ($excludeDirs -contains $name) { return }
    if ($name -eq "dist") { return }
    Copy-Item $_.FullName -Destination (Join-Path $Stage $name) -Recurse -Force
}

# Ensure empty data placeholder only
$dataDir = Join-Path $Stage "data"
New-Item -ItemType Directory -Path $dataDir -Force | Out-Null
Set-Content -Path (Join-Path $dataDir ".gitkeep") -Value ""

# Strip any accidental caches inside stage
Get-ChildItem $Stage -Recurse -Directory -Filter "__pycache__" -ErrorAction SilentlyContinue |
    Remove-Item -Recurse -Force

# Remove local env if copied
$envFile = Join-Path $Stage ".env"
if (Test-Path $envFile) { Remove-Item $envFile -Force }

Compress-Archive -Path $Stage -DestinationPath $Zip -Force
Remove-Item $Stage -Recurse -Force

Write-Host "Created: $Zip"
Write-Host "Share this zip. Recipients run install.bat / install.sh"

