# R12 — Plutonio 1.2.0 «Dati della base e routing.json» sul PC (specs/release-1.2-blueprint.md §8, T-68).
# Lo lancia Valerio in PowerShell, dalla radice del repository (la modalità automatica di Claude Code sul PC lo rifiuta).
# Sul PC niente commit né push. Rapporto JSON in .tmp\r12\<passo>-report.json, righe PASS/FAIL come r11_windows.ps1.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\r12_windows.ps1 -Step pin
#   powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\r12_windows.ps1 -Step update   (dopo build_windows.ps1, Plutonio chiuso)
#   powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\r12_windows.ps1 -Step after    (dopo «Ripara»)
#
# -Step pin  (sola lettura su GitHub, tappa 1.2.3) — per ogni voce installabile della base legge da GitHub, con il token di
#            sola lettura già salvato in Plutonio (D-41), licenza, ramo principale e commit intero; importa e verifica
#            plugin e skill in un archivio di dati NUOVO in .tmp\r12\copia-<ora> (i dati veri di Plutonio non si aprono:
#            se ne legge solo il file del token); misura skill visibili, caratteri delle descrizioni e parti eseguibili.
#            Rapporto dettagliato in .tmp\r12\pin-report.json. Impronte di Claude Code (impostazioni, elenco plugin,
#            regola plutonio) prese prima e dopo: devono restare uguali. Non avvia l'app, non cambia Claude Code.
# -Step update — conserva l'installatore 1.1.1 in .tmp\r12\rollback; impronte di Claude Code (impostazioni, elenco plugin,
#            regola, plugin «plutonio») salvate per -Step after; installa la versione del repository (1.2.0) sopra, per utente
#            e silenziosa; avvia l'app una volta; controlla versione, schema 9, componenti, progetti e registro sulla copia.
# -Step after  — dopo «Ripara»: routing.json presente nella cartella dei dati, valido (RT-01) e generato dalla base di
#            questa versione; Claude Code e plugin «plutonio» identici a prima dell'aggiornamento (NFR-18, T-68).
# Nessun passo usa l'abbonamento (niente «claude -p»).
param([Parameter(Mandatory = $true)][ValidateSet('pin', 'update', 'after')][string]$Step)
$ErrorActionPreference = 'Continue'
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$app = Join-Path $root 'app'
$out = Join-Path $root '.tmp\r12'
New-Item -ItemType Directory -Force -Path $out | Out-Null
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
$dataDir = Join-Path $env:LOCALAPPDATA 'dev.plutonio.app\data'
$market = Join-Path $dataDir 'claude-marketplace'
$ver = (Get-Content (Join-Path $app 'desktop\tauri.conf.json') -Raw | ConvertFrom-Json).version
$cfgDir = $(if ($env:CLAUDE_CONFIG_DIR) { $env:CLAUDE_CONFIG_DIR } else { Join-Path $env:USERPROFILE '.claude' })
$report = [ordered]@{ step = $Step; started_at = (Get-Date).ToUniversalTime().ToString('o'); commit = (git -C $root rev-parse HEAD); data_dir = $dataDir; checks = @() }
$script:failed = 0

function Check($name, $ok, $detail = '') {
    $script:report.checks += [ordered]@{ name = $name; ok = [bool]$ok; detail = "$detail" }
    if (-not $ok) { $script:failed++ }
    Write-Host ("{0}  {1}  {2}" -f $(if ($ok) { 'PASS' } else { 'FAIL' }), $name, $detail)
}
function Finish {
    $script:report.ok = ($script:failed -eq 0)
    $script:report.finished_at = (Get-Date).ToUniversalTime().ToString('o')
    $json = Join-Path $out "$Step-checks.json"
    $script:report | ConvertTo-Json -Depth 10 | Set-Content -Path $json -Encoding UTF8
    Write-Host ""; Write-Host "Controlli: $json"
    if ($script:failed -eq 0) { exit 0 } else { exit 1 }
}
function FileHash($path) { if (Test-Path $path) { return (Get-FileHash $path -Algorithm SHA256).Hash.ToLower() } else { return 'assente' } }
function TreeHash($dir) {
    if (-not (Test-Path $dir)) { return 'assente' }
    $rows = Get-ChildItem $dir -Recurse -File -ErrorAction SilentlyContinue | Sort-Object FullName | ForEach-Object {
        $_.FullName.Substring($dir.Length).Replace('\', '/') + ' ' + (Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLower()
    }
    $bytes = [Text.Encoding]::UTF8.GetBytes(($rows -join "`n"))
    $sha = [Security.Cryptography.SHA256]::Create()
    return (($sha.ComputeHash($bytes) | ForEach-Object { $_.ToString('x2') }) -join '')
}
function InspectCopy($name) {
    $dst = Join-Path $out $name
    if (Test-Path $dst) { Remove-Item -Recurse -Force $dst }
    New-Item -ItemType Directory -Force -Path $dst | Out-Null
    foreach ($s in @('', '-wal')) {
        $src = Join-Path $dataDir "plutonio.db$s"
        if (Test-Path $src) { Copy-Item -LiteralPath $src -Destination (Join-Path $dst "plutonio.db$s") }
    }
    if (-not (Test-Path (Join-Path $dst 'plutonio.db'))) { return $null }
    Push-Location $app
    $text = (cargo run -q --locked --release -p plutonio-core --example db_inspect -- (Join-Path $dst 'plutonio.db') 2>$null | Select-Object -Last 1)
    Pop-Location
    try { return ($text | ConvertFrom-Json) } catch { return $null }
}
function UninstallEntry {
    Get-ChildItem 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall' -ErrorAction SilentlyContinue |
        ForEach-Object { Get-ItemProperty $_.PSPath } | Where-Object { $_.DisplayName -eq 'Plutonio' } | Select-Object -First 1
}
function InstalledExe($entry) {
    $dir = "$($entry.InstallLocation)".Trim('"')
    if (-not $dir) { $dir = Split-Path -Parent ("$($entry.UninstallString)".Trim('"')) }
    $exe = Get-ChildItem $dir -Filter '*.exe' -ErrorAction SilentlyContinue | Where-Object { $_.Name -notmatch 'uninstall' -and $_.Name -ne 'plutonio-mcp.exe' } | Select-Object -First 1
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
# Impronte dei file di Claude Code che Plutonio non deve cambiare (assenti = «assente»).
function ClaudeFingerprints {
    $files = [ordered]@{
        settings  = Join-Path $cfgDir 'settings.json'
        plugins   = Join-Path $cfgDir 'plugins\installed_plugins.json'
        markets   = Join-Path $cfgDir 'plugins\known_marketplaces.json'
        rule      = Join-Path $cfgDir 'rules\plutonio.md'
    }
    $h = [ordered]@{}
    foreach ($k in $files.Keys) { $h[$k] = FileHash $files[$k] }
    $h['plutonio_plugin'] = TreeHash (Join-Path $market 'plugins\plutonio')
    return $h
}

if ($Step -eq 'pin') {
    $before = ClaudeFingerprints
    $report.claude_before = $before
    Check 'token di sola lettura presente (D-41)' (Test-Path (Join-Path $dataDir 'keys\github-read-token')) 'senza token GitHub concede 60 richieste l''ora'
    $base = Join-Path $app 'core\seed\ecosystem-base.json'
    Check 'base della versione del repository' (Test-Path $base) $base

    Push-Location $app
    $log = Join-Path $out 'pin-build.log'
    cargo build --locked --release -p plutonio-ecosystem --example base_pin *> $log
    Check 'prova base_pin compilata' ($LASTEXITCODE -eq 0) $log
    $pinReport = Join-Path $out 'pin-report.json'
    if (Test-Path $pinReport) { Remove-Item $pinReport }
    $exe = Join-Path $app 'target\release\examples\base_pin.exe'
    $runLog = Join-Path $out 'pin-run.log'
    $t0 = Get-Date
    & $exe $base $dataDir $out $pinReport 2> $runLog | Tee-Object -Variable summary | Out-Host
    $code = $LASTEXITCODE
    Pop-Location
    Check 'lettura e verifica concluse' ($code -eq 0 -and (Test-Path $pinReport)) ("{0:n1} min, dettagli in {1}" -f ((Get-Date) - $t0).TotalMinutes, $runLog)

    if (Test-Path $pinReport) {
        $r = Get-Content $pinReport -Raw | ConvertFrom-Json
        $report.pin_summary = $r.summary
        $report.requests = $r.requests
        Check 'voci controllate' ($r.checked -gt 0) ("{0} voci, {1} richieste a GitHub" -f $r.checked, $r.requests)
        $err = @($r.entries | Where-Object { $_.state -eq 'errore' }).Count
        Check 'nessun errore di rete o di repository' ($err -eq 0) ("{0} voci con errore (vedi pin-report.json)" -f $err)
        Check 'verifica dei componenti finita' ($r.audit_run.status -eq 'completed' -or $r.audit_run.status -eq 'skipped') $r.audit_run.status
    }

    $after = ClaudeFingerprints
    $report.claude_after = $after
    $same = ($before | ConvertTo-Json) -eq ($after | ConvertTo-Json)
    Check 'Claude Code invariato (impostazioni, plugin, regola)' $same ''
    Finish
}

if ($Step -eq 'update') {
    $nsis = Join-Path $app 'target\release\bundle\nsis'
    $installer = Get-ChildItem $nsis -Filter "*_${ver}_*-setup.exe" -ErrorAction SilentlyContinue | Select-Object -First 1
    if (-not $installer) { Check "installatore $ver presente" $false 'eseguire prima build_windows.ps1'; Finish }
    $report.installer = [ordered]@{ file = $installer.Name; sha256 = (FileHash $installer.FullName) }
    Check "installatore $ver presente" $true "$($installer.Name)"
    # Installatori delle versioni precedenti (1.1.1, poi 1.2.0 per la 1.2.1): restano in .tmp\r12\rollback.
    $rb = Join-Path $out 'rollback'
    $olds = @(Get-ChildItem $nsis -Filter '*-setup.exe' -ErrorAction SilentlyContinue | Where-Object { $_.Name -notlike "*_${ver}_*" })
    if ($olds.Count -gt 0) {
        New-Item -ItemType Directory -Force -Path $rb | Out-Null
        foreach ($o in $olds) { Copy-Item -LiteralPath $o.FullName -Destination $rb -Force }
    }
    $kept = @(Get-ChildItem $rb -Filter '*-setup.exe' -ErrorAction SilentlyContinue | Where-Object { $_.Name -notlike "*_${ver}_*" } | ForEach-Object { $_.Name })
    if ($kept.Count -gt 0) {
        Check 'installatore precedente conservato per tornare indietro' $true "$rb : $($kept -join ', ')"
    } else {
        Check 'installatore precedente conservato per tornare indietro' $true 'non più presente: si ricompila dal commit precedente se serve'
    }
    if (@(Get-Process -Name 'plutonio-desktop' -ErrorAction SilentlyContinue).Count -gt 0) { Check 'Plutonio chiuso prima dell''aggiornamento' $false 'chiudere Plutonio e rilanciare'; Finish }
    Check 'Plutonio chiuso prima dell''aggiornamento' $true
    $fp = ClaudeFingerprints
    $report.claude_before = $fp
    $fp | ConvertTo-Json | Set-Content -Path (Join-Path $out 'claude-before-update.json') -Encoding UTF8
    $before = InspectCopy 'prima'
    $report.before = $before
    Check 'dati integri prima dell''aggiornamento (sulla copia)' ($before -and $before.integrity_check -eq 'ok' -and $before.audit_intact -eq $true) "versione $($before.schema_version), $($before.components) componenti, $($before.projects) progetti"
    if (-not $before) { Finish }
    $p = Start-Process -FilePath $installer.FullName -ArgumentList '/S' -PassThru -Wait
    Check 'installazione silenziosa sopra la versione esistente' ($p.ExitCode -eq 0) "codice $($p.ExitCode)"
    $entry = UninstallEntry
    Check "tra le app installate compare Plutonio $ver" ($entry -and $entry.DisplayVersion -eq $ver) "$($entry.DisplayName) $($entry.DisplayVersion)"
    $inst = InstalledExe $entry
    Check 'avvio della nuova versione: finestra aperta' (RunApp $inst.exe.FullName 6) "$($inst.exe.FullName)"
    $after = InspectCopy 'dopo'
    $report.after = $after
    Check "schema ancora 9 (nessuna migrazione nella $ver)" ($after -and $after.schema_version -eq 9) "versione $($after.schema_version)"
    Check 'componenti e progetti conservati' ($after -and $after.components -eq $before.components -and $after.projects -eq $before.projects) "$($after.components) componenti, $($after.projects) progetti"
    Check 'registro conservato e catena intatta' ($after -and $after.audit_intact -eq $true -and $after.audit_events -ge $before.audit_events) "$($before.audit_events) -> $($after.audit_events) eventi"
    $now = ClaudeFingerprints
    Check 'Claude Code invariato dopo l''aggiornamento' (($now | ConvertTo-Json) -eq ($fp | ConvertTo-Json)) ''
    Finish
}

if ($Step -eq 'after') {
    $routing = Join-Path $dataDir 'routing.json'
    Check 'routing.json nella cartella dei dati di Plutonio' (Test-Path $routing) $routing
    Push-Location $app
    $text = (cargo run -q --locked --release -p plutonio-ecosystem --example routing_check -- $routing 2>$null | Select-Object -Last 1)
    Pop-Location
    try { $rc = $text | ConvertFrom-Json } catch { $rc = $null }
    $report.routing = $rc
    Check 'routing.json valido (RT-01)' ($rc -and $rc.valid) ("{0} settori, {1} righe pronte, {2} sempre attivi; errori: {3}" -f $rc.sectors, $rc.rows, $rc.always, (@($rc.errors) -join '; '))
    Check 'routing.json generato dalla base di questa versione' ($rc -and $rc.base_matches) "$($rc.generated_at)"
    $prev = Join-Path $out 'claude-before-update.json'
    if (Test-Path $prev) {
        $was = Get-Content $prev -Raw | ConvertFrom-Json
        $now = ClaudeFingerprints
        $report.claude_after = $now
        foreach ($k in $now.Keys) {
            Check "Claude Code invariato: $k" ($now[$k] -eq $was.$k) "$($now[$k])"
        }
    } else {
        Check 'impronte di -Step update presenti per il confronto' $false $prev
    }
    $db = InspectCopy 'finale'
    $report.db_copy = $db
    Check 'dati integri dopo «Ripara» (sulla copia)' ($db -and $db.integrity_check -eq 'ok' -and $db.audit_intact -eq $true) "$($db.components) componenti"
    Finish
}
