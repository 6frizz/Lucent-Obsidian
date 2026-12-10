# The published update, end to end: Lucent 2.1.3 (the last one that updates on its own) must become Lucent Obsidian by
# itself, from the real feed. For a throw-away machine only (CI).
$ErrorActionPreference = "Stop"
if (-not $env:CI) { throw "throw-away machines only" }
Invoke-WebRequest "https://github.com/Ayoub-Yone/Lucent/releases/download/v2.1.3/Lucent_2.1.3_x64-setup.exe" -OutFile old.exe -UseBasicParsing
Start-Process .\old.exe "/S" -Wait
Start-Process "$env:LOCALAPPDATA\Lucent\lucent.exe"
$new = "$env:LOCALAPPDATA\Lucent Obsidian\lucent-obsidian.exe"
for ($i = 0; $i -lt 180 -and -not (Get-Process lucent-obsidian -ErrorAction SilentlyContinue | Where-Object Path -eq $new); $i++) { Start-Sleep 1 }
Write-Host "after $i s"
Start-Sleep 10
Get-Content "$env:APPDATA\lucent\exit.log" -ErrorAction SilentlyContinue
Get-Process lucent* | Format-Table Id, Path | Out-String | Write-Host
if (-not (Get-Process lucent-obsidian -ErrorAction SilentlyContinue)) { throw "Lucent Obsidian does not run" }
if (Get-Process lucent -ErrorAction SilentlyContinue) { throw "the old Lucent still runs" }
if (Test-Path "$env:LOCALAPPDATA\Lucent\lucent.exe") { throw "the old Lucent is still installed" }
Write-Host "ok: Lucent 2.1.3 became Lucent Obsidian $((Get-Item $new).VersionInfo.ProductVersion)"
