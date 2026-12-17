# Windows PowerShell 5.1+; run from the fully extracted package.
[CmdletBinding()]
param([switch]$Restore, [string]$LauncherFolder)
$ErrorActionPreference = 'Stop'
$root = Join-Path $env:LOCALAPPDATA 'VIctoryBogdy'
if ($LauncherFolder) {
    $root = (Resolve-Path -LiteralPath $LauncherFolder).Path
    if ((Split-Path -Leaf $root) -eq 'mods') { $root = Split-Path -Parent $root }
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
    if ($before -eq $expected) { Write-Host 'Vibefy Radio is already installed.'; return }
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
else { Write-Host 'Vibefy Radio installed. Start a track on this PC and select Vibefy in the radio wheel.' }
