# PlexAI uninstaller (Settings -> Apps -> PlexAI -> Uninstall runs this from the install folder).
# Removes what install.ps1 added. The download list and settings (%APPDATA%\PlexAI-Next) are
# removed only when the user says Yes; downloaded files are never touched. -Quiet keeps the data.
param([switch]$Quiet)
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms

$app = Join-Path $env:LOCALAPPDATA "Programs\PlexAI"
$exe = Join-Path $app "plexai.exe"
$data = Join-Path $env:APPDATA "PlexAI-Next"

if (-not $Quiet) {
  $go = [System.Windows.Forms.MessageBox]::Show("Uninstall PlexAI from this Windows user?", "PlexAI Uninstall", "OKCancel", "Question")
  if ($go -ne "OK") { exit 1 }
}

# Save and quit a running PlexAI.
if (Test-Path $exe) {
  Start-Process -FilePath $exe -ArgumentList "/exit" -WindowStyle Hidden -ErrorAction SilentlyContinue
  $deadline = (Get-Date).AddSeconds(15)
  while ((Get-Process plexai -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe }) -and (Get-Date) -lt $deadline) {
    Start-Sleep -Milliseconds 250
  }
}

# Browser integration off.
$hostExe = Join-Path $app "plexai-nmhost.exe"
if (Test-Path $hostExe) { Start-Process -FilePath $hostExe -ArgumentList "--unregister" -WindowStyle Hidden -Wait }

# Start with Windows, .torrent files and magnet links: only while they still point at this copy.
$run = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run"
$v = (Get-ItemProperty -Path $run -Name "PlexAI" -ErrorAction SilentlyContinue).PlexAI
if ($v -and $v.ToLower().Contains($exe.ToLower())) { Remove-ItemProperty -Path $run -Name "PlexAI" }
foreach ($cls in "HKCU:\Software\Classes\magnet", "HKCU:\Software\Classes\PlexAI.torrent") {
  $cmd = (Get-ItemProperty -Path "$cls\shell\open\command" -ErrorAction SilentlyContinue).'(default)'
  if ($cmd -and $cmd.ToLower().Contains($exe.ToLower())) { Remove-Item -Path $cls -Recurse -Force }
}
$torrent = "HKCU:\Software\Classes\.torrent"
if ((Get-ItemProperty -Path $torrent -ErrorAction SilentlyContinue).'(default)' -eq "PlexAI.torrent") {
  Remove-ItemProperty -Path $torrent -Name "(default)" -ErrorAction SilentlyContinue
}

# Shortcuts and the Apps entry.
foreach ($lnk in @((Join-Path ([Environment]::GetFolderPath("Programs")) "PlexAI.lnk"), (Join-Path ([Environment]::GetFolderPath("Desktop")) "PlexAI.lnk"))) {
  if (Test-Path $lnk) { Remove-Item -LiteralPath $lnk -Force }
}
Remove-Item -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\PlexAI" -Recurse -Force -ErrorAction SilentlyContinue
Remove-Item -Path "HKCU:\Software\PlexAI" -Recurse -Force -ErrorAction SilentlyContinue

# The list and settings: asked, default No.
$removeData = $false
if (-not $Quiet -and (Test-Path $data)) {
  $answer = [System.Windows.Forms.MessageBox]::Show(
    "Also delete your PlexAI download list and settings?`n`n$data`n`nYour downloaded files are not touched either way.",
    "PlexAI Uninstall", "YesNo", "Question", "Button2")
  $removeData = $answer -eq "Yes"
}
if ($removeData) { Remove-Item -LiteralPath $data -Recurse -Force -ErrorAction SilentlyContinue }

# The program folder (this script included: PowerShell has read it already).
Set-Location $env:TEMP
Remove-Item -LiteralPath $app -Recurse -Force -ErrorAction SilentlyContinue
if (Test-Path $app) {
  # A file still in use: removed by a short-lived cmd once this script has ended.
  Start-Process -FilePath cmd.exe -ArgumentList "/c timeout /t 3 /nobreak >nul & rd /s /q `"$app`"" -WindowStyle Hidden
}
if (-not $Quiet) { [void][System.Windows.Forms.MessageBox]::Show("PlexAI has been uninstalled.", "PlexAI Uninstall", "OK", "Information") }
exit 0
