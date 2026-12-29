param([string]$PlayerPath,[string]$HelperPath,[string]$OutputPath)
$ErrorActionPreference='Stop'
$root=(Resolve-Path "$PSScriptRoot\../..").Path
$dist="$root/dist"
$player="$root/target/release/spotifast.exe"
if($PlayerPath){$player=(Resolve-Path -LiteralPath $PlayerPath).Path}
if($OutputPath){$dist=(Resolve-Path -LiteralPath $OutputPath).Path}
$work="$root/target/radio413-setup"
[void][IO.Directory]::CreateDirectory($work)
Add-Type -AssemblyName System.IO.Compression.FileSystem
if($HelperPath){
    $helper=(Resolve-Path -LiteralPath $HelperPath).Path
}else{
$archive=[IO.Compression.ZipFile]::OpenRead("$root/dist/Vibefy-Radio-0.4.10-Windows-x64.zip")
try{
    $helper="$work/yt-dlp.exe"
    [IO.Compression.ZipFileExtensions]::ExtractToFile($archive.GetEntry('VibefyRadio/yt-dlp.exe'),$helper,$true)
}finally{$archive.Dispose()}
}
if((Get-FileHash $helper).Hash -ne 'F5389D3698ECDE4EF06F4E6B1CE0294FE9AC1396228C8990B8D3416D6D177A7D'){throw 'Unexpected helper'}

$known=Get-Content -LiteralPath "$PSScriptRoot/known-versions.txt"
foreach($pair in @(@('1',$player),@('2',"$PSScriptRoot/vi_radio.asi"))){
    $digest=(Get-FileHash -LiteralPath $pair[1]).Hash
    if($known -notcontains ($pair[0]+' '+$digest)){throw 'Unregistered radio component'}
}
foreach($station in @("Vibefy_gta_6_radio","JuiceWrld_Vault_gta_6_radio")){
$setup="$dist/$station-0.4.14-Setup.exe"
$symbol=if($station -eq "Vibefy_gta_6_radio"){"MAIN"}else{"CUTS"}
& "$env:windir/Microsoft.NET/Framework64/v4.0.30319/csc.exe" /nologo "/define:$symbol" /target:winexe /platform:x64 /optimize+ /r:System.Web.Extensions.dll "/out:$setup" "/resource:$helper,file0" "/resource:$player,file1" "/resource:$PSScriptRoot\vi_radio.asi,file2" "/resource:$PSScriptRoot\known-versions.txt,known" "/resource:$PSScriptRoot\LICENSE-vi_radio.txt,LICENSE-vi_radio.txt" "/resource:$root\LICENSE,LICENSE" "/resource:$root\CREDITS.md,CREDITS.md" "/resource:$root\THIRD_PARTY_LICENSES.txt,THIRD_PARTY_LICENSES.txt" "$PSScriptRoot\RadioSetup.cs"
if($LASTEXITCODE){throw 'Setup build failed'}
}
