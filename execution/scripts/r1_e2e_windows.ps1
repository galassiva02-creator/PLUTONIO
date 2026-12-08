# R.2 — Collaudo unico della 1.0 sul PC: rilancia insieme le prove vere delle fasi, una dopo l'altra, ognuna su dati e
# profilo di Claude Code SEPARATI da quelli di Valerio (cartelle in .tmp), poi controlla che il profilo vero non sia cambiato.
# Richiede il «sì» scritto di Valerio: usa il suo abbonamento (stima sotto 1 $: P4-18 ~0,64 $, P6-17 ~0,17 $, P7-17 ~0,09 $,
# P8-16 ~0,05 $) e scarica di nuovo il modello locale (~490 MB) in una cartella di prova.
# Uso, dalla radice del repository, dopo build_windows.ps1:
#   powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\r1_e2e_windows.ps1
# Prove: P5-15 (installazione in profilo separato), P4-18 (Crea, 5 richieste), P6-17 (3 compiti dell'orchestratore),
# P7-17 (Second Brain), P8-15 (raccolta firmata), P8-16 (automazioni). La Fase 9 è coperta da `cargo test` di build_windows.ps1
# (T-28…T-42 con Claude Code vero) e da «Prepara tutto» già fatto nell'app. Gemini (P8-14) resta fuori: limite scritto (D-29a).
# Non installa nulla nel Claude Code vero e non tocca i dati di Plutonio di Valerio.
$ErrorActionPreference = 'Continue'
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$stamp = (Get-Date).ToUniversalTime().ToString('yyyyMMdd-HHmmss')
$out = Join-Path $root ".tmp\r1-e2e-$stamp"
New-Item -ItemType Directory -Force -Path $out | Out-Null
$utf8 = New-Object System.Text.UTF8Encoding $false
$report = [ordered]@{ started_at = (Get-Date).ToUniversalTime().ToString('o'); commit = (git -C $root rev-parse HEAD); steps = @(); checks = @() }
$script:failed = 0

function Check($name, $ok, $detail = '') {
    $script:report.checks += [ordered]@{ name = $name; ok = [bool]$ok; detail = "$detail" }
    if (-not $ok) { $script:failed++ }
    Write-Host ("{0}  {1}  {2}" -f $(if ($ok) { 'PASS' } else { 'FAIL' }), $name, $detail)
}
function Save {
    [IO.File]::WriteAllText((Join-Path $out 'report.json'), ($script:report | ConvertTo-Json -Depth 12), $utf8)
}
function Fingerprint {
    $base = Join-Path $env:USERPROFILE '.claude'
    $files = @('settings.json', 'settings.local.json', 'plugins\installed_plugins.json', 'plugins\known_marketplaces.json')
    $fp = [ordered]@{}
    foreach ($f in $files) {
        $p = Join-Path $base $f
        $fp[$f] = $(if (Test-Path $p) { (Get-FileHash $p -Algorithm SHA256).Hash } else { 'absent' })
    }
    return $fp
}

$before = Fingerprint
$report.fingerprint_before = $before

# Le prove con una cartella fissa si fermano se la trovano: la cartella di un lancio precedente si mette da parte.
foreach ($fixed in @('.tmp\p5-15', '.tmp\p4-18')) {
    $p = Join-Path $root $fixed
    if (Test-Path $p) { Rename-Item $p ((Split-Path $p -Leaf) + "-prima-$stamp"); Write-Host "Messa da parte: $fixed" }
}

$steps = @(
    @{ id = 'P5-15'; file = 'p5_15_windows.ps1'; dir = '.tmp\p5-15'; what = 'installazione nel profilo separato' },
    @{ id = 'P4-18'; file = 'p4_18_windows.ps1'; dir = '.tmp\p4-18'; what = 'Crea: 5 richieste' },
    @{ id = 'P6-17'; file = 'p6_17_windows.ps1'; dir = '.tmp\p6-17-*'; what = 'orchestratore: 3 compiti' },
    @{ id = 'P7-17'; file = 'p7_17_windows.ps1'; dir = '.tmp\p7-17-*'; what = 'Second Brain' },
    @{ id = 'P8-15'; file = 'p8_15_windows.ps1'; dir = '.tmp\p8-15-*'; what = 'raccolta firmata' },
    @{ id = 'P8-16'; file = 'p8_16_windows.ps1'; dir = '.tmp\p8-16-2*'; what = 'automazioni' }
)
foreach ($s in $steps) {
    Write-Host ""; Write-Host "===== $($s.id): $($s.what) ====="
    $t0 = Get-Date
    & powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot $s.file)
    $code = $LASTEXITCODE
    $minutes = [math]::Round(((Get-Date) - $t0).TotalMinutes, 1)
    $folder = Get-ChildItem (Join-Path $root (Split-Path $s.dir -Parent)) -Directory -Filter (Split-Path $s.dir -Leaf) -ErrorAction SilentlyContinue |
        Where-Object { $_.Name -notlike '*-prima-*' } | Sort-Object LastWriteTime -Descending | Select-Object -First 1
    $summary = $null
    if ($folder -and (Test-Path (Join-Path $folder.FullName 'report.json'))) {
        $r = Get-Content (Join-Path $folder.FullName 'report.json') -Raw | ConvertFrom-Json
        $n = @($r.checks).Count; $ok = @($r.checks | Where-Object { $_.ok }).Count
        $summary = "$ok/$n controlli"
    }
    $script:report.steps += [ordered]@{ id = $s.id; exit_code = $code; minutes = $minutes; report = $(if ($folder) { $folder.FullName } else { $null }); summary = $summary }
    Check "$($s.id) $($s.what)" ($code -eq 0) "$summary, $minutes min"
    Save
}

$after = Fingerprint
$report.fingerprint_after = $after
$same = ($before | ConvertTo-Json) -eq ($after | ConvertTo-Json)
Check 'profilo vero di Claude Code invariato (impostazioni e plugin)' $same
$report.ok = ($script:failed -eq 0)
$report.finished_at = (Get-Date).ToUniversalTime().ToString('o')
Save
Write-Host ""; Write-Host "Rapporto: $(Join-Path $out 'report.json')"
if ($script:failed -eq 0) { Write-Host 'ESITO: collaudo unico superato.'; exit 0 } else { Write-Host "ESITO: $($script:failed) prove non superate."; exit 1 }
