# P8-17 — Aggiornamento di Plutonio sul PC alla versione 0.8.0 con altri programmi, raccolte e automazioni (Fase 8, tappa 8.7).
# Richiede il consenso scritto di Valerio all'aggiornamento.
# Uso, dalla radice del repository, dopo build_windows.ps1:
#   powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\p8_17_windows.ps1
# Che cosa fa:
#  1. legge in sola lettura lo stato dei dati di Valerio;
#  2. installa sopra la nuova versione (per utente, silenziosa) e avvia l'app una volta: i dati passano allo schema 8
#     (tabelle di skill, raccolte e automazioni) con un backup automatico prima;
#  3. controlla che componenti, progetti e registro siano rimasti, che Claude Code sia dove l'app lo cerca e che la
#     libreria onnxruntime.dll installata sia quella ufficiale (impronta fissata).
# Non disinstalla nulla, non cancella dati, non chiama Claude Code, non installa nulla in Claude Code, non usa l'abbonamento
# e non scarica il modello (quello si scarica dall'app, con la tua conferma).
$ErrorActionPreference = 'Continue'
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$app = Join-Path $root 'app'
$out = Join-Path $root '.tmp\p8-17'
New-Item -ItemType Directory -Force -Path $out | Out-Null
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
$dataDir = Join-Path $env:LOCALAPPDATA 'dev.plutonio.app\data'
$report = [ordered]@{ started_at = (Get-Date).ToUniversalTime().ToString('o'); commit = (git -C $root rev-parse HEAD); data_dir = $dataDir; checks = @() }
$script:failed = 0

function Check($name, $ok, $detail = '') {
    $script:report.checks += [ordered]@{ name = $name; ok = [bool]$ok; detail = "$detail" }
    if (-not $ok) { $script:failed++ }
    Write-Host ("{0}  {1}  {2}" -f $(if ($ok) { 'PASS' } else { 'FAIL' }), $name, $detail)
}
function Finish {
    $script:report.ok = ($script:failed -eq 0)
    $script:report.finished_at = (Get-Date).ToUniversalTime().ToString('o')
    $json = Join-Path $out 'report.json'
    $script:report | ConvertTo-Json -Depth 8 | Set-Content -Path $json -Encoding UTF8
    Write-Host ""; Get-Content $json
    if ($script:failed -eq 0) { exit 0 } else { exit 1 }
}
function UninstallEntry {
    Get-ChildItem 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall' -ErrorAction SilentlyContinue |
        ForEach-Object { Get-ItemProperty $_.PSPath } | Where-Object { $_.DisplayName -eq 'Plutonio' } | Select-Object -First 1
}
function InstalledExe($entry) {
    $dir = "$($entry.InstallLocation)".Trim('"')
    if (-not $dir) { $dir = Split-Path -Parent ("$($entry.UninstallString)".Trim('"')) }
    $exe = Get-ChildItem $dir -Filter '*.exe' -ErrorAction SilentlyContinue | Where-Object { $_.Name -notmatch 'uninstall' } | Select-Object -First 1
    return @{ dir = $dir; exe = $exe }
}
function RunApp($exePath, $seconds) {
    $p = Start-Process -FilePath $exePath -PassThru
    $sw = [Diagnostics.Stopwatch]::StartNew(); $window = $false
    while ($sw.ElapsedMilliseconds -lt 15000) { $p.Refresh(); if ($p.HasExited) { break }; if ($p.MainWindowHandle -ne 0) { $window = $true; break }; Start-Sleep -Milliseconds 50 }
    Start-Sleep -Seconds $seconds
    $p.Refresh(); $alive = -not $p.HasExited
    if ($alive) { [void]$p.CloseMainWindow(); if (-not $p.WaitForExit(8000)) { Stop-Process -Id $p.Id -Force } }
    Start-Sleep -Milliseconds 800
    return ($window -and $alive)
}
function Inspect {
    Push-Location $app
    $text = (cargo run -q --locked --release -p plutonio-core --example t19 -- inspect $dataDir 2>$null | Select-Object -Last 1)
    Pop-Location
    try { return ($text | ConvertFrom-Json) } catch { return $null }
}

# 0. Prerequisiti.
$installer = Get-ChildItem (Join-Path $app 'target\release\bundle\nsis') -Filter '*_0.8.0_*-setup.exe' -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $installer) { Check 'installer 0.8.0 presente' $false 'eseguire prima build_windows.ps1'; Finish }
$report.installer = [ordered]@{ file = $installer.Name; megabytes = [math]::Round($installer.Length / 1MB, 2); sha256 = (Get-FileHash $installer.FullName -Algorithm SHA256).Hash.ToLower() }
Check 'installer 0.8.0 presente' $true "$($installer.Name), $($report.installer.megabytes) MB"
if (@(Get-Process -Name 'plutonio-desktop' -ErrorAction SilentlyContinue).Count -gt 0) { Check 'Plutonio chiuso prima dell''aggiornamento' $false 'chiudere Plutonio e rilanciare'; Finish }
Check 'Plutonio chiuso prima dell''aggiornamento' $true

# 1. Stato dei dati prima, in sola lettura.
$before = Inspect
Check 'dati attuali integri prima dell''aggiornamento' ($before -and $before.integrity -eq 'ok' -and $before.audit_intact) "schema $($before.schema_version), $($before.components) componenti, $($before.projects) progetti, $($before.backups) backup"
if (-not $before) { Finish }
$report.before = $before

# 2. Aggiornamento: installazione sopra, poi un avvio (passaggio allo schema 8).
$p = Start-Process -FilePath $installer.FullName -ArgumentList '/S' -PassThru -Wait
Check 'installazione silenziosa sopra la versione esistente' ($p.ExitCode -eq 0) "codice $($p.ExitCode)"
$entry = UninstallEntry
Check 'tra le app installate compare Plutonio 0.8.0' ($entry -and $entry.DisplayVersion -eq '0.8.0') "$($entry.DisplayName) $($entry.DisplayVersion)"
$inst = InstalledExe $entry
Check 'avvio della nuova versione: finestra aperta' (RunApp $inst.exe.FullName 5) "$($inst.exe.FullName)"

# 3. Stato dopo.
$after = Inspect
$report.after = $after
Check 'dati passati allo schema 8' ($after -and $after.schema_version -eq 8) "schema $($after.schema_version)"
Check 'componenti e progetti conservati' ($after -and $after.components -eq $before.components -and $after.projects -eq $before.projects) "$($after.components) componenti, $($after.projects) progetti"
Check 'registro attività integro' ($after -and $after.audit_intact) "$($after.audit_events) eventi"
Check 'backup automatico fatto prima del passaggio di schema' ($after -and $after.backups -gt $before.backups) "$($before.backups) -> $($after.backups)"
$claude = Get-Command claude.exe -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $claude) { $local = Join-Path $env:USERPROFILE '.local\bin\claude.exe'; if (Test-Path $local) { $claude = Get-Item $local } }
$dll = Join-Path $inst.dir 'onnxruntime.dll'
$dllSha = $(if (Test-Path $dll) { (Get-FileHash $dll -Algorithm SHA256).Hash.ToLower() } else { 'assente' })
Check 'onnxruntime.dll 1.31.1 ufficiale accanto all''app' ($dllSha -eq 'cb2fa518b18356617f6f9f460c012501da2819ec7e5c1d80bd8f5de20492db0c') "$dll $dllSha"
Check 'Claude Code dove Plutonio lo cerca (PATH o %USERPROFILE%\.local\bin)' ($null -ne $claude) "$(if ($claude.Source) { $claude.Source } else { $claude.FullName })"
Finish
