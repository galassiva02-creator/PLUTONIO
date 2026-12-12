# R14 — Plutonio 1.4.0 «Nuovo plugin plutonio» sul PC (specs/release-1.4-blueprint.md, T-82).
# Lo lancia Valerio in PowerShell, dalla radice del repository (la modalità automatica di Claude Code sul PC lo rifiuta).
# Sul PC niente commit né push. Controlli in .tmp\r14\<passo>-checks.json, righe PASS/FAIL come r13_windows.ps1.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\r14_windows.ps1 -Step update   (dopo build_windows.ps1, Plutonio chiuso)
#   powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\r14_windows.ps1 -Step after    (dopo «Ripara» e lo spegnimento di Ponytail)
#
# -Step update — come r13: conserva l'installatore precedente, copia di settings.json e impronte, installa la versione del
#            repository sopra (per utente, silenziosa), avvia l'app una volta, controlla i dati sulla copia.
# -Step after  — T-82: plugin «plutonio» 1.4.N installato, acceso e valido (claude plugin validate --strict); cartella con
#            nucleo entro 3.000 caratteri, tabelle per settore e sei agenti; regola corta presente; regole di Ponytail
#            negli agenti (se il plugin c'è) e plugin ponytail spento; connettore context7 registrato (solo il nome);
#            contatore dello spazio; settings.json cambiato solo in enabledPlugins (voci di pluginConfigs tolte con un
#            plugin disinstallato sono ammesse); dati integri sulla copia.
# Nessun passo usa l'abbonamento (niente «claude -p»): la prova guidata T-81 si fa a parte, col sì di Valerio.
param([Parameter(Mandatory = $true)][ValidateSet('update', 'after')][string]$Step)
$ErrorActionPreference = 'Continue'
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$app = Join-Path $root 'app'
$out = Join-Path $root '.tmp\r14'
New-Item -ItemType Directory -Force -Path $out | Out-Null
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
$dataDir = Join-Path $env:LOCALAPPDATA 'dev.plutonio.app\data'
$market = Join-Path $dataDir 'claude-marketplace'
$ver = (Get-Content (Join-Path $app 'desktop\tauri.conf.json') -Raw | ConvertFrom-Json).version
$cfgDir = $(if ($env:CLAUDE_CONFIG_DIR) { $env:CLAUDE_CONFIG_DIR } else { Join-Path $env:USERPROFILE '.claude' })
$report = [ordered]@{ step = $Step; started_at = (Get-Date).ToUniversalTime().ToString('o'); commit = (git -C $root rev-parse HEAD); data_dir = $dataDir; checks = @() }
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
function TreeHash($dir) {
    if (-not (Test-Path $dir)) { return 'assente' }
    $rows = Get-ChildItem $dir -Recurse -File -ErrorAction SilentlyContinue | Sort-Object FullName | ForEach-Object {
        $_.FullName.Substring($dir.Length).Replace('\', '/') + ' ' + (Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLower()
    }
    $bytes = [Text.Encoding]::UTF8.GetBytes(($rows -join "`n"))
    $sha = [Security.Cryptography.SHA256]::Create()
    return (($sha.ComputeHash($bytes) | ForEach-Object { $_.ToString('x2') }) -join '')
}
function InspectCopy($name) {
    $dst = Join-Path $out $name
    if (Test-Path $dst) { Remove-Item -Recurse -Force $dst }
    New-Item -ItemType Directory -Force -Path $dst | Out-Null
    foreach ($s in @('', '-wal')) {
        $src = Join-Path $dataDir "plutonio.db$s"
        if (Test-Path $src) { Copy-Item -LiteralPath $src -Destination (Join-Path $dst "plutonio.db$s") }
    }
    if (-not (Test-Path (Join-Path $dst 'plutonio.db'))) { return $null }
    Push-Location $app
    $text = (cargo run -q --locked --release -p plutonio-core --example db_inspect -- (Join-Path $dst 'plutonio.db') 2>$null | Select-Object -Last 1)
    Pop-Location
    try { return ($text | ConvertFrom-Json) } catch { return $null }
}
function UninstallEntry {
    Get-ChildItem 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall' -ErrorAction SilentlyContinue |
        ForEach-Object { Get-ItemProperty $_.PSPath } | Where-Object { $_.DisplayName -eq 'Plutonio' } | Select-Object -First 1
}
function InstalledExe($entry) {
    $dir = "$($entry.InstallLocation)".Trim('"')
    if (-not $dir) { $dir = Split-Path -Parent ("$($entry.UninstallString)".Trim('"')) }
    $exe = Get-ChildItem $dir -Filter '*.exe' -ErrorAction SilentlyContinue | Where-Object { $_.Name -notmatch 'uninstall' -and $_.Name -ne 'plutonio-mcp.exe' } | Select-Object -First 1
    return @{ dir = $dir; exe = $exe }
}
function RunApp($exePath, $seconds) {
    $p = Start-Process -FilePath $exePath -PassThru
    $sw = [Diagnostics.Stopwatch]::StartNew(); $window = $false
    while ($sw.ElapsedMilliseconds -lt 15000) { $p.Refresh(); if ($p.HasExited) { break }; if ($p.MainWindowHandle -ne 0) { $window = $true; break }; Start-Sleep -Milliseconds 50 }
    Start-Sleep -Seconds $seconds
    $p.Refresh(); $alive = -not $p.HasExited
    if ($alive) { [void]$p.CloseMainWindow(); if (-not $p.WaitForExit(8000)) { Stop-Process -Id $p.Id -Force } }
    Start-Sleep -Milliseconds 800
    return ($window -and $alive)
}
# Impronte dei file di Claude Code che Plutonio non deve cambiare (assenti = «assente»).
function ClaudeFingerprints {
    $files = [ordered]@{
        settings  = Join-Path $cfgDir 'settings.json'
        plugins   = Join-Path $cfgDir 'plugins\installed_plugins.json'
        markets   = Join-Path $cfgDir 'plugins\known_marketplaces.json'
        rule      = Join-Path $cfgDir 'rules\plutonio.md'
    }
    $h = [ordered]@{}
    foreach ($k in $files.Keys) { $h[$k] = FileHash $files[$k] }
    $h['plutonio_plugin'] = TreeHash (Join-Path $market 'plugins\plutonio')
    return $h
}


function ClaudeExe { $c = Get-Command claude -ErrorAction SilentlyContinue; if ($c) { return $c.Source }; $p = Join-Path $env:USERPROFILE '.local\bin\claude.exe'; if (Test-Path $p) { return $p }; return $null }
function Count($name) {
    $claude = ClaudeExe
    if (-not $claude) { Check 'Claude Code trovato' $false 'claude non è nel PATH'; return $null }
    $list = Join-Path $out "$name-plugin-list.json"
    & $claude plugin list --json 2>$null | Set-Content -Path $list -Encoding UTF8
    Check 'elenco dei plugin letto (claude plugin list --json)' ($LASTEXITCODE -eq 0) $list
    Push-Location $app
    $log = Join-Path $out "$name-build.log"
    cargo build --locked --release -p plutonio-ecosystem --example space_count *> $log
    $built = ($LASTEXITCODE -eq 0)
    Pop-Location
    Check 'prova space_count compilata' $built $log
    if (-not $built) { return $null }
    $rep = Join-Path $out "$name-report.json"
    $text = (& (Join-Path $app 'target\release\examples\space_count.exe') $list $cfgDir $rep 2>$null | Select-Object -Last 1)
    try { $s = $text | ConvertFrom-Json } catch { $s = $null }
    Check 'contatore calcolato' ($s -ne $null) ("stato {0}: {1} caratteri tagliati ({2} grezzi), {3} skill, {4} hook all'avvio, {5} proposte; dettagli in {6}" -f $s.status, $s.descriptions, $s.raw, $s.skills, $s.session_start, $s.proposals, $rep)
    return $s
}
function SettingsWithout($path) {
    if (-not (Test-Path $path)) { return $null }
    $j = Get-Content $path -Raw | ConvertFrom-Json
    $e = $j.enabledPlugins
    $j.PSObject.Properties.Remove('enabledPlugins')
    return @{ rest = ($j | ConvertTo-Json -Depth 20 -Compress); enabled = $e }
}

function ClaudeExe { $c = Get-Command claude -ErrorAction SilentlyContinue; if ($c) { return $c.Source }; $p = Join-Path $env:USERPROFILE '.local\bin\claude.exe'; if (Test-Path $p) { return $p }; return $null }
function Count($name) {
    $claude = ClaudeExe
    if (-not $claude) { Check 'Claude Code trovato' $false 'claude non è nel PATH'; return $null }
    $list = Join-Path $out "$name-plugin-list.json"
    & $claude plugin list --json 2>$null | Set-Content -Path $list -Encoding UTF8
    Check 'elenco dei plugin letto (claude plugin list --json)' ($LASTEXITCODE -eq 0) $list
    Push-Location $app
    $log = Join-Path $out "$name-build.log"
    cargo build --locked --release -p plutonio-ecosystem --example space_count *> $log
    $built = ($LASTEXITCODE -eq 0)
    Pop-Location
    Check 'prova space_count compilata' $built $log
    if (-not $built) { return $null }
    $rep = Join-Path $out "$name-report.json"
    $text = (& (Join-Path $app 'target\release\examples\space_count.exe') $list $cfgDir $rep 2>$null | Select-Object -Last 1)
    try { $s = $text | ConvertFrom-Json } catch { $s = $null }
    Check 'contatore calcolato' ($s -ne $null) ("stato {0}: {1} caratteri tagliati ({2} grezzi), {3} skill, {4} hook all'avvio, {5} proposte; dettagli in {6}" -f $s.status, $s.descriptions, $s.raw, $s.skills, $s.session_start, $s.proposals, $rep)
    return $s
}
if ($Step -eq 'update') {
    $nsis = Join-Path $app 'target\release\bundle\nsis'
    $installer = Get-ChildItem $nsis -Filter "*_${ver}_*-setup.exe" -ErrorAction SilentlyContinue | Select-Object -First 1
    if (-not $installer) { Check "installatore $ver presente" $false 'eseguire prima build_windows.ps1'; Finish }
    $report.installer = [ordered]@{ file = $installer.Name; sha256 = (FileHash $installer.FullName) }
    Check "installatore $ver presente" $true "$($installer.Name)"
    # Solo l'installatore della versione installata prima (quella in uso ora), non tutti.
    $prevVer = "$((UninstallEntry).DisplayVersion)"
    $rb = Join-Path $out 'rollback'
    $prev = Get-ChildItem $nsis -Filter "*_${prevVer}_*-setup.exe" -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($prev -and $prevVer -ne $ver) {
        New-Item -ItemType Directory -Force -Path $rb | Out-Null
        Copy-Item -LiteralPath $prev.FullName -Destination $rb -Force
        Check "installatore $prevVer conservato per tornare indietro" (Test-Path (Join-Path $rb $prev.Name)) "$rb\$($prev.Name)"
    } else {
        Check 'installatore precedente conservato per tornare indietro' $true "versione installata ${prevVer}: installatore non più nella cartella, si ricompila dal suo commit se serve"
    }
    if (@(Get-Process -Name 'plutonio-desktop' -ErrorAction SilentlyContinue).Count -gt 0) { Check 'Plutonio chiuso prima dell''aggiornamento' $false 'chiudere Plutonio e rilanciare'; Finish }
    Check 'Plutonio chiuso prima dell''aggiornamento' $true
    $fp = ClaudeFingerprints
    $report.claude_before = $fp
    $fp | ConvertTo-Json | Set-Content -Path (Join-Path $out 'claude-before-update.json') -Encoding UTF8
    $settings = Join-Path $cfgDir 'settings.json'
    if (Test-Path $settings) { Copy-Item -LiteralPath $settings -Destination (Join-Path $out 'settings-before-update.json') -Force }
    $before = InspectCopy 'prima'
    $report.before = $before
    Check 'dati integri prima dell''aggiornamento (sulla copia)' ($before -and $before.integrity_check -eq 'ok' -and $before.audit_intact -eq $true) "versione $($before.schema_version), $($before.components) componenti, $($before.projects) progetti"
    if (-not $before) { Finish }
    $p = Start-Process -FilePath $installer.FullName -ArgumentList '/S' -PassThru -Wait
    Check 'installazione silenziosa sopra la versione esistente' ($p.ExitCode -eq 0) "codice $($p.ExitCode)"
    $entry = UninstallEntry
    Check "tra le app installate compare Plutonio $ver" ($entry -and $entry.DisplayVersion -eq $ver) "$($entry.DisplayName) $($entry.DisplayVersion)"
    $inst = InstalledExe $entry
    Check 'avvio della nuova versione: finestra aperta' (RunApp $inst.exe.FullName 6) "$($inst.exe.FullName)"
    $after = InspectCopy 'dopo'
    $report.after = $after
    Check "schema ancora 9 (nessuna migrazione nella $ver)" ($after -and $after.schema_version -eq 9) "versione $($after.schema_version)"
    Check 'componenti e progetti conservati' ($after -and $after.components -eq $before.components -and $after.projects -eq $before.projects) "$($after.components) componenti, $($after.projects) progetti"
    Check 'registro conservato e catena intatta' ($after -and $after.audit_intact -eq $true -and $after.audit_events -ge $before.audit_events) "$($before.audit_events) -> $($after.audit_events) eventi"
    $now = ClaudeFingerprints
    Check 'Claude Code invariato dopo l''aggiornamento' (($now | ConvertTo-Json) -eq ($fp | ConvertTo-Json)) ''
    Finish
}

function SettingsRest($path) {
    if (-not (Test-Path $path)) { return $null }
    $j = Get-Content $path -Raw | ConvertFrom-Json
    $e = $j.enabledPlugins; $pc = $j.pluginConfigs
    $j.PSObject.Properties.Remove('enabledPlugins'); $j.PSObject.Properties.Remove('pluginConfigs')
    return @{ rest = ($j | ConvertTo-Json -Depth 20 -Compress); enabled = $e; configs = $pc }
}

if ($Step -eq 'after') {
    $claude = ClaudeExe
    if (-not $claude) { Check 'Claude Code trovato' $false 'claude non è nel PATH'; Finish }
    $report.count = Count 'after-count'
    $listFile = Join-Path $out 'after-count-plugin-list.json'
    # PowerShell 5.1 passa l'array JSON come un solo oggetto: lo si srotola con ForEach-Object (sul PC, 2026-12-12).
    $plugins = @(); try { $raw = (Get-Content $listFile -Raw | ConvertFrom-Json); $plugins = @($raw | ForEach-Object { $_ }) } catch { }
    $pl = $plugins | Where-Object { $_.id -eq 'plutonio@plutonio-local' } | Select-Object -First 1
    Check 'plugin plutonio installato' ([bool]$pl) $(if ($pl) { "versione $($pl.version), ambito $($pl.scope)" } else { 'non nell''elenco: premere «Ripara»' })
    Check 'plugin plutonio della linea 1.4 e acceso' ($pl -and "$($pl.version)" -like '1.4.*' -and $pl.enabled -eq $true) "$($pl.version) acceso=$($pl.enabled)"
    $dir = Join-Path $market 'plugins\plutonio'
    $val = (& $claude plugin validate $dir --strict 2>&1) -join ' '
    Check 'plugin plutonio valido (claude plugin validate --strict)' ($LASTEXITCODE -eq 0) $val.Substring(0, [Math]::Min(300, $val.Length))
    $core = Join-Path $dir 'skills\orchestratore\SKILL.md'
    $coreLen = $(if (Test-Path $core) { (Get-Content $core -Raw).Length } else { -1 })
    Check 'nucleo dell''orchestratore entro 3.000 caratteri' ($coreLen -gt 0 -and $coreLen -le 3000) "$coreLen caratteri"
    $refs = @(Get-ChildItem (Join-Path $dir 'skills\orchestratore\references') -Filter '*.md' -ErrorAction SilentlyContinue)
    Check 'tabelle per settore presenti' ($refs.Count -ge 2) (($refs | ForEach-Object { $_.Name }) -join ', ')
    $agents = @(Get-ChildItem (Join-Path $dir 'agents') -Filter '*.md' -ErrorAction SilentlyContinue | ForEach-Object { $_.BaseName } | Sort-Object)
    $want = @('debugger', 'frontend', 'pianificatore', 'revisore', 'ricercatore', 'sviluppatore')
    Check 'sei agenti (pianificatore, revisore, quattro specialisti)' ((($agents -join ',') -eq ($want -join ','))) ($agents -join ', ')
    $rule = Join-Path $cfgDir 'rules\plutonio.md'
    $ruleLen = $(if (Test-Path $rule) { (Get-Content $rule -Raw).Length } else { -1 })
    Check 'regola corta presente (entro 1.500 caratteri)' ($ruleLen -gt 0 -and $ruleLen -le 1500) "$ruleLen caratteri"
    $pony = $plugins | Where-Object { "$($_.id)" -like 'ponytail@*' } | Select-Object -First 1
    $dev = Join-Path $dir 'agents\sviluppatore.md'
    $hasRules = (Test-Path $dev) -and ((Get-Content $dev -Raw) -match 'Da Ponytail')
    if ($pony) {
        Check 'regole di Ponytail negli agenti sviluppatore e frontend' $hasRules ''
        Check 'plugin ponytail spento (V-2)' ($pony.enabled -eq $false) "$($pony.id) acceso=$($pony.enabled)"
    } else {
        Check 'Ponytail' $true 'plugin non installato: agenti senza le sue regole'
    }
    $cj = Join-Path (Split-Path -Parent $cfgDir) '.claude.json'
    if ($env:CLAUDE_CONFIG_DIR) { $cj = Join-Path $cfgDir '.claude.json' }
    $names = @(); try { $names = @((Get-Content $cj -Raw | ConvertFrom-Json).mcpServers.PSObject.Properties.Name) } catch { }
    Check 'connettore context7 registrato (solo il nome)' ($names -contains 'context7') "$($names.Count) connettori in ambito utente"
    $was = SettingsRest (Join-Path $out 'settings-before-update.json')
    $now = SettingsRest (Join-Path $cfgDir 'settings.json')
    if ($was -and $now) {
        Check 'settings.json: cambiati solo enabledPlugins e pluginConfigs' ($was.rest -eq $now.rest) ''
        $extra = @()
        if ($now.configs) { foreach ($p in $now.configs.PSObject.Properties) { if (($was.configs.($p.Name) | ConvertTo-Json -Depth 20 -Compress) -ne ($p.Value | ConvertTo-Json -Depth 20 -Compress)) { $extra += $p.Name } } }
        Check 'pluginConfigs: solo voci tolte, nessuna aggiunta o cambiata' ($extra.Count -eq 0) $(if ($extra.Count) { $extra -join ', ' } else { 'ok' })
        $changed = @()
        if ($now.enabled) { foreach ($p in $now.enabled.PSObject.Properties) { $old = $was.enabled.($p.Name); if ($old -ne $p.Value) { $changed += "$($p.Name): $old -> $($p.Value)" } } }
        $report.enabled_changes = $changed
        Check 'plugin accesi o spenti' $true $(if ($changed.Count) { $changed -join '; ' } else { 'nessuno' })
    } else {
        Check 'copia di settings.json di -Step update presente' $false (Join-Path $out 'settings-before-update.json')
    }
    $db = InspectCopy 'finale'
    $report.db_copy = $db
    Check 'dati integri (sulla copia)' ($db -and $db.integrity_check -eq 'ok' -and $db.audit_intact -eq $true) "$($db.components) componenti, $($db.audit_events) eventi nel registro"
    Finish
}
