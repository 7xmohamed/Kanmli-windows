# dev-uninstall.ps1 - unregister the Kanmli keyboard, removing ONLY Kanmli's own ar-SA tip.
[CmdletBinding()]
param([switch]$Elevated)

$ErrorActionPreference = "Stop"
$Clsid = "{6B1E4C9A-3F2D-4E8B-9A71-2D5C8E7F0B31}"
$ProfileGuid = "{C4E9A72B-8D16-4F3C-B052-7A1E9D4C6F82}"
# Remove only Kanmli's own tip, from every language it was ever registered under
# (ar-MA today, ar-SA of the first release). Existing keyboards and languages stay.
$InstallDir = if ($env:ProgramW6432) { Join-Path $env:ProgramW6432 "Kanmli" } else { Join-Path $env:ProgramFiles "Kanmli" }

function Test-Admin {
    ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(
        [Security.Principal.WindowsBuiltInRole]::Administrator)
}

if (-not $Elevated) {
    if (Test-Admin) {
        & $PSCommandPath -Elevated
        exit $LASTEXITCODE
    }
    $argList = @("-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "`"$PSCommandPath`"", "-Elevated")
    $proc = Start-Process powershell.exe -ArgumentList $argList -Verb RunAs -Wait -PassThru
    exit $proc.ExitCode
}

# Remove Kanmli's tip from every language; keep every other tip and language untouched.
$list = Get-WinUserLanguageList
$removed = $false
foreach ($lang in @($list)) {
    foreach ($t in @($lang.InputMethodTips)) {
        if ($t -like "*$Clsid*") {
            [void]$lang.InputMethodTips.Remove($t)
            $removed = $true
        }
    }
}
# A language Kanmli's install created and left empty goes too (ar-SA); the user's own languages,
# even if empty, are kept.
foreach ($lang in @($list)) {
    if ($lang.InputMethodTips.Count -eq 0 -and $lang.LanguageTag -eq "ar-SA") {
        [void]$list.Remove($lang)
        $removed = $true
    }
}
if ($removed) { Set-WinUserLanguageList $list -Force }

foreach ($dll in @((Join-Path $InstallDir "x64\kanmli_tip.dll"), (Join-Path $InstallDir "x86\kanmli_tip.dll"))) {
    if (-not (Test-Path $dll)) { continue }
    $exe = if ($dll -like "*\x64\*") { Join-Path $env:SystemRoot "System32\regsvr32.exe" } else { Join-Path $env:SystemRoot "SysWOW64\regsvr32.exe" }
    if (Test-Path $exe) {
        $p = Start-Process $exe -ArgumentList "/s", "/u", "`"$dll`"" -Wait -NoNewWindow -PassThru
        if ($p.ExitCode -ne 0) { Write-Host "regsvr32 /u failed for $dll (exit $($p.ExitCode))" -ForegroundColor Yellow }
    }
}
Write-Host "Kanmli removed. Your learned words in %LOCALAPPDATA%\Kanmli were kept."
