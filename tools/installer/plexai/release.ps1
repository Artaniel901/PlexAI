# Makes a PlexAI release that installed copies update themselves from:
#   powershell -ExecutionPolicy Bypass -File tools\installer\plexai\release.ps1 -Version 0.5.3
#
#   1. sets the version (Cargo.toml's workspace version) when -Version is given
#   2. builds the programs and the setup (build-setup.ps1): PlexAI-<version>-setup.exe
#   3. writes SHA256SUMS.txt for it and signs that list with PlexAI's release key
#      (gpg, the key in $KeyHome; fingerprint A6B29892100F2ACBC3CC6D9320411350CE77EE75)
#   4. checks the signature, and leaves everything to upload in target\dist\release-v<version>
#
# Then on GitHub, Artaniel901/PlexAI -> Releases -> Draft a new release:
#   tag v<version>, and attach the three files: PlexAI-<version>-setup.exe, SHA256SUMS.txt,
#   SHA256SUMS.txt.sig. Publish. Installed copies of PlexAI see it within a day (or at once with
#   Help -> Check for updates), download the setup, check it against the signed list, and
#   install it silently.
#
# The private key never leaves $KeyHome: never upload or commit that folder. Lose it and installed
# copies can't take updates (they only trust this key): back it up somewhere safe and offline.
param(
  [string]$Version = "",
  [string]$KeyHome = "D:\reverse-engineering\keys\plexai-gnupg",
  [string]$Fingerprint = "A6B29892100F2ACBC3CC6D9320411350CE77EE75",
  [switch]$NoBuild
)
$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Join-Path $PSScriptRoot "..\..\..")).Path
$cargoToml = Join-Path $root "Cargo.toml"

if ($Version) {
  if ($Version -notmatch '^\d+\.\d+\.\d+(-[0-9A-Za-z.]+)?$') { throw "version must look like 1.2.3" }
  # Cargo.toml is UTF-8 without a BOM: Windows PowerShell would read it in the ANSI code page.
  $text = Get-Content $cargoToml -Raw -Encoding UTF8
  $new = [regex]::Replace($text, '(?m)^version\s*=\s*"[^"]+"', "version = `"$Version`"", 1)
  [IO.File]::WriteAllText($cargoToml, $new)
}
$version = [regex]::Match((Get-Content $cargoToml -Raw -Encoding UTF8), '(?m)^version\s*=\s*"([^"]+)"').Groups[1].Value
"PlexAI $version"

$gpg = (Get-Command gpg -ErrorAction SilentlyContinue).Source
if (-not $gpg) { $gpg = "C:\Program Files\Git\usr\bin\gpg.exe" }
if (-not (Test-Path $gpg)) { throw "gpg not found (it comes with Git for Windows)" }
if (-not (Test-Path $KeyHome)) { throw "the release key's folder $KeyHome is missing" }

$buildArgs = @()
if ($NoBuild) { $buildArgs += "-NoBuild" }
& powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot "build-setup.ps1") @buildArgs
if ($LASTEXITCODE) { throw "build-setup failed" }

$dist = Join-Path $root "target\dist"
$setupName = "PlexAI-$version-setup.exe"
$setup = Join-Path $dist $setupName
if (-not (Test-Path $setup)) { throw "no $setupName" }
$out = Join-Path $dist "release-v$version"
if (Test-Path $out) { Remove-Item -LiteralPath $out -Recurse -Force }
New-Item -ItemType Directory -Force $out | Out-Null
Copy-Item $setup $out

# The list the updater checks every file against: "<sha256>  <name>", LF line ends, ASCII.
$hash = (Get-FileHash (Join-Path $out $setupName) -Algorithm SHA256).Hash.ToLower()
$sums = Join-Path $out "SHA256SUMS.txt"
[IO.File]::WriteAllText($sums, "$hash  $setupName`n", [Text.Encoding]::ASCII)

# Git for Windows' gpg is an MSYS program: it reads a Windows path in GNUPGHOME as a relative
# one, so the key folder goes to --homedir as /d/... .
$homeDir = (Resolve-Path $KeyHome).Path
if ($homeDir -match '^([A-Za-z]):\\(.*)$') { $homeDir = "/" + $Matches[1].ToLower() + "/" + ($Matches[2] -replace '\\', '/') }
& $gpg --homedir $homeDir --batch --yes --pinentry-mode loopback --passphrase "" --detach-sign --local-user $Fingerprint --output "$sums.sig" $sums
if ($LASTEXITCODE) { throw "signing SHA256SUMS.txt failed" }
# gpg reports a good signature on stderr, which Windows PowerShell turns into an error under "Stop".
$ErrorActionPreference = "Continue"
& $gpg --homedir $homeDir --batch --verify "$sums.sig" $sums 2>&1 | Out-Null
$verified = $LASTEXITCODE
$ErrorActionPreference = "Stop"
if ($verified) { throw "the signature of SHA256SUMS.txt doesn't verify" }

@"
PlexAI $version

Upload these three files to a new release tagged v$version on https://github.com/Artaniel901/PlexAI/releases/new :
  $setupName
  SHA256SUMS.txt
  SHA256SUMS.txt.sig
The release's description is what PlexAI shows in its update window.
"@ | Set-Content -Path (Join-Path $out "UPLOAD.txt") -Encoding utf8
Get-ChildItem $out | Select-Object Name, Length
