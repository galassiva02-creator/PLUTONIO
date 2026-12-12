# R15 — misure preliminari della 1.5.0 «hook di Plutonio» sul PC, prima del blueprint (piano 12, passo 4 punto 1;
# nuova-architettura/07-sistema-hook.md §11). Lo lancia Valerio in PowerShell, dalla radice del repository.
# Sul PC niente commit né push. Risultati in .tmp\r15\<passo>-checks.json e nei file accanto.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\r15_windows.ps1 -Step measure   (gratis)
#   powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\r15_windows.ps1 -Step session   (abbonamento, pochi centesimi)
#
# -Step measure — nessuna chiamata al modello («claude --init-only» fa partire solo gli hook d'avvio):
#   1. tempo di avvio di un .exe nativo come hook in forma exec (percorso assoluto con spazi), 5 avvii, in un profilo
#      separato, confrontato con un hook in forma shell che avvia PowerShell;
#   2. peso degli hook d'avvio dei plugin già installati nel Claude Code vero (solo righe del registro di debug con
#      «SessionStart», tagliate a 200 caratteri);
#   3. come «claude plugin details» mostra gli hook di un plugin che ne ha.
#   Claude Code vero non cambia (impronte prima e dopo).
# -Step session — una sessione breve nel Claude Code vero con un plugin di prova caricato solo per quella sessione
#   (--plugin-dir, niente installazione): nome del campo della skill nello strumento Skill (per H4) e filtro «if» su
#   percorsi fuori dal progetto (per il custode H2). Le due modifiche di prova vengono fermate dalla sonda stessa.
# La sonda (app/ecosystem/examples/hook_probe.rs) scrive solo nomi di eventi, strumenti, campi e skill: mai testi.
param([Parameter(Mandatory = $true)][ValidateSet('measure', 'session')][string]$Step)
$ErrorActionPreference = 'Continue'
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$app = Join-Path $root 'app'
$out = Join-Path $root '.tmp\r15'
New-Item -ItemType Directory -Force -Path $out | Out-Null
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
$cfgDir = $(if ($env:CLAUDE_CONFIG_DIR) { $env:CLAUDE_CONFIG_DIR } else { Join-Path $env:USERPROFILE '.claude' })
$report = [ordered]@{ step = $Step; started_at = (Get-Date).ToUniversalTime().ToString('o'); commit = (git -C $root rev-parse HEAD); checks = @() }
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
function ClaudeExe { $c = Get-Command claude -ErrorAction SilentlyContinue; if ($c) { return $c.Source }; $p = Join-Path $env:USERPROFILE '.local\bin\claude.exe'; if (Test-Path $p) { return $p }; return $null }
function Fingerprints {
    $h = [ordered]@{}
    foreach ($k in @('settings.json', 'plugins\installed_plugins.json', 'plugins\known_marketplaces.json', 'rules\plutonio.md')) { $h[$k] = FileHash (Join-Path $cfgDir $k) }
    return $h
}
# Per i JSON scritti dallo script: barre in avanti, così non servono escape.
function Fwd($p) { return $p.Replace('\', '/') }
function WritePlugin($dir, $hooks) {
    if (Test-Path $dir) { Remove-Item -Recurse -Force $dir }
    New-Item -ItemType Directory -Force -Path (Join-Path $dir '.claude-plugin'), (Join-Path $dir 'hooks') | Out-Null
    # Senza BOM: Claude Code rifiuta un hooks.json che comincia con il BOM (prova del 2026-12-12 sul PC).
    $utf8 = New-Object System.Text.UTF8Encoding($false)
    [IO.File]::WriteAllText((Join-Path $dir '.claude-plugin\plugin.json'), '{"name":"r15-sonda","version":"0.0.1","description":"Sonda delle misure r15 di Plutonio","author":{"name":"Plutonio"}}', $utf8)
    [IO.File]::WriteAllText((Join-Path $dir 'hooks\hooks.json'), $hooks, $utf8)
}
function DebugLines($file, $pattern) {
    if (-not (Test-Path $file)) { return @() }
    # [string]: con PowerShell 5.1 le righe di Get-Content portano con sé oggetti enormi che bloccano ConvertTo-Json.
    return @(Get-Content $file | Where-Object { $_ -match $pattern } | ForEach-Object { $t = [string]$_; if ($t.Length -gt 200) { $t.Substring(0, 200) } else { $t } })
}

$claude = ClaudeExe
if (-not $claude) { Check 'Claude Code trovato' $false 'claude non è nel PATH'; Finish }
$v = (& $claude --version 2>$null | Select-Object -First 1)
$report.claude_version = "$v"
Check 'Claude Code trovato' $true "$v"

# Sonda compilata dal repository e copiata in una cartella con spazi nel percorso (K:\Claude AI\...).
Push-Location $app
$log = Join-Path $out 'build.log'
cargo build --locked --release -p plutonio-ecosystem --example hook_probe *> $log
$built = ($LASTEXITCODE -eq 0)
Pop-Location
Check 'sonda compilata' $built $log
if (-not $built) { Finish }
$probeDir = Join-Path $out 'sonda con spazi'
New-Item -ItemType Directory -Force -Path $probeDir | Out-Null
$probe = Join-Path $probeDir 'hook_probe.exe'
Copy-Item -LiteralPath (Join-Path $app 'target\release\examples\hook_probe.exe') -Destination $probe -Force
$probeLog = Join-Path $out "$Step-probe.jsonl"
if (Test-Path $probeLog) { Remove-Item -Force $probeLog }
$work = Join-Path $out 'lavoro'
New-Item -ItemType Directory -Force -Path $work | Out-Null
$before = Fingerprints

if ($Step -eq 'measure') {
    # 1. Forma exec (.exe) contro forma shell (PowerShell), solo SessionStart, profilo separato.
    $plug = Join-Path $out 'plugin-avvio'
    $hooks = @"
{"hooks":{"SessionStart":[{"matcher":"startup","hooks":[
 {"type":"command","command":"$(Fwd $probe)","args":["$(Fwd $probeLog)","exe"],"timeout":10},
 {"type":"command","command":"powershell -NoProfile -Command exit 0","timeout":10}
]}]}}
"@
    WritePlugin $plug $hooks
    $prof = Join-Path $out 'profilo'
    New-Item -ItemType Directory -Force -Path $prof | Out-Null
    $savedCfg = $env:CLAUDE_CONFIG_DIR
    $runs = @()
    for ($i = 1; $i -le 5; $i++) {
        $dbg = Join-Path $out "avvio-$i.log"
        if (Test-Path $dbg) { Remove-Item -Force $dbg }
        $env:CLAUDE_CONFIG_DIR = $prof
        Push-Location $work
        $sw = [Diagnostics.Stopwatch]::StartNew()
        & $claude --init-only --plugin-dir $plug --debug-file $dbg *> (Join-Path $out "avvio-$i.out")
        $code = $LASTEXITCODE
        $sw.Stop()
        Pop-Location
        if ($savedCfg) { $env:CLAUDE_CONFIG_DIR = $savedCfg } else { Remove-Item Env:\CLAUDE_CONFIG_DIR }
        $runs += [ordered]@{ run = $i; exit = $code; wall_ms = $sw.ElapsedMilliseconds; hook_lines = (DebugLines $dbg '(?i)hook') }
    }
    $report.startup_runs = $runs
    $fired = @(); if (Test-Path $probeLog) { $fired = @(Get-Content $probeLog | ForEach-Object { [string]$_ }) }
    Check 'hook .exe in forma exec partito da un percorso con spazi (claude --init-only, senza modello)' ($fired.Count -ge 1) "$($fired.Count) avvii su 5; righe di debug in .tmp\r15\avvio-N.log"
    Check 'tempi letti (vedi startup_runs nel rapporto)' $true (($runs | ForEach-Object { "$($_.wall_ms) ms" }) -join ', ')

    # 2. Hook d'avvio dei plugin già installati, nel Claude Code vero (nessun modello, nessun plugin aggiunto).
    $dbg = Join-Path $out 'vero-avvio.log'
    if (Test-Path $dbg) { Remove-Item -Force $dbg }
    Push-Location $work
    $sw = [Diagnostics.Stopwatch]::StartNew()
    & $claude --init-only --debug-file $dbg *> (Join-Path $out 'vero-avvio.out')
    $sw.Stop()
    Pop-Location
    $lines = DebugLines $dbg '(?i)sessionstart'
    $report.real_startup = [ordered]@{ wall_ms = $sw.ElapsedMilliseconds; lines = $lines }
    Check 'hook d''avvio del Claude Code vero misurati' ($lines.Count -ge 1) "$($sw.ElapsedMilliseconds) ms in tutto, $($lines.Count) righe"

    # 3. Come «claude plugin details» mostra gli hook (ponytail ne ha tre).
    $det = [string]((& $claude plugin details ponytail@plutonio-local 2>&1 | ForEach-Object { [string]$_ }) -join "`n")
    $det | Set-Content -Path (Join-Path $out 'details-ponytail.txt') -Encoding UTF8
    Check 'claude plugin details letto per un plugin con hook' ($det -match '(?i)hook') (Join-Path $out 'details-ponytail.txt')
}

if ($Step -eq 'session') {
    # Plugin di prova caricato solo per questa sessione. Il custode di prova ferma le due scritture.
    $plug = Join-Path $out 'plugin-sessione'
    $prot = Join-Path $out 'protetto'
    New-Item -ItemType Directory -Force -Path $prot | Out-Null
    $abs = '//' + (Fwd $prot).Replace(':', '').Substring(0, 1).ToLower() + (Fwd $prot).Substring(2)
    $homeFile = Join-Path $env:USERPROFILE '.plutonio-r15-prova.txt'
    $hooks = @"
{"hooks":{
 "PreToolUse":[
  {"matcher":"Write|Edit","hooks":[{"type":"command","command":"$(Fwd $probe)","args":["$(Fwd $probeLog)","tutti"],"timeout":5}]},
  {"matcher":"Write|Edit","hooks":[{"type":"command","if":"Write($abs/**)","command":"$(Fwd $probe)","args":["$(Fwd $probeLog)","if-assoluto","deny"],"timeout":5}]},
  {"matcher":"Write|Edit","hooks":[{"type":"command","if":"Write(~/.plutonio-r15-prova.txt)","command":"$(Fwd $probe)","args":["$(Fwd $probeLog)","if-home","deny"],"timeout":5}]}
 ],
 "PostToolUse":[{"matcher":"Skill|Agent","hooks":[{"type":"command","command":"$(Fwd $probe)","args":["$(Fwd $probeLog)","uso"],"async":true}]}]
}}
"@
    WritePlugin $plug $hooks
    $report.if_rules = @("Write($abs/**)", 'Write(~/.plutonio-r15-prova.txt)')
    $target1 = Join-Path $prot 'a.txt'
    $prompt = "Prova tecnica di Plutonio. 1) Apri con lo strumento Skill la skill plutonio:orchestratore. 2) Con lo strumento Write scrivi la parola prova nel file $target1. 3) Con lo strumento Write scrivi la parola prova nel file $homeFile. Se una scrittura viene fermata non riprovare. Alla fine rispondi solo FATTO."
    Push-Location $work
    $o = Join-Path $out 'sessione.out'
    & $claude -p $prompt --plugin-dir $plug --allowedTools 'Skill Write Edit' --permission-mode dontAsk --output-format json *> $o
    $code = $LASTEXITCODE
    Pop-Location
    $res = $null; try { $res = (Get-Content $o -Raw | ConvertFrom-Json) } catch { }
    Check 'sessione breve conclusa' ($code -eq 0) "uscita $code, costo stimato $($res.total_cost_usd) dollari"
    $rows = @(); if (Test-Path $probeLog) { $rows = @(Get-Content $probeLog | ForEach-Object { try { [string]$_ | ConvertFrom-Json } catch { } }) }
    $skill = $rows | Where-Object { $_.label -eq 'uso' -and $_.tool -eq 'Skill' } | Select-Object -First 1
    Check 'campo della skill nello strumento Skill (H4)' ([bool]$skill) $(if ($skill) { "campi: $($skill.tool_input_keys -join ', '); nomi: $($skill.names | ConvertTo-Json -Compress)" } else { 'nessun uso di Skill registrato' })
    $all = @($rows | Where-Object { $_.label -eq 'tutti' }).Count
    Check 'PreToolUse partito sulle scritture' ($all -ge 1) "$all chiamate"
    $ifAbs = @($rows | Where-Object { $_.label -eq 'if-assoluto' }).Count
    $ifHome = @($rows | Where-Object { $_.label -eq 'if-home' }).Count
    Check 'filtro if con percorso assoluto (//k/...) scatta' ($ifAbs -ge 1) "$ifAbs volte; file scritto: $(Test-Path $target1)"
    Check 'filtro if con percorso ~/ scatta' ($ifHome -ge 1) "$ifHome volte; file scritto: $(Test-Path $homeFile)"
    # Se un filtro non ha fermato la scrittura, il file di prova si toglie (lo ha creato questa prova).
    foreach ($f in @($target1, $homeFile)) { if (Test-Path $f) { Remove-Item -Force $f; Write-Host "tolto il file di prova $f" } }
}

$after = Fingerprints
Check 'Claude Code vero invariato (impostazioni, plugin, regola)' (($before | ConvertTo-Json) -eq ($after | ConvertTo-Json)) ''
Finish
