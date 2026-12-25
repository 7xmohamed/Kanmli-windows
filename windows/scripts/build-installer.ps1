# build-installer.ps1 - build the Kanmli MSI (WiX v5) from release binaries and the verified model.
# Prerequisite: dotnet tool install --global wix --version 5.0.2 ; wix extension add -g WixToolset.UI.wixext/5.0.2
#   powershell -ExecutionPolicy Bypass -File .\windows\scripts\build-installer.ps1 [-Data target\type3arabi.dat]
[CmdletBinding()]
param([switch]$SkipBuild, [string]$Data = "target\type3arabi.dat")

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$WindowsRoot = Join-Path $RepoRoot "windows"
$Version = (Select-String -Path (Join-Path $WindowsRoot "Cargo.toml") -Pattern '^version = "(.+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw "Version '$Version' must be X.Y.Z" }
$BuildDir = Join-Path $RepoRoot "target\tip"
$Payload = Join-Path $RepoRoot "target\installer\payload"
$Out = Join-Path $RepoRoot "target\installer\Kanmli-$Version-x64.msi"
$env:PATH = "$env:PATH;$env:USERPROFILE\.dotnet\tools"
$env:CARGO_INCREMENTAL = "0"

Push-Location $WindowsRoot
try {
    $dat = if ([System.IO.Path]::IsPathRooted($Data)) { $Data } else { Join-Path $RepoRoot $Data }
    if (-not (Test-Path $dat)) { throw "Missing $dat - run windows\scripts\fetch-model.ps1 first" }

    if (-not $SkipBuild) {
        Write-Host "[1/3] Building release DLLs (x64, x86) and hotkey companion..." -ForegroundColor Yellow
        cargo build -p kanmli-tip -p kanmli-hotkey --release --target x86_64-pc-windows-msvc --target-dir $BuildDir
        if ($LASTEXITCODE -ne 0) { throw "x64 build failed" }
        cargo build -p kanmli-tip --release --target i686-pc-windows-msvc --target-dir $BuildDir
        if ($LASTEXITCODE -ne 0) { throw "x86 build failed" }
    }

    Write-Host "[2/3] Assembling payload..." -ForegroundColor Yellow
    Remove-Item $Payload -Recurse -Force -ErrorAction SilentlyContinue
    New-Item -ItemType Directory -Force -Path (Join-Path $Payload "x64"), (Join-Path $Payload "x86") | Out-Null
    Copy-Item (Join-Path $BuildDir "x86_64-pc-windows-msvc\release\kanmli_tip.dll") (Join-Path $Payload "x64\kanmli_tip.dll")
    Copy-Item (Join-Path $BuildDir "i686-pc-windows-msvc\release\kanmli_tip.dll") (Join-Path $Payload "x86\kanmli_tip.dll")
    Copy-Item (Join-Path $BuildDir "x86_64-pc-windows-msvc\release\kanmli-hotkey.exe") (Join-Path $Payload "kanmli-hotkey.exe")
    Copy-Item $dat (Join-Path $Payload "type3arabi.dat")
    Copy-Item (Join-Path $RepoRoot "data\default-words.tsv") (Join-Path $Payload "default-words.tsv")
    foreach ($pair in @(
        @("LICENSE", "LICENSE"),
        @("NOTICE", "NOTICE"),
        @("windows\installer\MODEL-LICENSE.txt", "MODEL-LICENSE.txt"),
        @("vendor\type3arabi-1.1.5\NOTICE.md", "TYPE3ARABI-NOTICE.md"),
        @("vendor\type3arabi-1.1.5\DATASETS.md", "DATASETS.md"),
        @("vendor\type3arabi-1.1.5\COPYRIGHT.md", "COPYRIGHT.md"),
        @("windows\installer\License.rtf", "License.rtf"),
        @("windows\installer\WixUIDialog.bmp", "WixUIDialog.bmp"),
        @("windows\installer\WixUIBanner.bmp", "WixUIBanner.bmp"),
        @("vendor\type3arabi-1.1.5\apps\settings\icons\icon.ico", "icon.ico")
    )) {
        Copy-Item (Join-Path $RepoRoot $pair[0]) (Join-Path $Payload $pair[1]) -Force
    }

    Write-Host "[3/3] Building MSI..." -ForegroundColor Yellow
    wix build (Join-Path $WindowsRoot "installer\Kanmli.wxs") -arch x64 `
        -ext WixToolset.UI.wixext `
        -loc (Join-Path $WindowsRoot "installer\Kanmli.wxl") -culture en-US `
        -d "Payload=$Payload" -d "Version=$Version" -o $Out
    if ($LASTEXITCODE -ne 0) { throw "wix build failed" }
    Write-Host "=== Built $Out ===" -ForegroundColor Green
} finally { Pop-Location }
