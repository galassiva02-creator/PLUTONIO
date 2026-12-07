# P8-16 — Automazioni vere sul PC (Fase 8, tappa 8.7, blueprint §11). In due passi, ognuno col «sì» scritto di Valerio.
# Uso, dalla radice del repository:
#   powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\p8_16_windows.ps1
#     con la rete: copia i dati di Plutonio in .tmp\p8-16-<ora>\data, crea un progetto di prova (una pagina HTML), fa un
#     compito vero di sola lettura con Claude Code (abbonamento), poi lo stesso compito come automazione ricorrente con
#     tetto 0,5 $ a esecuzione e 2 $ al mese, e il controllo degli aggiornamenti delle sorgenti GitHub (sola lettura).
#     Stima: sotto 0,5 $ in tutto.
#   powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\p8_16_windows.ps1 -Offline
#     a rete staccata (Wi-Fi spento o cavo tolto), sulla stessa cartella: il compito ricorrente deve fermarsi subito con
#     «manca la connessione», il controllo delle sorgenti deve fallire con un messaggio, niente si deve bloccare.
# Non installa nulla, non modifica impostazioni di Claude Code, non tocca i dati veri di Plutonio né progetti veri.
param([switch]$Offline, [string]$From)
. (Join-Path $PSScriptRoot 'p8_common.ps1')
$out = Join-Path $root ('.tmp\p8-16-' + $(if ($Offline) { 'offline-' } else { '' }) + (Get-Date).ToUniversalTime().ToString('yyyyMMdd-HHmmss'))
New-Item -ItemType Directory -Force -Path $out | Out-Null
function Fingerprint {
    $base = Join-Path $env:USERPROFILE '.claude'
    $fp = [ordered]@{}
    foreach ($f in @('settings.json', 'settings.local.json', 'plugins\installed_plugins.json', 'plugins\known_marketplaces.json')) {
        $p = Join-Path $base $f
        $fp[$f] = $(if (Test-Path $p) { (Get-FileHash $p -Algorithm SHA256).Hash } else { 'absent' })
    }
    return $fp
}
function Reachable($url) { try { Invoke-WebRequest -UseBasicParsing -Uri $url -TimeoutSec 8 -Method Head | Out-Null; return $true } catch { return ($_.Exception.Response -ne $null) } }

$cmd = Get-Command claude.exe -ErrorAction SilentlyContinue | Select-Object -First 1
Check 'claude.exe trovato' ($null -ne $cmd) "$($cmd.Source)"
if (-not $cmd) { Finish }
$exeClaude = $cmd.Source

if ($Offline) {
    $gh = Reachable 'https://github.com'
    Check 'rete staccata (GitHub non raggiungibile)' (-not $gh) "github $gh"
    if ($gh) { Write-Host 'Stacca la rete e rilancia.'; Finish }
    if (-not $From) {
        $From = Get-ChildItem (Join-Path $root '.tmp') -Directory -Filter 'p8-16-2*' | Sort-Object Name -Descending |
            Where-Object { Test-Path (Join-Path $_.FullName 'state.json') } | Select-Object -First 1 -ExpandProperty FullName
    }
    Check 'cartella della P8-16 con le automazioni di prova' ($From -and (Test-Path (Join-Path $From 'state.json'))) "$From"
    if (-not $From) { Finish }
    $report.from = $From
    $exe = BuildExample $true
    if ($script:failed -gt 0) { Finish }
    $t = Step $exe 'controlli senza rete' (Join-Path $out 'automation.json') @('automation-offline', $exeClaude, $From, (Join-Path $out 'automation.json'))
    $report.seconds = $t.seconds
    Finish
}

$report.claude_version = "$(& $exeClaude -v)".Trim()
try { $aj = (& $exeClaude auth status) | ConvertFrom-Json } catch { $aj = $null }
$report.auth = [ordered]@{ loggedIn = $aj.loggedIn; authMethod = $aj.authMethod }
Check 'accesso con abbonamento (authMethod claude.ai)' ($aj.authMethod -eq 'claude.ai') "$($aj.authMethod)"
if ($aj.authMethod -ne 'claude.ai') { Finish }
$report.data = CopyData (Join-Path $out 'data')
$exe = BuildExample $false
if ($script:failed -gt 0) { Finish }
$before = Fingerprint
$t = Step $exe 'controlli delle automazioni' (Join-Path $out 'automation.json') @('automation', $exeClaude, $out, (Join-Path $out 'automation.json'))
$report.cost_usd_estimate = $t.cost_usd_estimate
$report.minutes = $t.minutes
$after = Fingerprint
Check 'profilo vero di Claude Code invariato (plugin e impostazioni)' (($before | ConvertTo-Json) -eq ($after | ConvertTo-Json))
Finish
