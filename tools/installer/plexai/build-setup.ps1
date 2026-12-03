# Builds target\dist\PlexAI-<version>-setup.exe with Windows' own IExpress (no Inno Setup needed).
#   powershell -ExecutionPolicy Bypass -File tools\installer\plexai\build-setup.ps1 [-NoBuild]
# The package holds payload.zip (programs, extension, licences, source note), install.ps1,
# uninstall.ps1 and version.txt; IExpress extracts them to a temp folder and runs install.ps1.
param([switch]$NoBuild, [string]$Bin = "", [string]$Dist = "")
$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Join-Path $PSScriptRoot "..\..\..")).Path
$bin = if ($Bin) { $Bin } else { Join-Path $root "target\release" }
$dist = if ($Dist) { $Dist } else { Join-Path $root "target\dist" }
$stage = Join-Path $dist "plexai-setup-stage"
$cargo = Get-Content (Join-Path $root "Cargo.toml") -Raw
$version = [regex]::Match($cargo, '(?m)^version\s*=\s*"([^"]+)"').Groups[1].Value

if (-not $NoBuild) {
  & cargo build --release -p mdm-app -p mdm-nmhost -p mdm-cli -p mdm-mcp
  if ($LASTEXITCODE) { throw "cargo build failed" }
}

# The extension, as the Chromium "Load unpacked" folder.
$ext = Join-Path $root "target\extension\chromium"
& (Join-Path $root "tools\extension\pack.ps1") | Out-Null
if (-not (Test-Path (Join-Path $ext "manifest.json"))) { throw "extension not packed: $ext" }

if (Test-Path $stage) { Remove-Item -LiteralPath $stage -Recurse -Force }
$files = Join-Path $stage "files"
New-Item -ItemType Directory -Force $files | Out-Null
foreach ($e in "plexai.exe", "plexai-nmhost.exe", "plexai-cli.exe", "plexai-mcp.exe") {
  Copy-Item (Join-Path $bin $e) $files
}
Copy-Item $ext (Join-Path $files "extension\chromium") -Recurse
Copy-Item (Join-Path $root "LICENSE") (Join-Path $files "LICENSE.txt")
Copy-Item (Join-Path $root "ATTRIBUTION.md") (Join-Path $files "ATTRIBUTION.txt")
Copy-Item (Join-Path $root "PLEXAI.md") (Join-Path $files "PLEXAI.txt")

$pkg = Join-Path $stage "pkg"
New-Item -ItemType Directory -Force $pkg | Out-Null
Compress-Archive -Path (Join-Path $files "*") -DestinationPath (Join-Path $pkg "payload.zip") -CompressionLevel Optimal
Copy-Item (Join-Path $PSScriptRoot "install.ps1") $pkg
Copy-Item (Join-Path $PSScriptRoot "uninstall.ps1") $pkg
Set-Content -Path (Join-Path $pkg "version.txt") -Value $version -Encoding ascii

New-Item -ItemType Directory -Force $dist | Out-Null
# The name PlexAI's updater looks for in a release (crates/tools/src/update.rs, assets()).
$target = Join-Path $dist "PlexAI-$version-setup.exe"
$sed = Join-Path $stage "plexai.sed"
$names = "payload.zip", "install.ps1", "uninstall.ps1", "version.txt"
$fileLines = for ($i = 0; $i -lt $names.Count; $i++) { "FILE$i=`"$($names[$i])`"" }
$srcLines = for ($i = 0; $i -lt $names.Count; $i++) { "%FILE$i%=" }
@"
[Version]
Class=IEXPRESS
SEDVersion=3
[Options]
PackagePurpose=InstallApp
ShowInstallProgramWindow=1
HideExtractAnimation=0
UseLongFileName=1
InsideCompressed=0
CAB_FixedSize=0
CAB_ResvCodeSigning=0
RebootMode=N
InstallPrompt=%InstallPrompt%
DisplayLicense=%DisplayLicense%
FinishMessage=%FinishMessage%
TargetName=%TargetName%
FriendlyName=%FriendlyName%
AppLaunched=%AppLaunched%
PostInstallCmd=%PostInstallCmd%
AdminQuietInstCmd=%AdminQuietInstCmd%
UserQuietInstCmd=%UserQuietInstCmd%
SourceFiles=SourceFiles
[Strings]
InstallPrompt=
DisplayLicense=
FinishMessage=
TargetName=$target
FriendlyName=PlexAI $version Setup
AppLaunched=powershell.exe -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File install.ps1
PostInstallCmd=<None>
AdminQuietInstCmd=powershell.exe -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File install.ps1 -Quiet
UserQuietInstCmd=powershell.exe -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File install.ps1 -Quiet
$($fileLines -join "`r`n")
[SourceFiles]
SourceFiles0=$pkg\
[SourceFiles0]
$($srcLines -join "`r`n")
"@ | Set-Content -Path $sed -Encoding ascii

if (Test-Path $target) { Remove-Item -LiteralPath $target -Force }
$p = Start-Process -FilePath "$env:WINDIR\System32\iexpress.exe" -ArgumentList "/N", "/Q", $sed -Wait -PassThru
if (-not (Test-Path $target)) { throw "IExpress did not write $target (exit $($p.ExitCode))" }
$hash = (Get-FileHash $target -Algorithm SHA256).Hash
"$hash  $(Split-Path -Leaf $target)" | Set-Content -Path (Join-Path $dist "PlexAI-$version-setup.sha256.txt") -Encoding ascii
Get-Item $target | Select-Object FullName, Length
