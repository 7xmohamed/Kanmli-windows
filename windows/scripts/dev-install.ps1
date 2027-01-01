# dev-install.ps1 - build and install the Kanmli Windows keyboard for development.
#
# Unlike the upstream Type3arabi script, this NEVER calls $ar.InputMethodTips.Clear():
# it only adds Kanmli's own ar-SA tip to the user's language list (and leaves any other
# Arabic / ar-SA keyboards, including ar-SA Arabic 101, untouched).
#
# Run from the repository root:
#   powershell -ExecutionPolicy Bypass -File .\windows\scripts\dev-install.ps1
[CmdletBinding()]
param(
    [switch]$SkipBuild,
    [switch]$Elevated,
    [ValidateSet("french", "us", "follow")][string]$Letters = "",
    [string]$Model = "target\type3arabi.dat"
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$Clsid = "{6B1E4C9A-3F2D-4E8B-9A71-2D5C8E7F0B31}"
$ProfileGuid = "{C4E9A72B-8D16-4F3C-B052-7A1E9D4C6F82}"
# ar-MA: Kanmli joins the user's existing Arabic (Morocco) language, so no new language is added.
$Lang = "ar-MA"
$Tip = "1801:$Clsid$ProfileGuid"
# The first release registered under ar-SA; its tip is removed from every language on install.
$LegacyTip = "0401:$Clsid$ProfileGuid"
$InstallDir = if ($env:ProgramW6432) { Join-Path $env:ProgramW6432 "Kanmli" } else { Join-Path $env:ProgramFiles "Kanmli" }
$BuildDir = Join-Path $RepoRoot "target\tip"
$env:CARGO_INCREMENTAL = "0"

function Test-Admin {
    ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(
        [Security.Principal.WindowsBuiltInRole]::Administrator)
}

# Phase 1 (normal user): build x64 + x86 DLLs into target\tip (never load DLLs from target\debug).
if (-not $Elevated) {
    Write-Host "=== Kanmli dev install ===" -ForegroundColor Cyan
    Push-Location (Join-Path $RepoRoot "windows")
    try {
        $dat = if ([System.IO.Path]::IsPathRooted($Model)) { $Model } else { Join-Path $RepoRoot $Model }
        if (-not (Test-Path $dat)) {
            Write-Host "[1/4] Fetching the verified language model..." -ForegroundColor Yellow
            & (Join-Path $RepoRoot "windows\scripts\fetch-model.ps1") -Out $dat
        }
        if (-not $SkipBuild) {
            Write-Host "[2/4] Building TIP DLLs (x64, x86)..." -ForegroundColor Yellow
            cargo build -p kanmli-tip -p kanmli-hotkey --release --target x86_64-pc-windows-msvc --target-dir $BuildDir
            if ($LASTEXITCODE -ne 0) { throw "x64 build failed" }
            cargo build -p kanmli-tip --release --target i686-pc-windows-msvc --target-dir $BuildDir
            if ($LASTEXITCODE -ne 0) { throw "x86 build failed" }
        }
    } finally { Pop-Location }

    if (Test-Admin) {
        & $PSCommandPath -Elevated -SkipBuild -Model $Model
        exit $LASTEXITCODE
    }
    Write-Host "Requesting administrator rights to register the keyboard..." -ForegroundColor Cyan
    $argList = @("-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "`"$PSCommandPath`"", "-Elevated", "-SkipBuild", "-Model", "`"$Model`"")
    $proc = Start-Process powershell.exe -ArgumentList $argList -Verb RunAs -Wait -PassThru
    exit $proc.ExitCode
}

# Phase 2 (elevated)
$log = Join-Path $env:TEMP "kanmli-dev-install.log"
Start-Transcript -Path $log -Force | Out-Null
try {
    $srcX64 = Join-Path $BuildDir "x86_64-pc-windows-msvc\release\kanmli_tip.dll"
    $srcX86 = Join-Path $BuildDir "i686-pc-windows-msvc\release\kanmli_tip.dll"
    $srcHotkey = Join-Path $BuildDir "x86_64-pc-windows-msvc\release\kanmli-hotkey.exe"
    $dat = if ([System.IO.Path]::IsPathRooted($Model)) { $Model } else { Join-Path $RepoRoot $Model }
    foreach ($f in @($srcX64, $srcX86, $srcHotkey, $dat)) {
        if (-not (Test-Path $f)) { throw "Missing $f - run without -SkipBuild first." }
    }

    Write-Host "[3/4] Copying files to $InstallDir ..." -ForegroundColor Yellow
    $stamp = Get-Date -Format "yyyyMMddHHmmss"
    function Copy-Replacing($src, $dst) {
        New-Item -ItemType Directory -Force -Path (Split-Path $dst) | Out-Null
        if (Test-Path $dst) {
            try { Remove-Item $dst -Force } catch { Rename-Item $dst "$dst.old-$stamp" -Force }
        }
        Copy-Item $src $dst -Force
    }
    $dstX64 = Join-Path $InstallDir "x64\kanmli_tip.dll"
    $dstX86 = Join-Path $InstallDir "x86\kanmli_tip.dll"
    Copy-Replacing $srcX64 $dstX64
    Copy-Replacing $srcX86 $dstX86
    Copy-Replacing $srcHotkey (Join-Path $InstallDir "kanmli-hotkey.exe")
    Copy-Replacing $dat (Join-Path $InstallDir "type3arabi.dat")
    Copy-Item (Join-Path $RepoRoot "data\default-words.tsv") (Join-Path $InstallDir "default-words.tsv") -Force
    foreach ($pair in @(
        @("LICENSE", "LICENSE.txt"),
        @("NOTICE", "NOTICE"),
        @("windows\installer\MODEL-LICENSE.txt", "MODEL-LICENSE.txt"),
        @("vendor\type3arabi-1.1.5\NOTICE.md", "TYPE3ARABI-NOTICE.md"),
        @("vendor\type3arabi-1.1.5\DATASETS.md", "DATASETS.md"),
        @("vendor\type3arabi-1.1.5\COPYRIGHT.md", "COPYRIGHT.md")
    )) {
        Copy-Item (Join-Path $RepoRoot $pair[0]) (Join-Path $InstallDir $pair[1]) -Force
    }
    Add-Type -Namespace KMLI -Name Fs -MemberDefinition '[DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)] public static extern bool MoveFileExW(string from, string to, int flags);'
    Get-ChildItem $InstallDir -Recurse -Filter "*.old-*" | ForEach-Object {
        try { Remove-Item $_.FullName -Force -ErrorAction Stop }
        catch { [void][KMLI.Fs]::MoveFileExW($_.FullName, $null, 4) }
    }

    Write-Host "[4/4] Registering the input method (adding only Kanmli's tip)..." -ForegroundColor Yellow
    $regsvr64 = Join-Path $env:SystemRoot "System32\regsvr32.exe"
    $regsvr32 = Join-Path $env:SystemRoot "SysWOW64\regsvr32.exe"
    foreach ($pair in @(@($regsvr64, $dstX64), @($regsvr32, $dstX86))) {
        $exe, $dll = $pair
        if (-not (Test-Path $exe)) { continue }
        $p = Start-Process $exe -ArgumentList "/s", "`"$dll`"" -Wait -NoNewWindow -PassThru
        if ($p.ExitCode -ne 0) { throw "regsvr32 failed for $dll (exit $($p.ExitCode))" }
    }

    $list = Get-WinUserLanguageList
    # Remove Kanmli's tip from every language (the ar-SA entry of the first release).
    foreach ($lang in @($list)) {
        foreach ($t in @($lang.InputMethodTips)) {
            if ($t -like "*$Clsid*") { [void]$lang.InputMethodTips.Remove($t) }
        }
    }
    # Drop a language Kanmli's install created and left empty (never one the user had).
    foreach ($lang in @($list)) {
        if ($lang.InputMethodTips.Count -eq 0 -and $lang.LanguageTag -eq "ar-SA") {
            [void]$list.Remove($lang)
        }
    }
    $ar = $list | Where-Object { $_.LanguageTag -eq $Lang } | Select-Object -First 1
    if (-not $ar) {
        # Only when the user has no ar-MA at all; their existing keyboards are never touched.
        $list.Add($Lang)
        $ar = $list | Where-Object { $_.LanguageTag -eq $Lang } | Select-Object -First 1
    }
    # Add only Kanmli's own tip; existing keyboards (Arabic 102 AZERTY, French AZERTY, ...) stay.
    if (-not ($ar.InputMethodTips -contains $Tip)) {
        [void]$ar.InputMethodTips.Add($Tip)
    }
    Set-WinUserLanguageList $list -Force

    $check = Get-WinUserLanguageList | Where-Object { $_.LanguageTag -eq $Lang }
    if (-not ($check.InputMethodTips -contains $Tip)) {
        throw "Windows did not accept the Kanmli keyboard in the language list."
    }
    if ($Letters) {
        $p = Start-Process (Join-Path $InstallDir "kanmli-hotkey.exe") -ArgumentList "--set-letters", $Letters -Wait -NoNewWindow -PassThru
        if ($p.ExitCode -ne 0) { throw "could not save the letters layout" }
    }

    $userDir = Join-Path $env:LOCALAPPDATA "Kanmli"
    New-Item -ItemType Directory -Force -Path $userDir | Out-Null
    foreach ($sid in @("S-1-15-2-1", "S-1-15-2-2")) {
        & icacls.exe $userDir /grant "*${sid}:(OI)(CI)(RX)" /T /Q | Out-Null
    }

    Write-Host ""
    Write-Host "=== Kanmli installed ===" -ForegroundColor Green
    Get-WinUserLanguageList | ForEach-Object { Write-Host ("  {0,-8} {1}" -f $_.LanguageTag, ($_.InputMethodTips -join ", ")) }
    Write-Host "Switch with Win+Space to 'Arabic (Morocco) · Kanmli', then type in Notepad."
    Write-Host "Apps that were already open load the new DLL after a restart."
    exit 0
} catch {
    Write-Host "INSTALL FAILED: $_" -ForegroundColor Red
    Write-Host "Log: $log"
    exit 1
} finally {
    Stop-Transcript | Out-Null
}
