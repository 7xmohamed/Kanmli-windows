# fetch-model.ps1 - download the pinned Type3arabi language model and verify its SHA-256.
# Same URL and SHA-256 as scripts/fetch-model.sh. Nothing in the installed keyboard uses the network.
[CmdletBinding()]
param([string]$From, [string]$Out = "target\type3arabi.dat")

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$Url = "https://github.com/marouane53/Kanmli/releases/download/model-2026120301/type3arabi.dat"
$Sha = "ee62d19aba4c64818ff0bbabcc7d2db9a3abcd8bb629da4fba5982de8a47a9bb"
$dest = if ([System.IO.Path]::IsPathRooted($Out)) { $Out } else { Join-Path $RepoRoot $Out }
New-Item -ItemType Directory -Force -Path (Split-Path $dest) | Out-Null

if ($From) {
    Copy-Item $From $dest -Force
} elseif ((Test-Path $dest) -and ((Get-FileHash $dest -Algorithm SHA256).Hash.ToLowerInvariant() -eq $Sha)) {
    Write-Host "Model already present and verified: $dest"
    exit 0
} else {
    Write-Host "Downloading $Url"
    $ProgressPreference = "SilentlyContinue"
    Invoke-WebRequest -Uri $Url -OutFile $dest -UseBasicParsing
}

$got = (Get-FileHash $dest -Algorithm SHA256).Hash.ToLowerInvariant()
if ($got -ne $Sha) {
    Remove-Item $dest -Force
    throw "Model SHA-256 mismatch (got $got, expected $Sha)"
}
Write-Host "Model OK: $dest ($got)"
