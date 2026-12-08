# P5-16 — Prima installazione vera nel Claude Code di Valerio (Fase 5, tappa 5.6).
# Richiede il «sì» scritto di Valerio per questa prova: modifica la configurazione del suo Claude Code vero.
# Uso, dalla radice del repository, in due tempi:
#   powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\p5_16_windows.ps1 -Step install
#   (Valerio apre Claude Code, scrive /plugin e vede «plutonio-saluto-di-prova»)
#   powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\p5_16_windows.ps1 -Step remove
# Che cosa fa «install»:
#  1. trova `claude.exe`; annota l'impronta delle impostazioni (solo l'impronta, non il contenuto);
#  2. con dati di Plutonio di prova (.tmp\p5-16), prepara un plugin minuscolo con una sola skill di testo
#     («saluto-di-prova», nessun programma), lo approva nei dati di prova e lo installa nel Claude Code vero con i
#     comandi ufficiali: `claude plugin marketplace add` (cartella di Plutonio) e `claude plugin install … --scope user`;
#     prima fa una copia di sicurezza di settings.json dentro .tmp\p5-16;
#  3. controllo di salute.
# Che cosa fa «remove»:
#  1. `claude plugin uninstall` e `claude plugin marketplace remove`, cancellazione dei soli file di Plutonio;
#  2. controlla che le impostazioni siano equivalenti a prima. Claude Code riscrive il file a modo suo e può lasciare
#     le voci vuote `enabledPlugins: {}` ed `extraKnownMarketplaces: {}`: «equivalenti» vuol dire uguali a parte questo.
# Non usa l'abbonamento (nessuna chiamata al modello), non legge credenziali, non tocca i dati veri di Plutonio.
param([Parameter(Mandatory = $true)][ValidateSet('install', 'remove')][string]$Step)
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
$out = Join-Path $root '.tmp\p5-16'
$reportPath = Join-Path $out "report-$Step.json"
$work = Join-Path $out 'lavoro'
if ($Step -eq 'install' -and (Test-Path $out)) { Write-Host "Esiste già ${out}: se c'è un'installazione di prova in corso lancia prima -Step remove; altrimenti rinomina la cartella."; exit 1 }
if ($Step -eq 'remove' -and -not (Test-Path $work)) { Write-Host "Non c'è nessuna installazione di prova da rimuovere."; exit 1 }
New-Item -ItemType Directory -Force -Path $out | Out-Null
$report = [ordered]@{ test = "P5-16 $Step"; started_at = (Get-Date).ToUniversalTime().ToString('o'); commit = (git -C $root rev-parse HEAD); checks = @() }

$exe = FindClaude
$tool = BuildExample
$report.fingerprint_before = Fingerprint
$mode = $(if ($Step -eq 'install') { 'real-install' } else { 'real-remove' })
$json = Join-Path $out "passi-$Step.json"
& $tool $mode $exe $work $json
$code = $LASTEXITCODE
$c = Get-Content $json -Raw -Encoding UTF8 | ConvertFrom-Json
$report.steps = $c
$report.fingerprint_after = Fingerprint
if ($Step -eq 'install') {
    Check 'plugin di prova installato nel Claude Code vero' ($code -eq 0) "$($c.passed)/$($c.total)"
    if ($code -eq 0) {
        Write-Host ""
        Write-Host "ORA: apri Claude Code, scrivi /plugin e controlla che ci sia «plutonio-saluto-di-prova»."
        Write-Host "Poi torna qui e lancia lo stesso comando con -Step remove."
    } else {
        Write-Host ""
        Write-Host "Qualcosa non è andato: Plutonio ha provato a rimettere tutto come prima. Guarda il rapporto e lancia comunque -Step remove se il plugin risulta installato."
    }
} else {
    Check 'plugin di prova rimosso e impostazioni equivalenti a prima' ($code -eq 0) "$($c.passed)/$($c.total)"
}
Finish
