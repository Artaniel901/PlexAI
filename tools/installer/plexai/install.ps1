# PlexAI setup (run by PlexAI-Setup.exe, an IExpress package, from its extraction folder).
# Installs for the current user only: no administrator rights, nothing outside the user's profile.
#   %LOCALAPPDATA%\Programs\PlexAI   the programs, the Chrome extension, licences, uninstaller
#   Start menu and desktop shortcuts, browser integration (plexai-nmhost --register)
#   Settings -> Apps entry (HKCU ...\Uninstall\PlexAI) whose Uninstall runs uninstall.ps1
param([switch]$Quiet)
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Windows.Forms

$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$app = Join-Path $env:LOCALAPPDATA "Programs\PlexAI"
$exe = Join-Path $app "plexai.exe"
$payload = Join-Path $here "payload.zip"
$version = (Get-Content (Join-Path $here "version.txt") -Raw).Trim()

function Say([string]$text, [string]$icon = "Information") {
  if (-not $Quiet) { [void][System.Windows.Forms.MessageBox]::Show($text, "PlexAI Setup", "OK", $icon) }
}

try {
  if (-not $Quiet) {
    $ok = [System.Windows.Forms.MessageBox]::Show(
      "Install PlexAI $version for this Windows user?`n`nFolder: $app`n`nBuilt on Mister Download Manager by Ahmed Nefzaoui (GPL-3.0).",
      "PlexAI Setup", "OKCancel", "Question")
    if ($ok -ne "OK") { exit 1 }
  }

  # A running PlexAI saves and quits first (the same /exit the Inno installer sends). Running
  # when the setup started (PlexAI's Update now runs it with /Q): started again afterwards.
  $wasRunning = [bool](Get-Process plexai -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe })
  if (Test-Path $exe) {
    Start-Process -FilePath $exe -ArgumentList "/exit" -WindowStyle Hidden -ErrorAction SilentlyContinue
    $deadline = (Get-Date).AddSeconds(15)
    while ((Get-Process plexai -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe }) -and (Get-Date) -lt $deadline) {
      Start-Sleep -Milliseconds 250
    }
  }

  New-Item -ItemType Directory -Force $app | Out-Null
  Expand-Archive -LiteralPath $payload -DestinationPath $app -Force
  Copy-Item (Join-Path $here "uninstall.ps1") $app -Force

  # Shortcuts.
  $shell = New-Object -ComObject WScript.Shell
  $programs = [Environment]::GetFolderPath("Programs")
  foreach ($lnk in @((Join-Path $programs "PlexAI.lnk"), (Join-Path ([Environment]::GetFolderPath("Desktop")) "PlexAI.lnk"))) {
    $s = $shell.CreateShortcut($lnk)
    $s.TargetPath = $exe
    $s.WorkingDirectory = $app
    $s.IconLocation = "$exe,0"
    $s.Description = "PlexAI download manager"
    $s.Save()
  }

  # Browser integration: the native messaging host for Chrome, Edge, Brave, Firefox (per user).
  $hostExe = Join-Path $app "plexai-nmhost.exe"
  if (Test-Path $hostExe) {
    Start-Process -FilePath $hostExe -ArgumentList "--register" -WindowStyle Hidden -Wait
  }

  # Settings -> Apps.
  $key = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\PlexAI"
  New-Item -Path $key -Force | Out-Null
  $sizeKb = [int]((Get-ChildItem $app -Recurse -File | Measure-Object Length -Sum).Sum / 1KB)
  $uninstall = "powershell.exe -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$app\uninstall.ps1`""
  $values = @{
    DisplayName = "PlexAI"; DisplayVersion = $version; Publisher = "Artaniel"
    DisplayIcon = "$exe,0"; InstallLocation = $app; UninstallString = $uninstall
    QuietUninstallString = "$uninstall -Quiet"; URLInfoAbout = "https://github.com/anefzaoui/misterdownloadmanager"
    Comments = "Built on Mister Download Manager by Ahmed Nefzaoui (GPL-3.0)"
  }
  foreach ($k in $values.Keys) { New-ItemProperty -Path $key -Name $k -Value $values[$k] -PropertyType String -Force | Out-Null }
  foreach ($k in "NoModify", "NoRepair") { New-ItemProperty -Path $key -Name $k -Value 1 -PropertyType DWord -Force | Out-Null }
  New-ItemProperty -Path $key -Name "EstimatedSize" -Value $sizeKb -PropertyType DWord -Force | Out-Null

  if ($Quiet -and $wasRunning) {
    # /updated: the new copy waits for the old one to finish closing (update.rs).
    Start-Process -FilePath $exe -ArgumentList "/updated" -WorkingDirectory $app
  }
  if (-not $Quiet) {
    Say "PlexAI $version is installed.`n`nChrome extension: open chrome://extensions, turn on Developer mode, Load unpacked, and pick:`n$app\extension\chromium`n(it keeps PlexAI's old extension ID)."
    Start-Process -FilePath $exe -WorkingDirectory $app
  }
  exit 0
} catch {
  Say "PlexAI could not be installed:`n`n$($_.Exception.Message)" "Error"
  exit 2
}
