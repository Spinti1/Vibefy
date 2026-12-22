# Windows PowerShell 5.1+; run from the fully extracted package.
[CmdletBinding()]
param([switch]$Restore, [string]$LauncherFolder)
$ErrorActionPreference = 'Stop'
$root = Join-Path $env:LOCALAPPDATA 'VIctoryBogdy'
if ($LauncherFolder) {
    $root = (Resolve-Path -LiteralPath $LauncherFolder).Path
    if ((Split-Path -Leaf $root) -eq 'mods') { $root = Split-Path -Parent $root }
}
if ((Split-Path -Leaf $root) -eq 'launcher' -and (Split-Path -Leaf (Split-Path -Parent $root)) -eq 'VIctoryBogdy') {
    $root = Split-Path -Parent $root
}
if ((Split-Path -Leaf $root) -eq 'VIctoryBogdy') {
    $launcher = Join-Path $root 'launcher'
    $config = Join-Path $launcher 'config.json'
    $libraries = @()
    $selected = ''
    if (Test-Path -LiteralPath $config -PathType Leaf) {
        if ((Get-Item -LiteralPath $config).Length -gt 2097152) { throw 'Bogdy config is too large.' }
        $settings = Get-Content -LiteralPath $config -Raw -Encoding UTF8 | ConvertFrom-Json
        $selected = ([string]$settings.selected).Trim()
        $custom = ([string]$settings.install_dir).Trim()
        if ($custom -match '^[a-z]:[\\/]') { $libraries += $custom }
    }
    $libraries += Join-Path $launcher 'versions'
    $found = @{}
    if ($selected -and ($selected -cnotmatch '^v[a-zA-Z0-9.-]{0,47}$' -or $selected.EndsWith('.'))) {
        throw 'Invalid version in the Bogdy launcher. Select the version folder manually.'
    }
    foreach ($library in $libraries) {
        if (!(Test-Path -LiteralPath $library -PathType Container)) { continue }
        $tags = if ($selected) { $selected } else { Get-ChildItem -LiteralPath $library -Directory | Select-Object -ExpandProperty Name }
        foreach ($tag in $tags) {
            if ($tag -cnotmatch '^v[a-zA-Z0-9.-]{0,47}$' -or $tag.EndsWith('.') -or $found.ContainsKey($tag)) { continue }
            $candidate = Join-Path $library $tag
            if (Test-Path -LiteralPath (Join-Path $candidate 'victory-amd.exe') -PathType Leaf) { $found[$tag] = $candidate }
        }
    }
    if ($found.Count -eq 1) {
        $root = @($found.Values)[0]
        Write-Host "VIctory AMD by Bogdy - $root"
    } elseif ($found.Count -gt 1 -or $selected -or ((Test-Path -LiteralPath $launcher) -and
        !(Test-Path -LiteralPath (Join-Path $root 'victory-amd.exe')) -and !(Test-Path -LiteralPath (Join-Path $root 'victory.exe')))) {
        throw 'Select an installed engine version in Bogdy or pass its folder with -LauncherFolder.'
    }
}
$mods = Join-Path $root 'mods'
$backup = Join-Path $root 'VibefyRadioBackup'
$original = Join-Path $backup 'vi_radio.original'
$target = Join-Path $mods 'vi_radio.asi'
$package = Join-Path $PSScriptRoot 'vi_radio.asi'
$known = '3D821B7E798A02C971B8798887CBE33C0ECEC3F03D0296A5DC7CF91CBC7A8104'
$previous = '02ECB83152CACA003F5532976B24EBE1FF3837A05EE274024F521A68B57A475A'
$oldRadio = Join-Path $backup 'vibefy-radio-0.1.0.original'
$fkeys = '572E9F11DA7451AF16723951380EAE99483B43896B01AB44F615A7FD2BD2582D'
$oldFkeys = Join-Path $backup 'vibefy-radio-0.2.0-fkeys.original'
function Assert-GameClosed {
    if (Get-Process -Name 'victory*','game_scarlett_master' -ErrorAction SilentlyContinue) {
        throw 'Close VIctory normally before changing the radio. No game restart is forced.'
    }
}
function Test-RegularPath([string]$Path) {
    if ((Test-Path -LiteralPath $Path) -and
        ((Get-Item -LiteralPath $Path -Force).Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw "Unexpected link at $Path"
    }
}
function Get-RadioHash([string]$Path) {
    (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash
}
function Install-RadioPlayer {
    $player = Join-Path $mods 'VibefyRadio'
    Test-RegularPath $player
    foreach ($name in @('VibefyRadio.exe','yt-dlp.exe')) {
        $from = Join-Path (Join-Path $PSScriptRoot 'VibefyRadio') $name
        $to = Join-Path $player $name
        Test-RegularPath $from
        Test-RegularPath $to
        $digest = (Get-Content -LiteralPath "$from.sha256" -Raw).Trim()
        if ($digest -notmatch '^[A-Fa-f0-9]{64}$' -or (Get-RadioHash $from) -ne $digest) { throw 'Radio player checksum mismatch.' }
        if ((Test-Path -LiteralPath $to) -and (Get-RadioHash $to) -ne $digest) { throw 'Different player found. Move the existing VibefyRadio subfolder outside mods first.' }
    }
    [void][IO.Directory]::CreateDirectory($player)
    foreach ($name in @('VibefyRadio.exe','yt-dlp.exe')) {
        $from = Join-Path (Join-Path $PSScriptRoot 'VibefyRadio') $name
        $to = Join-Path $player $name
        if (!(Test-Path -LiteralPath $to)) { [IO.File]::Copy($from,$to,$false) }
        if ((Get-RadioHash $from) -ne (Get-RadioHash $to)) { throw 'Radio player verification failed.' }
    }
}
Assert-GameClosed
$standard = ((Split-Path -Leaf $root) -eq 'VIctoryBogdy') -and (Test-Path -LiteralPath $root -PathType Container)
if (!$Restore -and !$standard -and !(Test-Path -LiteralPath (Join-Path $root 'victory-amd.exe') -PathType Leaf) -and
    !(Test-Path -LiteralPath (Join-Path $root 'victory.exe') -PathType Leaf)) {
    throw 'Use -LauncherFolder with VIctoryBogdy, its mods folder, or a supported VIctory launcher folder.'
}
foreach ($path in @($root,$mods,$backup,$original,$oldRadio,$oldFkeys,$target,$package)) { Test-RegularPath $path }
$expected = (Get-Content -LiteralPath (Join-Path $PSScriptRoot 'vi_radio.sha256') -Raw).Trim()
if ($expected -notmatch '^[A-Fa-f0-9]{64}$' -or (Get-RadioHash $package) -ne $expected) {
    throw 'Package checksum mismatch. Extract the entire release ZIP again.'
}
if (!$Restore -and !(Test-Path -LiteralPath $mods)) {
    [void][IO.Directory]::CreateDirectory($mods)
    Test-RegularPath $mods
}
$before = if (Test-Path -LiteralPath $target) { Get-RadioHash $target } else { '' }
if ($before -eq $fkeys -or ($Restore -and (Test-Path -LiteralPath $oldFkeys))) {
    $previous = $fkeys
    $oldRadio = $oldFkeys
}
$numberKeys = '5399C888890CC1B2C655B6DBF8F28096F77D85CF4C7B10BC4BB562BEFD5CB6ED'
$oldNumberKeys = Join-Path $backup 'vibefy-radio-0.2.0-numberkeys.original'
Test-RegularPath $oldNumberKeys
if ($before -eq $numberKeys -or ($Restore -and (Test-Path -LiteralPath $oldNumberKeys))) {
    $previous = $numberKeys
    $oldRadio = $oldNumberKeys
}
$v021 = 'ECA43573B9615E16D95E6F334D8A3906A38BB0022B0596D7D9E8721CDE88EAA3'
$backup021 = Join-Path $backup 'vibefy-radio-0.2.1.original'
Test-RegularPath $backup021
if ($before -eq $v021 -or ($Restore -and (Test-Path -LiteralPath $backup021))) {
    $previous = $v021
    $oldRadio = $backup021
}
$v022 = 'BA2C7B4D743A55DA0FDEFC03CD7A3AF7D61E1DFC23CA4290EA2E3E95B5D97F4E'
$backup022 = Join-Path $backup 'vibefy-radio-0.2.2.original'
Test-RegularPath $backup022
if ($before -eq $v022 -or ($Restore -and (Test-Path -LiteralPath $backup022))) {
    $previous = $v022
    $oldRadio = $backup022
}
$v030 = 'A2DD8301E2F7834F4F61B589BA9EDADCF76F4EA1481CC4C9129DC73EDA387D13'
$backup030 = Join-Path $backup 'vibefy-radio-0.3.0.original'
Test-RegularPath $backup030
if ($before -eq $v030 -or ($Restore -and (Test-Path -LiteralPath $backup030))) {
    $previous = $v030
    $oldRadio = $backup030
}
if ($Restore) {
    if (!(Test-Path -LiteralPath $original)) {
        $original = $oldRadio
        $known = $previous
    }
    if ($before -ne $expected -or (Get-RadioHash $original) -ne $known) {
        throw 'Cannot confirm the installed radio and its original backup.'
    }
    $source = $original
    $desired = $known
} else {
    if ($before -eq $expected) { Install-RadioPlayer; Write-Host 'Vibefy Radio is already installed.'; return }
    if ($before -eq $previous) {
        $original = $oldRadio
        $known = $previous
    }
    if ($before -and $before -ne $known) { throw 'Different vi_radio.asi found. It was left untouched.' }
    if ($before) {
        [void][IO.Directory]::CreateDirectory($backup)
        if (!(Test-Path -LiteralPath $original)) { [IO.File]::Copy($target,$original,$false) }
        if ((Get-RadioHash $original) -ne $known) { throw 'Backup verification failed.' }
    }
    Install-RadioPlayer
    $source = $package
    $desired = $expected
}
$temp = Join-Path $mods ('vibefy-' + [guid]::NewGuid().ToString('N') + '.tmp')
[IO.File]::Copy($source,$temp,$false)
try {
    if ((Get-RadioHash $temp) -ne $desired) { throw 'Staging failed.' }
    Assert-GameClosed
    if ($before) {
        if ((Get-RadioHash $target) -ne $before) { throw 'Existing radio changed.' }
        [IO.File]::Replace($temp,$target,[System.Management.Automation.Language.NullString]::Value)
    } else {
        [IO.File]::Move($temp,$target)
    }
} finally {
    if (Test-Path -LiteralPath $temp) { Remove-Item -LiteralPath $temp -Force }
}
if ((Get-RadioHash $target) -ne $desired) { throw 'Installation verification failed.' }
if ($Restore) { Write-Host 'Original radio restored.' }
else { Write-Host 'Vibefy Radio installed. Select Vibefy in the radio wheel. The standalone player starts automatically.' }
