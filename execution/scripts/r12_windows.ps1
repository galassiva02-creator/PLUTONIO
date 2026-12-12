# R12 — Plutonio 1.2.0 «Dati della base e routing.json» sul PC (specs/release-1.2-blueprint.md §8, T-68).
# Lo lancia Valerio in PowerShell, dalla radice del repository (la modalità automatica di Claude Code sul PC lo rifiuta).
# Sul PC niente commit né push. Rapporto JSON in .tmp\r12\<passo>-report.json, righe PASS/FAIL come r11_windows.ps1.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\r12_windows.ps1 -Step pin
#
# -Step pin  (sola lettura su GitHub, tappa 1.2.3) — per ogni voce installabile della base legge da GitHub, con il token di
#            sola lettura già salvato in Plutonio (D-41), licenza, ramo principale e commit intero; importa e verifica
#            plugin e skill in un archivio di dati NUOVO in .tmp\r12\copia-<ora> (i dati veri di Plutonio non si aprono:
#            se ne legge solo il file del token); misura skill visibili, caratteri delle descrizioni e parti eseguibili.
#            Rapporto dettagliato in .tmp\r12\pin-report.json. Impronte di Claude Code (impostazioni, elenco plugin,
#            regola plutonio) prese prima e dopo: devono restare uguali. Non avvia l'app, non cambia Claude Code.
# Nessun passo usa l'abbonamento (niente «claude -p»).
param([Parameter(Mandatory = $true)][ValidateSet('pin')][string]$Step)
$ErrorActionPreference = 'Continue'
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$app = Join-Path $root 'app'
$out = Join-Path $root '.tmp\r12'
New-Item -ItemType Directory -Force -Path $out | Out-Null
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
$dataDir = Join-Path $env:LOCALAPPDATA 'dev.plutonio.app\data'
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
# Impronte dei file di Claude Code che Plutonio non deve cambiare (assenti = «assente»).
function ClaudeFingerprints {
    $files = [ordered]@{
        settings  = Join-Path $cfgDir 'settings.json'
        plugins   = Join-Path $cfgDir 'plugins\installed_plugins.json'
        markets   = Join-Path $cfgDir 'plugins\known_marketplaces.json'
        rule      = Join-Path $cfgDir 'rules\plutonio.md'
        user_json = Join-Path $env:USERPROFILE '.claude.json'
    }
    $h = [ordered]@{}
    foreach ($k in $files.Keys) {
        $p = $files[$k]
        $h[$k] = $(if (Test-Path $p) { (Get-FileHash -Algorithm SHA256 -Path $p).Hash } else { 'assente' })
    }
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
