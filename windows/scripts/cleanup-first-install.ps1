# cleanup-first-install.ps1 - undo the extra entries the v0.5.0 install added.
#
# The first release enabled the Kanmli TIP under ar-SA. Windows then created the Arabic (Saudi
# Arabia) language and pulled its default keyboard layouts into the session, which showed up as
# extra entries ("English (United States): US", "Arabic (Saudi Arabia): US").
#
#   powershell -File .\windows\scripts\cleanup-first-install.ps1            # list only
#   powershell -File .\windows\scripts\cleanup-first-install.ps1 -Apply     # apply
#
# What it removes (v0.5.0's additions only; the languages and keyboards you chose are untouched):
#   1. Kanmli's tip 0401:{...} from ar-SA (input.dll!InstallLayoutOrTip uninstall).
#   2. The ar-SA language itself - the install created it; it holds only Kanmli's tip.
#   3. HKCU\Keyboard Layout\Preload values the install pulled in (value names are positions:
#      delete only entries whose layout DATA is 00000401 / d0010401, then renumber).
#   4. The "English (United States): US" layout (HKL 04090409) loaded into the session: unloaded
#      with -RemoveUsPreload when en-US is not in the user's language list (a plain US layout is
#      also a common default, so it is listed for you to confirm).
# A sign-out (or restart) applies the Preload changes to the Win+Space list.
[CmdletBinding()]
param([switch]$Apply, [switch]$RemoveUsPreload)

$ErrorActionPreference = "Stop"
$Clsid = "{6B1E4C9A-3F2D-4E8B-9A71-2D5C8E7F0B31}"
$ProfileGuid = "{C4E9A72B-8D16-4F3C-B052-7A1E9D4C6F82}"
$LegacyTip = "0401:$Clsid$ProfileGuid"
$ILOT_UNINSTALL = 0x1

function InstallLayoutOrTip([string]$item, [uint32]$flags) {
    $sig = '[DllImport("input.dll")] public static extern int InstallLayoutOrTip(string pwstr, uint dwFlags);'
    $t = Add-Type -MemberDefinition $sig -Name Ilot -Namespace KMLI -PassThru
    $t::InstallLayoutOrTip($item, $flags) -ne 0
}

Write-Host "== Before"
Get-WinUserLanguageList | ForEach-Object { Write-Host ("  {0,-8} {1}" -f $_.LanguageTag, ($_.InputMethodTips -join ", ")) }
Get-ItemProperty "HKCU:\Keyboard Layout\Preload" -ErrorAction SilentlyContinue |
    Select-Object -Property * -ExcludeProperty PS* | Format-List | Out-String -Width 100 | Write-Host

if (-not $Apply) {
    Write-Host ""
    Write-Host "This was a DRY RUN. Re-run with -Apply to make the changes above-listed:"
    Write-Host "  1. uninstall tip $LegacyTip (ar-SA)"
    Write-Host "  2. remove the ar-SA language if it holds only that tip"
    Write-Host "  3. remove Preload 00000401 and d0010401"
    if ($RemoveUsPreload) { Write-Host "  4. unload the US layout (HKL 04090409) the install loaded" }
    exit 0
}

Write-Host "== Applying"
if (InstallLayoutOrTip $LegacyTip $ILOT_UNINSTALL) {
    Write-Host "  uninstalled tip $LegacyTip"
} else {
    Write-Host "  tip $LegacyTip was not enabled (nothing to do)"
}

$list = Get-WinUserLanguageList
$arSa = $list | Where-Object { $_.LanguageTag -eq "ar-SA" } | Select-Object -First 1
if ($arSa) {
    $others = @($arSa.InputMethodTips) | Where-Object { $_ -notlike "*$Clsid*" }
    if ($others.Count -eq 0) {
        [void]$list.Remove($arSa)
        Set-WinUserLanguageList $list -Force
        Write-Host "  removed the ar-SA language (it held only Kanmli's tip)"
    } else {
        Write-Host "  kept ar-SA: it holds other keyboards you chose: $($others -join ', ')"
    }
}

$preload = "HKCU:\Keyboard Layout\Preload"
# Preload values are named by position (1, 2, ...) with the layout id as their DATA. Delete only
# the values whose data is the ar-SA layouts the install pulled in.
$props = (Get-Item $preload).Property | Sort-Object { [int]$_ }
foreach ($p in $props) {
    $data = (Get-ItemProperty $preload).$p
    if ($data -in "00000401", "d0010401") {
        Remove-ItemProperty -Path $preload -Name $p
        Write-Host "  removed Preload $p (layout $data)"
    }
}
# Renumber the survivors so the order stays 1, 2, ... (never deleting a kept entry's data).
$remaining = (Get-Item $preload).Property | Sort-Object { [int]$_ }
$i = 1
foreach ($p in $remaining) {
    $data = (Get-ItemProperty $preload).$p
    if ([int]$p -ne $i) {
        New-Item -ItemType Directory -ErrorAction SilentlyContinue | Out-Null
        New-ItemProperty -Path $preload -Name "$i" -Value $data -PropertyType String -Force | Out-Null
        Remove-ItemProperty -Path $preload -Name $p
        Write-Host "  renumbered Preload $p -> $i (layout $data)"
    }
    $i++
}
# The extra "US" layout (HKL 04090409) the install loaded into the session: unload it, so the
# Win+Space list is clean right away instead of after a sign-out. Only unloaded when the user's
# chosen list does not contain a plain US layout for en-US.
if (-not $RemoveUsPreload) {
    Write-Host "  left the loaded US layout (04090409) in place: pass -RemoveUsPreload to unload it too"
} else {
    $sig = '[DllImport("user32.dll")] public static extern bool UnloadKeyboardLayout(IntPtr hkl);'
    $k = Add-Type -MemberDefinition $sig -Name KmliTidy -PassThru
    $n = $k::GetKeyboardLayoutList(0, [IntPtr[]]::new(0))
    $buf = [IntPtr[]]::new([Math]::Max($n, 1))
    [void]$k::GetKeyboardLayoutList($n, $buf)
    $chosen = (Get-ItemProperty "HKCU:\Control Panel\International\User Profile" -ErrorAction SilentlyContinue).Languages
    foreach ($v in $buf) {
        $hkl = $v.ToInt64()
        if (($hkl -band 0xFFFF) -eq 0x0409 -and (($hkl -shr 16) -band 0xFFFF) -eq 0x0409) {
            $kept = $chosen -contains "en-US"
            if ($kept) {
                Write-Host "  kept the loaded US layout (04090409): en-US is in your language list"
            } else {
                [void]$k::UnloadKeyboardLayout($v)
                Write-Host "  unloaded the US layout (04090409) the install loaded"
            }
        }
    }
}

Write-Host ""
Write-Host "== After"
Get-WinUserLanguageList | ForEach-Object { Write-Host ("  {0,-8} {1}" -f $_.LanguageTag, ($_.InputMethodTips -join ", ")) }
Get-ItemProperty $preload -ErrorAction SilentlyContinue | Select-Object -Property * -ExcludeProperty PS* | Format-List | Out-String -Width 100 | Write-Host
Write-Host "Sign out and back in (or restart) to see the Win+Space list without the extra entries."
