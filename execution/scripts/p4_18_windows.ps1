# P4-18 — Prova vera del Builder sul PC (Fase 4, tappa 4.6).
# Richiede il «sì» scritto di Valerio: usa il suo Claude Code e il suo abbonamento (5 richieste, circa 30 chiamate).
# Uso, dalla radice del repository:
#   powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\p4_18_windows.ps1
# Che cosa fa:
#  1. trova `claude.exe` e ne controlla versione e accesso (solo i campi loggedIn e authMethod);
#  2. copia i dati di Plutonio in .tmp\p4-18\data (copia: i dati veri non vengono aperti in scrittura), così il
#     Builder vede il catalogo vero e può proporre di riusare componenti approvati;
#  3. annota l'impronta dei file di Claude Code che dicono quali plugin e impostazioni ci sono;
#  4. lancia il Builder sulle 5 richieste con i soli comandi dell'interfaccia (cargo example p4_18):
#     domande, piano, conferma, generazione, verifica (Fase 3, validate --strict, prova nel profilo separato);
#  5. ricontrolla l'impronta: nessun plugin installato e nessuna impostazione cambiata nel profilo vero;
#  6. scrive l'esito in .tmp\p4-18\report.json e i pacchetti in .tmp\p4-18\packages.
# Non installa nulla, non modifica impostazioni di Claude Code, non legge credenziali, non tocca i dati veri di Plutonio.
$ErrorActionPreference = 'Continue'
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$app = Join-Path $root 'app'
$out = Join-Path $root '.tmp\p4-18'
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\.local\bin;$env:Path"
if (Test-Path $out) { Write-Host "Esiste già ${out}: rinominala o cancellala prima di ripetere la prova."; exit 1 }
New-Item -ItemType Directory -Force -Path $out | Out-Null
$utf8 = New-Object System.Text.UTF8Encoding($false)
$report = [ordered]@{ started_at = (Get-Date).ToUniversalTime().ToString('o'); commit = (git -C $root rev-parse HEAD); checks = @() }
$script:failed = 0

function Check($name, $ok, $detail = '') {
    $script:report.checks += [ordered]@{ name = $name; ok = [bool]$ok; detail = "$detail" }
    if (-not $ok) { $script:failed++ }
    Write-Host ("{0}  {1}  {2}" -f $(if ($ok) { 'PASS' } else { 'FAIL' }), $name, $detail)
}
function Finish {
    $script:report.ok = ($script:failed -eq 0)
    $script:report.finished_at = (Get-Date).ToUniversalTime().ToString('o')
    [IO.File]::WriteAllText((Join-Path $out 'report.json'), ($script:report | ConvertTo-Json -Depth 12), $utf8)
    Write-Host ""; Write-Host "Rapporto: $(Join-Path $out 'report.json')"
    if ($script:failed -eq 0) { exit 0 } else { exit 1 }
}
# Impronta dei soli file che dicono quali plugin, marketplace e impostazioni ha Claude Code (nessun contenuto letto nel rapporto).
function Fingerprint {
    $base = Join-Path $env:USERPROFILE '.claude'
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

# 1. Claude Code
$cmd = Get-Command claude.exe -ErrorAction SilentlyContinue | Select-Object -First 1
Check 'claude.exe trovato' ($null -ne $cmd) "$($cmd.Source)"
if (-not $cmd) { Finish }
$exe = $cmd.Source
$report.claude_version = "$(& $exe -v)".Trim()
try { $aj = (& $exe auth status) | ConvertFrom-Json } catch { $aj = $null }
$report.auth = [ordered]@{ loggedIn = $aj.loggedIn; authMethod = $aj.authMethod }
Check 'accesso con abbonamento (authMethod claude.ai)' ($aj.authMethod -eq 'claude.ai') "$($aj.authMethod)"
if ($aj.authMethod -ne 'claude.ai') { Finish }

# 2. Copia dei dati di Plutonio
$real = Join-Path $env:LOCALAPPDATA 'dev.plutonio.app\data'
$data = Join-Path $out 'data'
if (Test-Path (Join-Path $real 'plutonio.db')) {
    Copy-Item -Recurse -Path $real -Destination $data
    $report.data = 'copia dei dati di Plutonio'
} else {
    New-Item -ItemType Directory -Force -Path $data | Out-Null
    $report.data = 'dati vuoti (Plutonio non ha ancora dati su questo PC)'
}
Check 'cartella dati di prova pronta' (Test-Path $data) $report.data

# 3-5. Builder sulle 5 richieste, con l'impronta prima e dopo
$before = Fingerprint
Push-Location $app
cargo build -q --locked --release -p plutonio-builder --example p4_18
Check 'compilazione della prova' ($LASTEXITCODE -eq 0)
if ($LASTEXITCODE -ne 0) { Pop-Location; Finish }
$sw = [Diagnostics.Stopwatch]::StartNew()
& (Join-Path $app 'target\release\examples\p4_18.exe') $exe $data (Join-Path $out 'builder.json') sonnet
$code = $LASTEXITCODE
Pop-Location
$report.minutes = [math]::Round($sw.Elapsed.TotalMinutes, 1)
$b = Get-Content (Join-Path $out 'builder.json') -Raw -Encoding UTF8 | ConvertFrom-Json
$report.builder = $b.summary
Check '5 richieste arrivate fino al pacchetto' ($code -eq 0) "$($b.summary.completed)/5"
$after = Fingerprint
$same = (($before | ConvertTo-Json) -eq ($after | ConvertTo-Json))
$report.fingerprint = [ordered]@{ before = $before; after = $after }
Check 'profilo vero di Claude Code invariato (plugin e impostazioni)' $same
Finish
