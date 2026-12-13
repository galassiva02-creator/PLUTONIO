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
#
# Versione 1.5.0 (specs/release-1.5-blueprint.md §10 punto 7, T-92), in quest'ordine:
#   -Step update — dopo build_windows.ps1, Plutonio chiuso: come r14 (installatore precedente conservato, copia di
#                  settings.json, installazione silenziosa, avvio, dati sulla copia) e in più plutonio-hook.exe installato.
#   (poi «Ripara» in Plutonio: genera e installa plutonio-hooks e aggiunge le regole di permesso)
#   -Step v2     — scelta V-2 approvata: disinstalla superpowers e gstack, spegne security-guidance e impeccable
#                  (copia di settings.json prima; agisce solo sulle voci trovate).
#   -Step rtk    — scelta V-1 approvata: copia di settings.json e CLAUDE.md, «winget install rtk-ai.rtk» se manca,
#                  «rtk init -g --dry-run» mostrato, poi «rtk init -g» (risposte: No alla telemetria e al proxy).
#   (poi chiudere e riaprire Claude Code, e nella scheda Hook di Plutonio accettare RTK)
#   -Step after  — T-92: plutonio-hooks 1.5.N installato, acceso e valido; H1 parte con «claude --init-only» (senza modello)
#                  in meno di 100 ms; il custode chiede conferma su un file di Plutonio e blocca una cancellazione della
#                  cartella dati (mai «allow»); regole di permesso presenti; V-2 applicata; settings.json cambiato solo in
#                  enabledPlugins, pluginConfigs, permissions e hooks; dati integri sulla copia. Nessun passo usa l'abbonamento.
param([Parameter(Mandatory = $true)][ValidateSet('measure', 'session', 'update', 'v2', 'rtk', 'after')][string]$Step)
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
# ---------------------------------------------------------------- 1.5.0: update, v2, rtk, after
$dataDir = Join-Path $env:LOCALAPPDATA 'dev.plutonio.app\data'
$market = Join-Path $dataDir 'claude-marketplace'
$ver = (Get-Content (Join-Path $app 'desktop\tauri.conf.json') -Raw | ConvertFrom-Json).version
function InspectCopy($name) {
    $dst = Join-Path $out $name
    if (Test-Path $dst) { Remove-Item -Recurse -Force $dst }
    New-Item -ItemType Directory -Force -Path $dst | Out-Null
    foreach ($s in @('', '-wal')) { $src = Join-Path $dataDir "plutonio.db$s"; if (Test-Path $src) { Copy-Item -LiteralPath $src -Destination (Join-Path $dst "plutonio.db$s") } }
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
function InstallDir($entry) {
    $dir = "$($entry.InstallLocation)".Trim('"')
    if (-not $dir) { $dir = Split-Path -Parent ("$($entry.UninstallString)".Trim('"')) }
    return $dir
}
function AppExe($dir) {
    return (Get-ChildItem $dir -Filter '*.exe' -ErrorAction SilentlyContinue | Where-Object { $_.Name -notmatch 'uninstall' -and $_.Name -notin @('plutonio-mcp.exe', 'plutonio-hook.exe') } | Select-Object -First 1)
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
function PluginList {
    $claude = ClaudeExe
    $file = Join-Path $out "$Step-plugin-list.json"
    & $claude plugin list --json 2>$null | Set-Content -Path $file -Encoding UTF8
    # PowerShell 5.1 passa l'array JSON come un solo oggetto: lo si srotola con ForEach-Object.
    try { return @((Get-Content $file -Raw | ConvertFrom-Json) | ForEach-Object { $_ }) } catch { return @() }
}
function SaveSettings($name) {
    $s = Join-Path $cfgDir 'settings.json'
    if (Test-Path $s) { Copy-Item -LiteralPath $s -Destination (Join-Path $out $name) -Force; return $true }
    return $false
}
function Canon($v) {
    if ($v -is [System.Management.Automation.PSCustomObject]) { $o = [ordered]@{}; foreach ($n in ($v.PSObject.Properties.Name | Sort-Object)) { $o[$n] = Canon $v.$n }; return [pscustomobject]$o }
    if ($v -is [System.Collections.IEnumerable] -and $v -isnot [string]) { return ,@($v | ForEach-Object { Canon $_ }) }
    return $v
}
# settings.json senza le chiavi che la 1.5.0 può cambiare (ordine delle chiavi ignorato).
function SettingsRest($path) {
    if (-not (Test-Path $path)) { return $null }
    $j = Get-Content $path -Raw | ConvertFrom-Json
    foreach ($k in @('enabledPlugins', 'pluginConfigs', 'permissions', 'hooks')) { $j.PSObject.Properties.Remove($k) }
    return ((Canon $j) | ConvertTo-Json -Depth 20 -Compress)
}
function HookExe {
    $e = UninstallEntry
    if (-not $e) { return $null }
    $x = Join-Path (InstallDir $e) 'plutonio-hook.exe'
    if (Test-Path $x) { return $x } else { return $null }
}
function RunHook($exe, $hook, $json) {
    $psi = New-Object Diagnostics.ProcessStartInfo
    $psi.FileName = $exe; $psi.Arguments = "run $hook --data `"$dataDir`""
    $psi.RedirectStandardInput = $true; $psi.RedirectStandardOutput = $true; $psi.UseShellExecute = $false; $psi.CreateNoWindow = $true
    $psi.StandardOutputEncoding = [Text.Encoding]::UTF8
    $p = [Diagnostics.Process]::Start($psi)
    $w = New-Object IO.StreamWriter($p.StandardInput.BaseStream, (New-Object Text.UTF8Encoding($false)))
    $w.Write($json); $w.Close()
    $o = $p.StandardOutput.ReadToEnd(); $p.WaitForExit(10000) | Out-Null
    return $o
}

if ($Step -eq 'update') {
    $nsis = Join-Path $app 'target\release\bundle\nsis'
    $installer = Get-ChildItem $nsis -Filter "*_${ver}_*-setup.exe" -ErrorAction SilentlyContinue | Select-Object -First 1
    if (-not $installer) { Check "installatore $ver presente" $false 'eseguire prima build_windows.ps1'; Finish }
    $report.installer = [ordered]@{ file = $installer.Name; sha256 = (FileHash $installer.FullName) }
    Check "installatore $ver presente" $true "$($installer.Name)"
    $prevVer = "$((UninstallEntry).DisplayVersion)"
    $rb = Join-Path $out 'rollback'
    $prev = Get-ChildItem $nsis -Filter "*_${prevVer}_*-setup.exe" -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($prev -and $prevVer -ne $ver) {
        New-Item -ItemType Directory -Force -Path $rb | Out-Null
        Copy-Item -LiteralPath $prev.FullName -Destination $rb -Force
        Check "installatore $prevVer conservato per tornare indietro" (Test-Path (Join-Path $rb $prev.Name)) "$rb\$($prev.Name)"
    } else {
        Check 'installatore precedente conservato per tornare indietro' $true "versione installata ${prevVer}: si ricompila dal suo commit se serve"
    }
    if (@(Get-Process -Name 'plutonio-desktop' -ErrorAction SilentlyContinue).Count -gt 0) { Check 'Plutonio chiuso prima dell''aggiornamento' $false 'chiudere Plutonio e rilanciare'; Finish }
    Check 'Plutonio chiuso prima dell''aggiornamento' $true
    Check 'copia di settings.json' (SaveSettings 'settings-before-update.json') (Join-Path $out 'settings-before-update.json')
    $before = InspectCopy 'prima'
    $report.before = $before
    Check 'dati integri prima dell''aggiornamento (sulla copia)' ($before -and $before.integrity_check -eq 'ok' -and $before.audit_intact -eq $true) "versione $($before.schema_version), $($before.components) componenti, $($before.projects) progetti"
    if (-not $before) { Finish }
    $fpBefore = Fingerprints
    $p = Start-Process -FilePath $installer.FullName -ArgumentList '/S' -PassThru -Wait
    Check 'installazione silenziosa sopra la versione esistente' ($p.ExitCode -eq 0) "codice $($p.ExitCode)"
    $entry = UninstallEntry
    Check "tra le app installate compare Plutonio $ver" ($entry -and $entry.DisplayVersion -eq $ver) "$($entry.DisplayName) $($entry.DisplayVersion)"
    $dir = InstallDir $entry
    $hx = Join-Path $dir 'plutonio-hook.exe'
    Check 'plutonio-hook.exe installato con l''app' (Test-Path $hx) $hx
    if (Test-Path $hx) { $v = (& $hx --version 2>$null) -join ' '; Check 'plutonio-hook.exe risponde' ($LASTEXITCODE -eq 0) $v }
    Check 'avvio della nuova versione: finestra aperta' (RunApp (AppExe $dir).FullName 6) "$((AppExe $dir).FullName)"
    $after = InspectCopy 'dopo'
    $report.after = $after
    Check "schema ancora 9 (nessuna migrazione nella $ver)" ($after -and $after.schema_version -eq 9) "versione $($after.schema_version)"
    Check 'componenti e progetti conservati' ($after -and $after.components -eq $before.components -and $after.projects -eq $before.projects) "$($after.components) componenti, $($after.projects) progetti"
    Check 'registro conservato e catena intatta' ($after -and $after.audit_intact -eq $true -and $after.audit_events -ge $before.audit_events) "$($before.audit_events) -> $($after.audit_events) eventi"
    Check 'Claude Code invariato dopo l''aggiornamento' (((Fingerprints) | ConvertTo-Json) -eq ($fpBefore | ConvertTo-Json)) ''
    Finish
}

if ($Step -eq 'v2') {
    $claude = ClaudeExe
    if (-not $claude) { Check 'Claude Code trovato' $false 'claude non è nel PATH'; Finish }
    Check 'copia di settings.json' (SaveSettings 'settings-before-v2.json') (Join-Path $out 'settings-before-v2.json')
    $plugins = PluginList
    foreach ($name in @('superpowers', 'gstack')) {
        $found = @($plugins | Where-Object { "$($_.id)".Split('@')[0] -eq $name })
        if ($found.Count -eq 0) { Check "$name disinstallato" $true 'non installato'; continue }
        foreach ($p in $found) {
            $o = (& $claude plugin uninstall $p.id --scope $p.scope 2>&1) -join ' '
            Check "$($p.id) disinstallato (ambito $($p.scope))" ($LASTEXITCODE -eq 0) $o.Substring(0, [Math]::Min(200, $o.Length))
        }
    }
    foreach ($name in @('security-guidance', 'impeccable')) {
        $found = @($plugins | Where-Object { "$($_.id)".Split('@')[0] -eq $name -and $_.enabled -eq $true })
        if ($found.Count -eq 0) { Check "$name spento" $true 'già spento o non installato'; continue }
        foreach ($p in $found) {
            $o = (& $claude plugin disable $p.id --scope $p.scope 2>&1) -join ' '
            Check "$($p.id) spento (ambito $($p.scope))" ($LASTEXITCODE -eq 0) $o.Substring(0, [Math]::Min(200, $o.Length))
        }
    }
    Write-Host ''; Write-Host 'Per tornare indietro: claude plugin install <nome@elenco> oppure claude plugin enable <nome@elenco>.'
    Finish
}

if ($Step -eq 'rtk') {
    $bk = Join-Path $out 'rtk-backup'
    New-Item -ItemType Directory -Force -Path $bk | Out-Null
    foreach ($f in @('settings.json', 'CLAUDE.md')) {
        $src = Join-Path $cfgDir $f
        if (Test-Path $src) { Copy-Item -LiteralPath $src -Destination (Join-Path $bk $f) -Force; Check "copia di $f" $true (Join-Path $bk $f) } else { Check "copia di $f" $true 'file assente' }
    }
    $rtk = Get-Command rtk -ErrorAction SilentlyContinue
    if (-not $rtk) {
        Write-Host 'Installo RTK con winget (rtk-ai.rtk): se winget chiede di accettare i termini, rispondi Y.'
        winget install --id rtk-ai.rtk --exact --source winget
        $env:Path = [Environment]::GetEnvironmentVariable('Path', 'User') + ';' + [Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' + $env:Path
        $rtk = Get-Command rtk -ErrorAction SilentlyContinue
    }
    Check 'RTK installato' ([bool]$rtk) $(if ($rtk) { "$($rtk.Source) $((& rtk --version 2>$null) -join ' ')" } else { 'rtk non trovato dopo winget: riaprire PowerShell e rilanciare' })
    if (-not $rtk) { Finish }
    Write-Host ''; Write-Host 'Che cosa farà «rtk init -g» (prova, nessun file cambiato):'
    & rtk init -g --dry-run
    Write-Host ''; Write-Host 'Ora «rtk init -g». Alle domande su telemetria e proxy rispondi NO.'
    & rtk init -g
    Check 'rtk init -g eseguito' ($LASTEXITCODE -eq 0) "codice $LASTEXITCODE"
    $s = Join-Path $cfgDir 'settings.json'
    $hasHook = (Test-Path $s) -and ((Get-Content $s -Raw) -match 'rtk')
    Check 'hook di RTK in settings.json' $hasHook ''
    Check 'settings.json cambiato solo in hooks e permessi' ((SettingsRest (Join-Path $bk 'settings.json')) -eq (SettingsRest $s)) ''
    $c0 = $(if (Test-Path (Join-Path $bk 'CLAUDE.md')) { (Get-Content (Join-Path $bk 'CLAUDE.md') -Raw).Length } else { 0 })
    $c1 = $(if (Test-Path (Join-Path $cfgDir 'CLAUDE.md')) { (Get-Content (Join-Path $cfgDir 'CLAUDE.md') -Raw).Length } else { 0 })
    Check 'CLAUDE.md personale' $true "$c0 -> $c1 caratteri"
    Write-Host ''; Write-Host "Per tornare indietro: rtk init -g --uninstall, poi rimettere i file da $bk."
    Finish
}

if ($Step -eq 'after') {
    $claude = ClaudeExe
    if (-not $claude) { Check 'Claude Code trovato' $false 'claude non è nel PATH'; Finish }
    $plugins = PluginList
    $hp = $plugins | Where-Object { $_.id -eq 'plutonio-hooks@plutonio-local' } | Select-Object -First 1
    Check 'plutonio-hooks installato e acceso, linea 1.5' ($hp -and "$($hp.version)" -like '1.5.*' -and $hp.enabled -eq $true) $(if ($hp) { "versione $($hp.version), ambito $($hp.scope), acceso=$($hp.enabled)" } else { 'non nell''elenco: premere «Ripara»' })
    $dir = Join-Path $market 'plugins\plutonio-hooks'
    $val = (& $claude plugin validate $dir --strict 2>&1) -join ' '
    Check 'plutonio-hooks valido (claude plugin validate --strict)' ($LASTEXITCODE -eq 0) $val.Substring(0, [Math]::Min(300, $val.Length))
    $hj = Join-Path $dir 'hooks\hooks.json'
    $bytes = $(if (Test-Path $hj) { [IO.File]::ReadAllBytes($hj) } else { @() })
    Check 'hooks.json senza BOM' ($bytes.Count -gt 3 -and -not ($bytes[0] -eq 0xEF -and $bytes[1] -eq 0xBB)) $hj
    $pl = $plugins | Where-Object { $_.id -eq 'plutonio@plutonio-local' } | Select-Object -First 1
    Check 'plugin plutonio acceso' ($pl -and $pl.enabled -eq $true) "$($pl.version)"
    $core = Join-Path $market 'plugins\plutonio\skills\orchestratore\SKILL.md'
    $coreText = $(if (Test-Path $core) { Get-Content $core -Raw -Encoding UTF8 } else { '' })
    Check 'orchestratore: nucleo entro 3.000 caratteri, domande con grilling se presente' ($coreText.Length -gt 0 -and $coreText.Length -le 3000) $(if ($coreText -match 'grilling') { "$($coreText.Length) caratteri, con grilling" } else { "$($coreText.Length) caratteri, ripiego senza grilling" })
    # H1 con «claude --init-only»: niente modello, solo gli hook d'avvio.
    $t0 = (Get-Date).ToUniversalTime()
    $work = Join-Path $out 'lavoro-after'; New-Item -ItemType Directory -Force -Path $work | Out-Null
    Push-Location $work; & $claude --init-only *> (Join-Path $out 'after-init-only.log'); $code = $LASTEXITCODE; Pop-Location
    Check 'claude --init-only (nessuna chiamata al modello)' ($code -eq 0) "codice $code"
    $logFile = Join-Path $dataDir ("hooks-log\" + $t0.ToString('yyyy-MM-dd') + '.jsonl')
    $h1 = @(); if (Test-Path $logFile) { $h1 = @(Get-Content $logFile -Encoding UTF8 | ForEach-Object { try { $_ | ConvertFrom-Json } catch { } } | Where-Object { $_.hook_id -eq 'H1' -and ([datetime]$_.ts).ToUniversalTime() -ge $t0.AddSeconds(-2) }) }
    $last = $h1 | Select-Object -Last 1
    Check 'H1 partito all''avvio, in meno di 100 ms' ($last -and [int]$last.ms -lt 100) $(if ($last) { "esito $($last.outcome), $($last.ms) ms" } else { "nessuna riga H1 in $logFile" })
    $hx = HookExe
    Check 'plutonio-hook.exe nella cartella dell''app' ([bool]$hx) "$hx"
    if ($hx) {
        $rule = (Join-Path $cfgDir 'rules\plutonio.md').Replace('\', '\\')
        $o1 = RunHook $hx 'H2' ('{"hook_event_name":"PreToolUse","session_id":"r15","tool_name":"Write","tool_input":{"file_path":"' + $rule + '","content":"x"}}')
        Check 'custode: conferma prima di scrivere un file di Plutonio' ($o1 -match '"permissionDecision":"ask"' -and $o1 -notmatch '"allow"') $o1.Substring(0, [Math]::Min(200, $o1.Length))
        $cmd = ('Remove-Item -Recurse -Force ' + $dataDir).Replace('\', '\\')
        $o2 = RunHook $hx 'H2' ('{"hook_event_name":"PreToolUse","session_id":"r15","tool_name":"PowerShell","tool_input":{"command":"' + $cmd + '"}}')
        Check 'custode: blocca la cancellazione della cartella dati' ($o2 -match '"permissionDecision":"deny"' -and $o2 -notmatch '"allow"') $o2.Substring(0, [Math]::Min(200, $o2.Length))
        $o3 = RunHook $hx 'H2' '{"hook_event_name":"PreToolUse","session_id":"r15","tool_name":"Bash","tool_input":{"command":"git status"}}'
        Check 'custode: tace su un comando normale' ($o3.Trim() -eq '') "'$($o3.Trim())'"
    }
    $sj = Join-Path $cfgDir 'settings.json'
    $perm = $null; try { $perm = (Get-Content $sj -Raw | ConvertFrom-Json).permissions } catch { }
    $want = @('Read(~/.ssh/**)', 'Edit(~/.ssh/**)', 'Read(~/.aws/**)', 'Edit(~/.aws/**)')
    $miss = @($want | Where-Object { @($perm.deny) -notcontains $_ }) + @(@('Bash(git push *)', 'PowerShell(git push *)') | Where-Object { @($perm.ask) -notcontains $_ })
    Check 'regole di permesso approvate presenti' ($miss.Count -eq 0) $(if ($miss.Count) { 'mancano: ' + ($miss -join ', ') } else { 'deny ~/.ssh e ~/.aws, ask git push' })
    $gone = @($plugins | Where-Object { "$($_.id)".Split('@')[0] -in @('superpowers', 'gstack') })
    Check 'V-2: superpowers e gstack non installati' ($gone.Count -eq 0) (($gone | ForEach-Object { $_.id }) -join ', ')
    $on = @($plugins | Where-Object { "$($_.id)".Split('@')[0] -in @('security-guidance', 'impeccable') -and $_.enabled -eq $true })
    Check 'V-2: security-guidance e impeccable spenti' ($on.Count -eq 0) (($on | ForEach-Object { $_.id }) -join ', ')
    $rtk = Get-Command rtk -ErrorAction SilentlyContinue
    Check 'RTK' $true $(if ($rtk) { "installato: $((& rtk --version 2>$null) -join ' ')" } else { 'non installato' })
    $wasFile = Join-Path $out 'settings-before-update.json'
    $was = SettingsRest $wasFile
    if ($was) {
        # Solo i nomi delle chiavi cambiate, mai i valori.
        $a = Get-Content $wasFile -Raw | ConvertFrom-Json; $b = Get-Content $sj -Raw | ConvertFrom-Json
        $names = @(@($a.PSObject.Properties.Name) + @($b.PSObject.Properties.Name) | Sort-Object -Unique | Where-Object { $_ -notin @('enabledPlugins', 'pluginConfigs', 'permissions', 'hooks') -and (((Canon $a.$_) | ConvertTo-Json -Depth 20 -Compress) -ne ((Canon $b.$_) | ConvertTo-Json -Depth 20 -Compress)) })
        Check 'settings.json cambiato solo in enabledPlugins, pluginConfigs, permissions e hooks' ($names.Count -eq 0) $(if ($names.Count) { 'altre chiavi cambiate: ' + ($names -join ', ') } else { '' })
    } else { Check 'copia di settings.json di -Step update presente' $false '' }
    $db = InspectCopy 'finale'
    Check 'dati integri (sulla copia)' ($db -and $db.integrity_check -eq 'ok' -and $db.audit_intact -eq $true) "$($db.components) componenti, $($db.audit_events) eventi nel registro"
    Finish
}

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
