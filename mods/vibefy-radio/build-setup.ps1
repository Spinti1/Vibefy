$ErrorActionPreference='Stop'
$root=(Resolve-Path "$PSScriptRoot\../..").Path
$dist="$root/dist"
$player="$root/target/release/spotifast.exe"
$work="$root/target/radio411-setup"
[void][IO.Directory]::CreateDirectory($work)
Add-Type -AssemblyName System.IO.Compression.FileSystem
$archive=[IO.Compression.ZipFile]::OpenRead("$dist/Vibefy-Radio-0.4.10-Windows-x64.zip")
try{
    $helper="$work/yt-dlp.exe"
    [IO.Compression.ZipFileExtensions]::ExtractToFile($archive.GetEntry('VibefyRadio/yt-dlp.exe'),$helper,$true)
    if((Get-FileHash $helper).Hash -ne 'F5389D3698ECDE4EF06F4E6B1CE0294FE9AC1396228C8990B8D3416D6D177A7D'){throw 'Unexpected helper'}
}finally{$archive.Dispose()}
$setup="$dist/Vibefy-Radio-0.4.12-Setup.exe"
& "$env:windir/Microsoft.NET/Framework64/v4.0.30319/csc.exe" /nologo /target:winexe /platform:x64 /optimize+ /r:System.Web.Extensions.dll "/out:$setup" "/resource:$helper,file0" "/resource:$player,file1" "/resource:$PSScriptRoot\vi_radio.asi,file2" "/resource:$PSScriptRoot\known-versions.txt,known" "$PSScriptRoot\RadioSetup.cs"
if($LASTEXITCODE){throw 'Setup build failed'}
