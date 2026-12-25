# dev-reset-learning.ps1 - erase the learned choices of the signed-in user (keeps the base and the
# default word list, which are part of the install). Asks for confirmation.
[CmdletBinding()]
param([switch]$Force)

$ErrorActionPreference = "Stop"
$dir = Join-Path $env:LOCALAPPDATA "Kanmli\user"
if (-not (Test-Path $dir)) {
    Write-Host "Nothing to reset: $dir does not exist yet."
    exit 0
}
if (-not $Force) {
    $answer = Read-Host "Erase everything Kanmli learned in $dir? (y/N)"
    if ($answer -notmatch '^[Yy]') { Write-Host "Kept."; exit 0 }
}
Remove-Item $dir -Recurse -Force
Write-Host "Learned choices erased."
