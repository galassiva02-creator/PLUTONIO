# P7-00 — Prova del modello locale per la ricerca per significato (Fase 7, tappa 7.0, blueprint §2 e §13).
# Richiede il «sì» scritto di Valerio: scarica circa 500 MB da internet (una volta) in una cartella di prova.
# Uso, dalla radice del repository:
#   powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\p7_00_windows.ps1
# Per ripetere la prova senza riscaricare, indicando la cartella di un tentativo precedente:
#   powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\p7_00_windows.ps1 -Reuse .tmp\p7-00-<ora>
# (i file vengono riletti e le impronte ricontrollate dalla prova).
# Che cosa fa:
#  1. scarica la libreria ufficiale ONNX Runtime 1.31.1 di Microsoft da GitHub (zip, circa 20 MB) e la estrae;
#  2. legge da Hugging Face la revisione attuale del modello intfloat/multilingual-e5-small (licenza MIT)
#     e scarica 5 file della cartella onnx/ a quella revisione (circa 490 MB);
#  3. annota dimensioni, impronte SHA-256 e host da cui arrivano davvero i file;
#  4. compila ed esegue la prova `plutonio-embed --example p7_00`: niente rete, 16 testi e 16 domande in italiano.
# Tutto resta in .tmp\p7-00-<ora>. Non installa nulla, non tocca Plutonio, i suoi dati, Claude Code o il sistema;
# non usa l'abbonamento; nessun account, nessuna credenziale.
param([string]$Reuse = '')
$ErrorActionPreference = 'Continue'
$ProgressPreference = 'SilentlyContinue'
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$app = Join-Path $root 'app'
$out = Join-Path $root ('.tmp\p7-00-' + (Get-Date).ToUniversalTime().ToString('yyyyMMdd-HHmmss'))
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
New-Item -ItemType Directory -Force -Path $out | Out-Null
$utf8 = New-Object System.Text.UTF8Encoding($false)
$report = [ordered]@{ started_at = (Get-Date).ToUniversalTime().ToString('o'); commit = (git -C $root rev-parse HEAD); checks = @(); downloads = @() }
$script:failed = 0
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
Add-Type -AssemblyName System.Net.Http
$http = New-Object System.Net.Http.HttpClient
$http.Timeout = [TimeSpan]::FromMinutes(20)
$http.DefaultRequestHeaders.UserAgent.ParseAdd('plutonio-p7-00')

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
# Scarica un URL (solo GET, HTTPS) in un file; annota l'host finale dopo i reindirizzamenti, dimensione e impronta.
function Download($url, $dest) {
    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $dest) | Out-Null
    $sw = [Diagnostics.Stopwatch]::StartNew()
    try {
        $resp = $http.GetAsync($url, [System.Net.Http.HttpCompletionOption]::ResponseHeadersRead).Result
        $final = $resp.RequestMessage.RequestUri
        if (-not $resp.IsSuccessStatusCode) { throw "HTTP $([int]$resp.StatusCode)" }
        if ($final.Scheme -ne 'https') { throw "reindirizzato a uno schema non https: $final" }
        $fs = [IO.File]::Create($dest)
        $resp.Content.ReadAsStreamAsync().Result.CopyTo($fs); $fs.Close()
        $d = [ordered]@{ url = $url; final_host = $final.Host; bytes = (Get-Item $dest).Length; sha256 = (Get-FileHash $dest -Algorithm SHA256).Hash.ToLower(); seconds = [math]::Round($sw.Elapsed.TotalSeconds, 1) }
    } catch {
        $d = [ordered]@{ url = $url; error = "$($_.Exception.Message) $($_.Exception.InnerException.Message)" }
    }
    $script:report.downloads += $d
    return $d
}

if ($Reuse) {
    $src = Resolve-Path (Join-Path $root $Reuse) -ErrorAction SilentlyContinue
    if (-not $src) { $src = Resolve-Path $Reuse -ErrorAction SilentlyContinue }
    Check 'cartella del tentativo precedente' ($null -ne $src) "$Reuse"
    if (-not $src) { Finish }
    $report.reused_from = "$src"
    $dll = Get-ChildItem (Join-Path $src 'ort') -Recurse -Filter 'onnxruntime.dll' | Select-Object -First 1
    Check 'onnxruntime.dll presente' ($null -ne $dll) "$($dll.FullName)"
    if (-not $dll) { Finish }
    $report.ort = [ordered]@{ version = '1.31.1'; dll_sha256 = (Get-FileHash $dll.FullName -Algorithm SHA256).Hash.ToLower(); dll_bytes = $dll.Length }
    $modelDir = Join-Path $src 'model'
    $rev = '614241f622f53c4eeff9890bdc4f31cfecc418b3'
    $report.model = [ordered]@{ repo = 'intfloat/multilingual-e5-small'; revision = $rev; license = 'MIT' }
} else {
# 1. ONNX Runtime ufficiale (Microsoft, licenza MIT)
$ortVer = '1.31.1'
$ortZip = Join-Path $out "onnxruntime-win-x64-$ortVer.zip"
$d = Download "https://github.com/microsoft/onnxruntime/releases/download/v$ortVer/onnxruntime-win-x64-$ortVer.zip" $ortZip
Check 'ONNX Runtime scaricato da GitHub' ($null -eq $d.error) "$($d.final_host) $($d.bytes) byte sha256 $($d.sha256) $($d.error)"
if ($d.error) { Finish }
Expand-Archive -Path $ortZip -DestinationPath (Join-Path $out 'ort') -Force
$dll = Get-ChildItem (Join-Path $out 'ort') -Recurse -Filter 'onnxruntime.dll' | Select-Object -First 1
Check 'onnxruntime.dll presente' ($null -ne $dll) "$($dll.FullName)"
if (-not $dll) { Finish }
$report.ort = [ordered]@{ version = $ortVer; dll_sha256 = (Get-FileHash $dll.FullName -Algorithm SHA256).Hash.ToLower(); dll_bytes = $dll.Length }
$lic = Get-ChildItem (Join-Path $out 'ort') -Recurse -Filter 'LICENSE*' | Select-Object -First 1
$report.ort.license_first_line = $(if ($lic) { (Get-Content $lic.FullName -TotalCount 1) } else { 'unknown' })

# 2. Revisione del modello
$repo = 'intfloat/multilingual-e5-small'
try {
    $meta = $http.GetStringAsync("https://huggingface.co/api/models/$repo/revision/main").Result | ConvertFrom-Json
    $rev = $meta.sha
} catch { $rev = $null }
$report.model = [ordered]@{ repo = $repo; revision = $rev; license = $(if ($meta) { "$($meta.cardData.license)" } else { 'unknown' }) }
Check 'revisione del modello letta da Hugging Face' ($rev -match '^[0-9a-f]{40}$') "$rev licenza $($report.model.license)"
if (-not $rev) { Finish }

# 3. File del modello alla revisione fissata
$modelDir = Join-Path $out 'model'
$ok = $true
foreach ($f in @('onnx/model.onnx', 'onnx/tokenizer.json', 'onnx/config.json', 'onnx/special_tokens_map.json', 'onnx/tokenizer_config.json')) {
    $d = Download "https://huggingface.co/$repo/resolve/$rev/$f" (Join-Path $modelDir ($f -replace '/', '\'))
    if ($d.error) { $ok = $false }
    Write-Host "   $f  $($d.bytes) byte  $($d.final_host)  $($d.error)"
}
Check 'file del modello scaricati' $ok
if (-not $ok) { Finish }
}

# 4. Prova senza rete
Push-Location $app
cargo build -q --locked --release -p plutonio-embed --example p7_00
Check 'compilazione della prova' ($LASTEXITCODE -eq 0)
if ($LASTEXITCODE -ne 0) { Pop-Location; Finish }
$res = Join-Path $out 'embed.json'
& (Join-Path $app 'target\release\examples\p7_00.exe') $modelDir $dll.FullName $res $rev
$code = $LASTEXITCODE
Pop-Location
$e = Get-Content $res -Raw -Encoding UTF8 | ConvertFrom-Json
$report.embed = $e.result
Check 'prova del modello (p7_00)' ($code -eq 0) "significato top3 $($e.result.semantic_top3)/16, parole top3 $($e.result.words_top3)/16, documenti $($e.result.passages_ms) ms"
Finish
