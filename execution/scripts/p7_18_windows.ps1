# P7-18 (T-25) — Second Brain senza rete sul PC (Fase 7, tappa 7.7). Dopo la P7-17.
# Richiede il «sì» scritto di Valerio. Prima di lanciarlo: staccare la rete (Wi-Fi spento o cavo tolto).
# Uso, dalla radice del repository:
#   powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\p7_18_windows.ps1
# Che cosa fa:
#  1. controlla che la rete sia davvero staccata (GitHub e Hugging Face non raggiungibili);
#  2. riusa la cartella dell'ultima P7-17 riuscita (.tmp\p7-17-<ora>: copia dei dati con il modello già scaricato);
#  3. senza rete: ricerche per parole e per significato sul progetto di prova; una domanda a Claude, che non può partire
#     e l'app deve dire perché;
#  4. scrive l'esito in .tmp\p7-18-<ora>\report.json.
# Non scarica nulla, non installa nulla, non tocca i dati veri di Plutonio. Non usa l'abbonamento (senza rete Claude non risponde).
param([string]$From)
$ErrorActionPreference = 'Continue'
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$app = Join-Path $root 'app'
$out = Join-Path $root ('.tmp\p7-18-' + (Get-Date).ToUniversalTime().ToString('yyyyMMdd-HHmmss'))
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\.local\bin;$env:Path"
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
function Reachable($url) { try { Invoke-WebRequest -UseBasicParsing -Uri $url -TimeoutSec 8 -Method Head | Out-Null; return $true } catch { return ($_.Exception.Response -ne $null) } }

# 1. Rete staccata
$gh = Reachable 'https://github.com'
$hf = Reachable 'https://huggingface.co'
Check 'rete staccata (GitHub e Hugging Face non raggiungibili)' (-not $gh -and -not $hf) "github $gh, huggingface $hf"
if ($gh -or $hf) { Write-Host 'Stacca la rete e rilancia.'; Finish }

# 2. Cartella della P7-17
if (-not $From) {
    $From = Get-ChildItem (Join-Path $root '.tmp') -Directory -Filter 'p7-17-*' | Sort-Object Name -Descending |
        Where-Object { Test-Path (Join-Path $_.FullName 'data\brain') } | Select-Object -First 1 -ExpandProperty FullName
}
Check 'cartella della P7-17 con il modello scaricato' ($From -and (Test-Path (Join-Path $From 'data'))) "$From"
if (-not $From) { Finish }
$report.from = $From
$dll = Get-ChildItem (Join-Path $root '.tmp\ort-cache\ort') -Recurse -Filter 'onnxruntime.dll' -ErrorAction SilentlyContinue | Select-Object -First 1
$dllOk = $dll -and (Get-FileHash $dll.FullName -Algorithm SHA256).Hash.ToLower() -eq 'cb2fa518b18356617f6f9f460c012501da2819ec7e5c1d80bd8f5de20492db0c'
Check 'onnxruntime.dll della P7-17 con l''impronta attesa' $dllOk "$($dll.FullName)"
if (-not $dllOk) { Finish }
$cmd = Get-Command claude.exe -ErrorAction SilentlyContinue | Select-Object -First 1
Check 'claude.exe trovato' ($null -ne $cmd) "$($cmd.Source)"
if (-not $cmd) { Finish }

# 3. Prova senza rete
Push-Location $app
cargo build -q --offline --locked --release -p plutonio-orchestrator --example p7_18
Check 'compilazione della prova senza rete' ($LASTEXITCODE -eq 0)
if ($LASTEXITCODE -ne 0) { Pop-Location; Finish }
& (Join-Path $app 'target\release\examples\p7_18.exe') $cmd.Source $From (Join-Path $out 'brain.json') $dll.FullName
$code = $LASTEXITCODE
Pop-Location
$t = Get-Content (Join-Path $out 'brain.json') -Raw -Encoding UTF8 | ConvertFrom-Json
Check 'controlli senza rete' ($code -eq 0) "$(@($t.checks | Where-Object { $_.ok }).Count)/$(@($t.checks).Count)"
Finish
