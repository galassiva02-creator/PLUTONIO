# T-19 — Prova di installazione reale su Windows (Fase 1, tappa 1.5).
# Richiede il consenso esplicito di Valerio all'installazione. Uso, dalla radice del repository, dopo build_windows.ps1:
#   powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\t19_install_test.ps1
# Che cosa fa: installa (per utente, silenzioso), avvia, carica dati di prova, reinstalla sopra, verifica che i dati
# siano rimasti, ripristina un backup, disinstalla, controlla i residui, reinstalla e lascia l'app pronta all'uso.
# Si ferma senza toccare nulla se trova dati di Plutonio già presenti.
$ErrorActionPreference = 'Continue'
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$app = Join-Path $root 'app'
$out = Join-Path $root '.tmp\t19'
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
    $script:report | ConvertTo-Json -Depth 6 | Set-Content -Path $json -Encoding UTF8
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
function Tool($mode) {
    Push-Location $app
    $text = (cargo run -q --locked -p plutonio-core --example t19 -- $mode $dataDir 2>$null | Select-Object -Last 1)
    Pop-Location
    try { return ($text | ConvertFrom-Json) } catch { return $null }
}
function Silent($file, $what) {
    $p = Start-Process -FilePath $file -ArgumentList '/S' -PassThru -Wait
    Check $what ($p.ExitCode -eq 0) "codice $($p.ExitCode)"
}

$installer = Get-ChildItem (Join-Path $app 'target\release\bundle\nsis') -Filter '*-setup.exe' -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $installer) { Check 'installer presente' $false 'eseguire prima build_windows.ps1'; Finish }
$report.installer = [ordered]@{ file = $installer.Name; megabytes = [math]::Round($installer.Length / 1MB, 2); sha256 = (Get-FileHash $installer.FullName -Algorithm SHA256).Hash.ToLower() }

# Non si toccano dati preesistenti.
if (Test-Path (Join-Path $dataDir 'plutonio.db')) { Check 'nessun dato preesistente' $false "trovato $dataDir\plutonio.db: mi fermo senza toccare nulla"; Finish }
Check 'nessun dato preesistente' $true

# 1. Installazione.
Silent $installer.FullName 'installazione silenziosa per utente'
$entry = UninstallEntry
Check 'compare tra le app installate' ($null -ne $entry) "$($entry.DisplayName) $($entry.DisplayVersion)"
if (-not $entry) { Finish }
$inst = InstalledExe $entry
$report.install_dir = $inst.dir
Check 'eseguibile installato' ($null -ne $inst.exe) "$($inst.exe.FullName)"
Check 'cartella dei dati separata da quella del programma' (-not $dataDir.StartsWith($inst.dir, [StringComparison]::OrdinalIgnoreCase)) "programma: $($inst.dir)"

# 2. Primo avvio dell'app installata: crea i dati.
Check 'primo avvio: finestra aperta e app viva' (RunApp $inst.exe.FullName 4)
Check 'database creato nella cartella dei dati' (Test-Path (Join-Path $dataDir 'plutonio.db'))
Check 'nessun database nella cartella del programma' (-not (Test-Path (Join-Path $inst.dir 'plutonio.db')))

# 3. Uso: dati di prova, progetto, backup.
$seed = Tool 'seed'
Check 'dati di prova caricati (30 componenti, 1 progetto, 1 backup)' ($seed -and $seed.status.components -eq 30 -and $seed.status.projects -eq 1) "$($seed.loaded) componenti"
$before = Tool 'inspect'
Check 'archivio integro prima dell''aggiornamento' ($before -and $before.integrity -eq 'ok' -and $before.audit_intact) "$($before.content_fingerprint)"

# 4. Aggiornamento: reinstallazione sopra, poi avvio.
Silent $installer.FullName 'reinstallazione sopra quella esistente'
$inst = InstalledExe (UninstallEntry)
Check 'avvio dopo la reinstallazione' (RunApp $inst.exe.FullName 4)
$after = Tool 'inspect'
Check 'i dati sono rimasti identici dopo la reinstallazione' ($after -and $after.content_fingerprint -eq $before.content_fingerprint -and $after.components -eq 30 -and $after.projects -eq 1) "$($after.content_fingerprint)"

# 5. Ripristino di un backup.
$restore = Tool 'restore'
Check 'ripristino rifiutato senza approvazione valida' ($restore -and $restore.refused_without_valid_approval -eq 'ApprovalRequired')
Check 'ripristino del backup riuscito, registro integro' ($restore -and $restore.restored -and $restore.audit_intact)

# 6. Disinstallazione e residui.
$uninstaller = "$($entry.UninstallString)".Trim('"')
Silent $uninstaller 'disinstallazione silenziosa'
Start-Sleep -Seconds 3
Check 'non compare più tra le app installate' ($null -eq (UninstallEntry))
Check 'eseguibile rimosso' (-not (Test-Path $inst.exe.FullName))
Check 'nessun processo di Plutonio attivo' (@(Get-Process -Name 'plutonio*' -ErrorAction SilentlyContinue).Count -eq 0)
Check 'nessun servizio di Plutonio' (@(Get-Service -Name '*plutonio*' -ErrorAction SilentlyContinue).Count -eq 0)
$run = Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -ErrorAction SilentlyContinue
Check 'nessun avvio automatico' (-not ($run.PSObject.Properties | Where-Object { "$($_.Value)" -match 'plutonio' }))
Check 'nessuna attività pianificata' (@(Get-ScheduledTask -ErrorAction SilentlyContinue | Where-Object { $_.TaskName -match 'plutonio' }).Count -eq 0)
$kept = Tool 'inspect'
Check 'i dati dell''utente restano dopo la disinstallazione' ($kept -and $kept.components -eq 30) 'la disinstallazione silenziosa non cancella i dati'
$report.leftovers = [ordered]@{
    install_dir_exists = (Test-Path $inst.dir)
    install_dir_entries = @(Get-ChildItem $inst.dir -ErrorAction SilentlyContinue | ForEach-Object { $_.Name })
    start_menu_shortcut = (Test-Path (Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Plutonio.lnk'))
    desktop_shortcut = (Test-Path (Join-Path ([Environment]::GetFolderPath('Desktop')) 'Plutonio.lnk'))
}

# 7. Reinstallazione finale: l'app resta installata, con i dati di prova, pronta per essere provata.
Silent $installer.FullName 'reinstallazione finale'
Check 'app installata e pronta' ($null -ne (UninstallEntry))
Finish
