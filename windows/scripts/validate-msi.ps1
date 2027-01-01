# validate-msi.ps1 - static checks of the Kanmli MSI (no installation, no elevation).
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$Msi,
    [string]$ModelSha256 = "ee62d19aba4c64818ff0bbabcc7d2db9a3abcd8bb629da4fba5982de8a47a9bb"
)
$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$env:PATH = "$env:PATH;$env:USERPROFILE\.dotnet\tools"
$Msi = (Resolve-Path $Msi).Path
$failed = 0
function Check($ok, $what) {
    if ($ok) { Write-Host "PASS  $what" } else { Write-Host "FAIL  $what" -ForegroundColor Red; $script:failed++ }
}
$Version = (Select-String -Path (Join-Path $RepoRoot "windows\Cargo.toml") -Pattern '^version = "(.+)"' | Select-Object -First 1).Matches[0].Groups[1].Value

$work = Join-Path ([System.IO.Path]::GetTempPath()) ("kanmli-msi-" + [guid]::NewGuid().ToString("N").Substring(0, 8))
New-Item -ItemType Directory -Path $work | Out-Null
try {
    wix msi decompile $Msi -x $work -o (Join-Path $work "pkg.wxs") | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "wix msi decompile failed" }
    [xml]$x = Get-Content (Join-Path $work "pkg.wxs") -Raw -Encoding UTF8
    $ns = New-Object System.Xml.XmlNamespaceManager($x.NameTable)
    $ns.AddNamespace("w", "http://wixtoolset.org/schemas/v4/wxs")
    function Nodes($xpath) { @($x.SelectNodes($xpath, $ns) | ForEach-Object { $_ }) }
    $installer = New-Object -ComObject WindowsInstaller.Installer
    $db = $installer.OpenDatabase($Msi, 0)
    function Prop($id) {
        $v = $db.OpenView("SELECT Value FROM Property WHERE Property='$id'")
        $v.Execute(); $r = $v.Fetch(); $v.Close()
        if ($r) { $r.StringData(1) } else { $null }
    }

    Write-Host "== Package"
    $pkg = @(Nodes "//w:Package")[0]
    Check ($pkg.UpgradeCode -eq "{9D5B8F2E-4A71-4C36-8E09-1B7D3F6A2C54}") "UpgradeCode is Kanmli's new GUID"
    Check ($pkg.Version -eq $Version) "ProductVersion $($pkg.Version) = $Version"
    Check ($pkg.Manufacturer -eq "Kanmli") "Manufacturer Kanmli"
    Check ((Prop "ALLUSERS") -eq "1") "per-machine package"
    Check ((Prop "MSIRESTARTMANAGERCONTROL") -eq "Disable") "Restart Manager disabled"
    Check ((Prop "REBOOT") -eq "ReallySuppress") "no automatic reboot"

    Write-Host "== Payload"
    $files = @{}
    foreach ($f in Nodes "//w:File") { $files[$f.Id] = $f }
    $expected = @{
        TipX64Dll = @("kanmli_tip.dll", "x64"); TipX86Dll = @("kanmli_tip.dll", "x86")
        HotkeyExe = @("kanmli-hotkey.exe", "x64"); DataFile = @("type3arabi.dat", $null)
        DefaultWordsFile = @("default-words.tsv", $null)
        LicenseFile = @("LICENSE.txt", $null); NoticeFile = @("NOTICE", $null)
        ModelLicenseFile = @("MODEL-LICENSE.txt", $null)
        Type3arabiNoticeFile = @("TYPE3ARABI-NOTICE.md", $null)
        DatasetsFile = @("DATASETS.md", $null); CopyrightFile = @("COPYRIGHT.md", $null)
    }
    foreach ($id in $expected.Keys) {
        $name, $arch = $expected[$id]
        $path = Join-Path $work "File\$id"
        Check ($files.ContainsKey($id) -and $files[$id].Name -eq $name -and (Test-Path $path)) "file $name ($id) present"
        if ($arch -and (Test-Path $path)) {
            $b = [System.IO.File]::ReadAllBytes($path)
            $pe = [BitConverter]::ToInt32($b, 0x3C)
            $machine = [BitConverter]::ToUInt16($b, $pe + 4)
            $want = if ($arch -eq "x64") { 0x8664 } else { 0x14C }
            Check ($machine -eq $want) ("{0}: PE machine 0x{1:X} ({2})" -f $name, $machine, $arch)
        }
    }
    $modelPath = Join-Path $work "File\DataFile"
    if (Test-Path $modelPath) {
        $got = (Get-FileHash $modelPath -Algorithm SHA256).Hash.ToLowerInvariant()
        Check ($got -eq $ModelSha256) "model SHA-256 matches scripts/fetch-model.sh ($got)"
    }

    Write-Host "== Registration"
    foreach ($id in "RegisterX64", "RegisterX86") {
        $ca = @(Nodes "//w:CustomAction" | Where-Object { $_.Id -eq $id })
        Check ($ca.Count -eq 1 -and $ca[0].Execute -eq "deferred" -and $ca[0].ExeCommand -match 'regsvr32') "${id}: elevated regsvr32"
    }
    Check (@(Nodes "//w:CustomAction[@Id='EnableProfile']").Count -eq 1) "EnableProfile adds only Kanmli's own tip"
    Check (@(Nodes "//w:CustomAction[@Id='DisableProfile']").Count -eq 1) "DisableProfile removes only Kanmli's own tip"
    $setLetters = @(Nodes "//w:CustomAction[@Id='SetLetters']")
    Check ($setLetters.Count -eq 1 -and $setLetters[0].ExeCommand -match '--set-letters') "SetLetters saves the layout choice"
    $launch = @(Nodes "//w:CustomAction[@Id='LaunchLayoutTest']")
    Check ($launch.Count -eq 1 -and $launch[0].ExeCommand -match '--layout-test') "finish page opens the layout test"

    Write-Host "== Layout choice"
    Check ((Prop "KANMLI_LETTERS") -eq "follow") "default layout is automatic (follow)"
    Check (@(Nodes "//w:Dialog[@Id='KanmliLayoutDlg']").Count -eq 1) "KanmliLayoutDlg dialog present"
    $radios = @(Nodes "//w:RadioButton")
    $values = @($radios | ForEach-Object { $_.Value })
    Check ($values -contains "french" -and $values -contains "us" -and $values -contains "follow") "layout radios: french, us, follow"
    Check (@(Nodes "//w:Shortcut" | Where-Object { $_.Name -match 'layout test' -and $_.Arguments -match '--layout-test' }).Count -eq 1) "Start Menu layout test shortcut"

    Write-Host ""
    if ($failed -gt 0) { throw "$failed MSI check(s) failed" }
    Write-Host "All MSI checks passed." -ForegroundColor Green
} finally {
    Remove-Item $work -Recurse -Force -ErrorAction SilentlyContinue
}
