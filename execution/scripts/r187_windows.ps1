# R187 — controlli di «Ripristina» (Plutonio 1.8.7, specs/release-1.8.7-blueprint.md, D-69, T-155).
# Lo lancia Valerio in PowerShell, dalla radice del repository (su Vale-Lab dalla cartella dello zip). Non cambia nulla:
# legge soltanto Claude Code e la cartella dei dati di Plutonio. Risultati in .tmp\r187\<passo>-checks.json.
# Nessun passo usa l'abbonamento.
#
#   (dopo build_windows.ps1 e r18_windows.ps1 -Step update, con Plutonio 1.8.7 installato)
#   powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\r187_windows.ps1 -Step check
#   (Plutonio: Claude Code › Ripristina: guarda, chiudi Claude Code, scrivi RIPRISTINA, Ripristina)
#   powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\r187_windows.ps1 -Step after
#   (poi in Plutonio «Rimetti Plutonio» → «Prepara tutto», oppure «Rimetti com'era»)
#
# -Step check — fotografia di prima: plugin per elenco e ambito, elenchi, connettori, skill e cartelle personali.
# -Step after — T-155: restano solo i plugin @synced e @builtin; nessun elenco, connettore, skill, agente, comando,
#               regola, CLAUDE.md o hook; accesso e cronologia al loro posto; copia del ripristino con manifest.json
#               nei dati di Plutonio; Claude Code risponde.
param([Parameter(Mandatory = $true)][ValidateSet('check', 'after')][string]$Step)
$ErrorActionPreference = 'Continue'
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$out = Join-Path $root '.tmp\r187'
New-Item -ItemType Directory -Force -Path $out | Out-Null
$cfgDir = $(if ($env:CLAUDE_CONFIG_DIR) { $env:CLAUDE_CONFIG_DIR } else { Join-Path $env:USERPROFILE '.claude' })
$claudeJson = $(if ($env:CLAUDE_CONFIG_DIR) { Join-Path $env:CLAUDE_CONFIG_DIR '.claude.json' } else { Join-Path $env:USERPROFILE '.claude.json' })
$dataDir = Join-Path $env:LOCALAPPDATA 'dev.plutonio.app\data'
$report = [ordered]@{ step = $Step; started_at = (Get-Date).ToUniversalTime().ToString('o'); computer = $env:COMPUTERNAME; checks = @(); facts = [ordered]@{} }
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
function ClaudeExe { $c = Get-Command claude -ErrorAction SilentlyContinue; if ($c) { return $c.Source }; $p = Join-Path $env:USERPROFILE '.local\bin\claude.exe'; if (Test-Path $p) { return $p }; return $null }
function ReadJson($p) { if (Test-Path $p) { try { return (Get-Content -Raw -LiteralPath $p | ConvertFrom-Json) } catch { return $null } } else { return $null } }
function Keys($o) { if ($null -eq $o) { return @() }; return @($o.PSObject.Properties | ForEach-Object { $_.Name }) }
function Entries($d) { $p = Join-Path $cfgDir $d; if (Test-Path $p) { return @(Get-ChildItem -LiteralPath $p -Force | ForEach-Object { $_.Name }) } else { return @() } }

$exe = ClaudeExe
Check 'Claude Code trovato' ($null -ne $exe) $exe
if ($null -eq $exe) { Finish }
$ver = (& $exe --version 2>$null | Select-Object -First 1)
Check 'Claude Code risponde' ([bool]$ver) $ver

# Plugin (claude plugin list --json), divisi in «restano» (@synced, @builtin) e «da togliere».
$plugins = @()
try { $plugins = @((& $exe plugin list --json 2>$null | Out-String) | ConvertFrom-Json | ForEach-Object { $_ }) } catch { }
$keep = @($plugins | Where-Object { $_.id -match '@(synced|builtin)$' })
$other = @($plugins | Where-Object { $_.id -notmatch '@(synced|builtin)$' })
$markets = @()
try { $markets = @((& $exe plugin marketplace list --json 2>$null | Out-String) | ConvertFrom-Json | ForEach-Object { $_.name }) } catch { }
# L'elenco ufficiale di Anthropic lo rimette Claude Code a ogni avvio: resta, come @synced e @builtin.
$markets = @($markets | Where-Object { $_ -ne 'claude-plugins-official' })
$settings = ReadJson (Join-Path $cfgDir 'settings.json')
$cj = ReadJson $claudeJson
$mcpUser = Keys $cj.mcpServers
$mcpLocal = @()
if ($cj -and $cj.projects) { foreach ($p in $cj.projects.PSObject.Properties) { foreach ($n in (Keys $p.Value.mcpServers)) { $mcpLocal += "$n ($($p.Name))" } } }
$personal = [ordered]@{}
foreach ($d in @('skills', 'agents', 'commands', 'output-styles', 'rules')) { $personal[$d] = (Entries $d).Count }
$report.facts = [ordered]@{
    plugins_kept = @($keep | ForEach-Object { $_.id })
    plugins_other = @($other | ForEach-Object { "$($_.id) [$($_.scope)]" })
    plutonio_local = @($other | Where-Object { $_.id -like '*@plutonio-local' }).Count
    marketplaces = $markets
    marketplaces_only_in_settings = @((Keys $settings.extraKnownMarketplaces) | Where-Object { $markets -notcontains $_ -and $_ -ne 'claude-plugins-official' })
    connectors_user = $mcpUser
    connectors_projects = $mcpLocal
    personal = $personal
    claude_md = (Test-Path (Join-Path $cfgDir 'CLAUDE.md'))
    hooks = (Keys $settings.hooks)
}

if ($Step -eq 'check') {
    Write-Host ""
    Write-Host ("Plugin da togliere: {0} (di cui @plutonio-local: {1}); restano {2} da claude.ai o integrati" -f $other.Count, $report.facts.plutonio_local, $keep.Count)
    Write-Host ("Elenchi: {0}; connettori: {1} per tutti, {2} nei progetti; skill: {3}; hook: {4}" -f $markets.Count, $mcpUser.Count, $mcpLocal.Count, $personal['skills'], $report.facts.hooks.Count)
    Check 'Fotografia di Claude Code salvata (sola lettura)' $true
    Finish
}

# -Step after (T-155)
Check 'Restano solo i plugin di claude.ai e integrati' ($other.Count -eq 0) (($other | ForEach-Object { "$($_.id) [$($_.scope)]" }) -join ', ')
Check 'Nessun elenco di plugin' ($markets.Count -eq 0 -and $report.facts.marketplaces_only_in_settings.Count -eq 0) (($markets + $report.facts.marketplaces_only_in_settings) -join ', ')
Check 'Nessun connettore' ($mcpUser.Count -eq 0 -and $mcpLocal.Count -eq 0) (($mcpUser + $mcpLocal) -join ', ')
$left = @($personal.Keys | Where-Object { $personal[$_] -gt 0 })
Check 'Nessuna skill, agente, comando, stile o regola personale' ($left.Count -eq 0) ($left -join ', ')
Check 'Nessun CLAUDE.md personale' (-not $report.facts.claude_md)
Check 'Nessun hook nelle impostazioni' ($report.facts.hooks.Count -eq 0) ($report.facts.hooks -join ', ')
Check 'Cronologia delle chat al suo posto' (Test-Path (Join-Path $cfgDir 'projects')) (Join-Path $cfgDir 'projects')
$last = Get-ChildItem -LiteralPath (Join-Path $dataDir 'ripristino') -Directory -ErrorAction SilentlyContinue | Sort-Object Name -Descending | Select-Object -First 1
$manifest = $(if ($last) { ReadJson (Join-Path $last.FullName 'manifest.json') } else { $null })
$rep = $(if ($last) { ReadJson (Join-Path $last.FullName 'report.json') } else { $null })
Check 'Copia del ripristino nei dati di Plutonio' ($null -ne $manifest -and $manifest.kind -eq 'reset') $(if ($last) { $last.FullName } else { 'assente' })
Check 'Rapporto del ripristino senza voci non tolte' ($null -ne $rep -and $rep.ok -eq $true) $(if ($rep) { "rimaste: $(@($rep.remaining).Count)" } else { 'assente' })
Finish
