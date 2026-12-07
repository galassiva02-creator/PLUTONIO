# P5-15 — Installazione in un profilo separato sul PC (Fase 5, tappa 5.6).
# Richiede il «sì» scritto di Valerio per questa prova.
# Uso, dalla radice del repository:
#   powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\p5_15_windows.ps1
# Che cosa fa:
#  1. trova `claude.exe` e ne legge la versione;
#  2. annota l'impronta dei file del Claude Code vero (plugin, marketplace, impostazioni);
#  3. in .tmp\p5-15\prova con spazi crea dati di Plutonio di prova, un profilo di Claude Code separato e un progetto
#     di prova, e lì fa tutto il ciclo con i comandi ufficiali `claude plugin`: prima installazione con conferma,
#     controllo, disattiva, riattiva, aggiorna, torna alla versione precedente, file modificato a mano, errore con
#     ritorno indietro, installazione in un solo progetto, rimozione;
#  4. ricontrolla l'impronta: il Claude Code vero deve essere identico a prima.
# Non installa nulla nel Claude Code vero, non usa l'abbonamento (nessuna chiamata al modello), non legge credenziali,
# non tocca i dati veri di Plutonio.
$ErrorActionPreference = 'Continue'
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$app = Join-Path $root 'app'
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\.local\bin;$env:Path"
$utf8 = New-Object System.Text.UTF8Encoding($false)
$script:failed = 0

function Check($name, $ok, $detail = '') {
    $script:report.checks += [ordered]@{ name = $name; ok = [bool]$ok; detail = "$detail" }
    if (-not $ok) { $script:failed++ }
    Write-Host ("{0}  {1}  {2}" -f $(if ($ok) { 'PASS' } else { 'FAIL' }), $name, $detail)
}
function Finish {
    $script:report.ok = ($script:failed -eq 0)
    $script:report.finished_at = (Get-Date).ToUniversalTime().ToString('o')
    [IO.File]::WriteAllText($reportPath, ($script:report | ConvertTo-Json -Depth 12), $utf8)
    Write-Host ""; Write-Host "Rapporto: $reportPath"
    if ($script:failed -eq 0) { Write-Host "ESITO: tutto a posto." ; exit 0 } else { Write-Host "ESITO: $($script:failed) controlli non superati."; exit 1 }
}
# Impronta dei file che dicono quali plugin, marketplace e impostazioni ha il Claude Code vero.
# Nel rapporto finiscono solo le impronte, mai il contenuto.
function Fingerprint {
    $base = $(if ($env:CLAUDE_CONFIG_DIR) { $env:CLAUDE_CONFIG_DIR } else { Join-Path $env:USERPROFILE '.claude' })
    $files = @('settings.json', 'settings.local.json', 'plugins\installed_plugins.json', 'plugins\known_marketplaces.json')
    $fp = [ordered]@{}
    foreach ($f in $files) {
        $p = Join-Path $base $f
        $fp[$f] = $(if (Test-Path $p) { (Get-FileHash $p -Algorithm SHA256).Hash } else { 'absent' })
    }
    $cache = Join-Path $base 'plugins\cache'
    $fp['plugins\cache entries'] = $(if (Test-Path $cache) { (Get-ChildItem $cache -Recurse -Directory -Depth 1 | Measure-Object).Count } else { 0 })
    return $fp
}
function FindClaude {
    $cmd = Get-Command claude.exe -ErrorAction SilentlyContinue | Select-Object -First 1
    Check 'claude.exe trovato' ($null -ne $cmd) "$($cmd.Source)"
    if (-not $cmd) { Finish }
    $script:report.claude_version = "$(& $cmd.Source -v)".Trim()
    return $cmd.Source
}
function BuildExample {
    Push-Location $app
    cargo build -q --locked --release -p plutonio-installer --example p5_pc | Out-Host
    $ok = ($LASTEXITCODE -eq 0)
    Pop-Location
    Check 'compilazione della prova' $ok
    if (-not $ok) { Finish }
    return (Join-Path $app 'target\release\examples\p5_pc.exe')
}
$out = Join-Path $root '.tmp\p5-15'
$reportPath = Join-Path $out 'report.json'
if (Test-Path $out) { Write-Host "Esiste già ${out}: rinominala o cancellala prima di ripetere la prova."; exit 1 }
New-Item -ItemType Directory -Force -Path $out | Out-Null
$report = [ordered]@{ test = 'P5-15'; started_at = (Get-Date).ToUniversalTime().ToString('o'); commit = (git -C $root rev-parse HEAD); checks = @() }

$exe = FindClaude
$tool = BuildExample
$before = Fingerprint
$work = Join-Path $out 'prova con spazi'
& $tool separate $exe $work (Join-Path $out 'ciclo.json')
$code = $LASTEXITCODE
$c = Get-Content (Join-Path $out 'ciclo.json') -Raw -Encoding UTF8 | ConvertFrom-Json
$report.cycle = $c
Check 'ciclo completo nel profilo separato' ($code -eq 0) "$($c.passed)/$($c.total)"
$after = Fingerprint
$report.fingerprint = [ordered]@{ before = $before; after = $after }
Check 'Claude Code vero identico a prima (plugin, marketplace, impostazioni)' (($before | ConvertTo-Json) -eq ($after | ConvertTo-Json))
Finish
