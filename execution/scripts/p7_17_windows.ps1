# P7-17 — Prova vera del Second Brain sul PC (Fase 7, tappa 7.7, blueprint §11).
# Richiede il «sì» scritto di Valerio: scarica il modello locale (circa 490 MB da Hugging Face) e usa il suo Claude Code
# e il suo abbonamento (3 domande e un compito, stima sotto 1 $).
# Uso, dalla radice del repository:
#   powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\p7_17_windows.ps1
# Che cosa fa:
#  1. trova `claude.exe` e ne controlla versione e accesso (solo i campi loggedIn e authMethod);
#  2. prende la libreria ONNX Runtime 1.31.1 ufficiale (GitHub) in .tmp\ort-cache e ne controlla le impronte;
#  3. copia i dati di Plutonio in .tmp\p7-17-<ora>\data (i dati veri non vengono aperti);
#  4. annota l'impronta dei file di Claude Code che dicono quali plugin e impostazioni ci sono;
#  5. con i soli comandi dell'interfaccia (cargo example p7_17): scarica il modello dall'app, crea due progetti di prova
#     con documenti finti, fa ricerche, 3 domande a Claude e un compito che usa una skill di prova importata, verificata
#     e approvata sulla copia dei dati;
#  6. ricontrolla l'impronta e che non restino processi di Claude Code avviati dalla prova;
#  7. scrive l'esito in .tmp\p7-17-<ora>\report.json (dettagli in .tmp\p7-17-<ora>\brain.json).
# Non installa nulla, non modifica impostazioni di Claude Code, non legge credenziali, non tocca i dati veri di Plutonio
# né alcun progetto vero di Valerio. La cartella resta per la prova senza rete (P7-18), che riusa il modello scaricato.
$ErrorActionPreference = 'Continue'
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$app = Join-Path $root 'app'
# Ogni lancio ha la sua cartella, così un tentativo precedente resta consultabile e non va cancellato.
$out = Join-Path $root ('.tmp\p7-17-' + (Get-Date).ToUniversalTime().ToString('yyyyMMdd-HHmmss'))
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
# Processi avviati da questo claude.exe (non l'app Claude, che ha un altro percorso).
function CliProcesses($exe) { @(Get-Process -Name claude -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe }).Count }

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

# 2. Libreria ONNX Runtime (stesse impronte di build_windows.ps1)
$cache = Join-Path $root '.tmp\ort-cache'
New-Item -ItemType Directory -Force -Path $cache | Out-Null
$zip = Join-Path $cache 'onnxruntime-win-x64-1.31.1.zip'
$zipSha = '5869e26bb25314375f2d5ef1877e3ea06b1543d6c710e6e4a1ec2f7177ab4b2c'
if (-not (Test-Path $zip) -or (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower() -ne $zipSha) {
    Invoke-WebRequest -UseBasicParsing -Uri 'https://github.com/microsoft/onnxruntime/releases/download/v1.31.1/onnxruntime-win-x64-1.31.1.zip' -OutFile $zip
}
Check 'zip di ONNX Runtime con l''impronta attesa' ((Get-FileHash $zip -Algorithm SHA256).Hash.ToLower() -eq $zipSha)
Expand-Archive -Path $zip -DestinationPath (Join-Path $cache 'ort') -Force
$dll = Get-ChildItem (Join-Path $cache 'ort') -Recurse -Filter 'onnxruntime.dll' | Select-Object -First 1
$dllOk = $dll -and (Get-FileHash $dll.FullName -Algorithm SHA256).Hash.ToLower() -eq 'cb2fa518b18356617f6f9f460c012501da2819ec7e5c1d80bd8f5de20492db0c'
Check 'onnxruntime.dll con l''impronta attesa' $dllOk "$($dll.FullName)"
if (-not $dllOk) { Finish }

# 3. Copia dei dati di Plutonio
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

# 4-6. Second Brain, domande e compito, con l'impronta prima e dopo
$before = Fingerprint
$procBefore = CliProcesses $exe
Push-Location $app
cargo build -q --locked --release -p plutonio-orchestrator --example p7_17
Check 'compilazione della prova' ($LASTEXITCODE -eq 0)
if ($LASTEXITCODE -ne 0) { Pop-Location; Finish }
$sw = [Diagnostics.Stopwatch]::StartNew()
& (Join-Path $app 'target\release\examples\p7_17.exe') $exe $out (Join-Path $out 'brain.json') $dll.FullName sonnet
$code = $LASTEXITCODE
Pop-Location
$report.minutes = [math]::Round($sw.Elapsed.TotalMinutes, 1)
$t = Get-Content (Join-Path $out 'brain.json') -Raw -Encoding UTF8 | ConvertFrom-Json
$report.cost_usd_estimate = $t.cost_usd_estimate
Check 'controlli del Second Brain' ($code -eq 0) "$(@($t.checks | Where-Object { $_.ok }).Count)/$(@($t.checks).Count)"
Start-Sleep -Seconds 2
$procAfter = CliProcesses $exe
Check 'nessun processo di Claude Code rimasto acceso' ($procAfter -le $procBefore) "prima $procBefore, dopo $procAfter"
$after = Fingerprint
$same = (($before | ConvertTo-Json) -eq ($after | ConvertTo-Json))
$report.fingerprint = [ordered]@{ before = $before; after = $after }
Check 'profilo vero di Claude Code invariato (plugin e impostazioni)' $same
Finish
