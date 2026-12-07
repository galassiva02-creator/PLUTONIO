# P3-15 — Prova della verifica su Windows (Fase 3, tappa 3.7) e aggiornamento dell'app installata.
# Richiede il consenso scritto di Valerio all'aggiornamento.
# Uso, dalla radice del repository, dopo build_windows.ps1:
#   powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\p3_15_windows.ps1
# Che cosa fa:
#  1. importa una cartella di prova e la verifica, su dati temporanei: nessuna rete, nulla di eseguito;
#  2. legge in sola lettura lo stato dei dati di Valerio;
#  3. installa sopra la nuova versione (per utente, silenziosa) e avvia l'app una volta: i dati passano allo schema 3
#     con un backup automatico prima;
#  4. controlla che componenti, progetti e registro siano rimasti.
# Non disinstalla nulla, non cancella dati e non verifica i componenti di Valerio: quello lo decide lui dall'app.
$ErrorActionPreference = 'Continue'
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$app = Join-Path $root 'app'
$out = Join-Path $root '.tmp\p3-15'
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
$installer = Get-ChildItem (Join-Path $app 'target\release\bundle\nsis') -Filter '*0.3.0*-setup.exe' -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $installer) { Check 'installer 0.3.0 presente' $false 'eseguire prima build_windows.ps1'; Finish }
$report.installer = [ordered]@{ file = $installer.Name; megabytes = [math]::Round($installer.Length / 1MB, 2); sha256 = (Get-FileHash $installer.FullName -Algorithm SHA256).Hash.ToLower() }
Check 'installer 0.3.0 presente' $true "$($installer.Name), $($report.installer.megabytes) MB"
if (@(Get-Process -Name 'plutonio-desktop' -ErrorAction SilentlyContinue).Count -gt 0) { Check 'Plutonio chiuso prima dell''aggiornamento' $false 'chiudere Plutonio e rilanciare'; Finish }
Check 'Plutonio chiuso prima dell''aggiornamento' $true

# 1. Verifica su dati temporanei: nessuna rete, nulla di eseguito.
Push-Location $app
cargo run -q --locked --release -p plutonio-core --example p3_15 -- (Join-Path $out 'verify.json')
$verifyOk = ($LASTEXITCODE -eq 0)
Pop-Location
$verify = Get-Content (Join-Path $out 'verify.json') -Raw -Encoding UTF8 -ErrorAction SilentlyContinue | ConvertFrom-Json
$report.verify = $verify
$passed = @($verify.checks | Where-Object { $_.ok }).Count
Check 'verifica su dati temporanei: esiti, blocchi, decisioni' $verifyOk "$passed di $(@($verify.checks).Count) controlli; regole $($verify.rules_version); $($verify.verify_ms) ms"

# 2. Stato dei dati prima, in sola lettura.
$before = Inspect
Check 'dati attuali integri prima dell''aggiornamento' ($before -and $before.integrity -eq 'ok' -and $before.audit_intact) "schema $($before.schema_version), $($before.components) componenti, $($before.projects) progetti, $($before.backups) backup"
if (-not $before) { Finish }
$report.before = $before

# 3. Aggiornamento: installazione sopra, poi un avvio (passaggio allo schema 3).
$p = Start-Process -FilePath $installer.FullName -ArgumentList '/S' -PassThru -Wait
Check 'installazione silenziosa sopra la versione esistente' ($p.ExitCode -eq 0) "codice $($p.ExitCode)"
$entry = UninstallEntry
Check 'tra le app installate compare Plutonio 0.3.0' ($entry -and $entry.DisplayVersion -eq '0.3.0') "$($entry.DisplayName) $($entry.DisplayVersion)"
$inst = InstalledExe $entry
Check 'avvio della nuova versione: finestra aperta' (RunApp $inst.exe.FullName 5) "$($inst.exe.FullName)"

# 4. Stato dopo.
$after = Inspect
$report.after = $after
Check 'dati passati allo schema 3' ($after -and $after.schema_version -eq 3) "schema $($after.schema_version)"
Check 'componenti e progetti conservati' ($after -and $after.components -eq $before.components -and $after.projects -eq $before.projects) "$($after.components) componenti, $($after.projects) progetti"
Check 'registro attività integro' ($after -and $after.audit_intact) "$($after.audit_events) eventi"
Check 'backup automatico fatto prima del passaggio di schema' ($after -and $after.backups -gt $before.backups) "$($before.backups) -> $($after.backups)"
Finish
