# R17 — aggiornamento e controllo della 1.7.0 «Più computer, base aggiornabile, pulizia in blocco, guida»
# (specs/release-1.7-blueprint.md, D-67). Lo lancia Valerio in PowerShell, dalla radice del repository. Sul PC niente
# commit né push. Risultati in .tmp\r17\<passo>-checks.json. Nessun passo usa l'abbonamento.
#
#   (build_windows.ps1, Plutonio chiuso)
#   powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\r17_windows.ps1 -Step update
#   («Ripara» in Plutonio)
#   powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\r17_windows.ps1 -Step base
#   («Base e inventario» → «Aggiorna la base da una cartella» con la cartella stampata da -Step base;
#    «Più computer»: repository privato, chiave di accesso, «Crea un ecosistema nuovo»; «Fai l'inventario»)
#   powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\r17_windows.ps1 -Step after
#
#   Su Vale-Lab, PRIMA di installare (sola lettura, non serve Rust):
#   powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\r17_windows.ps1 -Step check
#
# -Step update  — come r164: installatore precedente conservato in .tmp\r17\rollback, copia di settings.json,
#                 installazione silenziosa, avvio, dati sulla copia, Claude Code invariato.
# -Step base    — sola lettura: base e moduli di questa cartella del repository leggibili; stampa la cartella da
#                 scegliere in Plutonio.
# -Step after   — T-128: base aggiornata e firmata nella cartella dati, ecosistema creato con questo computer,
#                 base e inventario mandati, plugin di Plutonio accesi, settings.json cambiato solo nelle chiavi
#                 previste, nessuna voce dei moduli tra gli interventi della Panoramica, dati integri.
# -Step check   — T-129 (Vale-Lab): sola lettura. Windows, Claude Code, versione di Plutonio installata, plugin,
#                 skill e connettori (solo i nomi, mai i valori), resti dell'incidente del 2026-12-12, copia vecchia
#                 dell'app nel pacchetto di Claude. Non installa, non cambia e non cancella niente.
param([Parameter(Mandatory = $true)][ValidateSet('update', 'base', 'after', 'check')][string]$Step)
$ErrorActionPreference = 'Continue'
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$app = Join-Path $root 'app'
$out = Join-Path $root '.tmp\r17'
New-Item -ItemType Directory -Force -Path $out | Out-Null
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
$cfgDir = $(if ($env:CLAUDE_CONFIG_DIR) { $env:CLAUDE_CONFIG_DIR } else { Join-Path $env:USERPROFILE '.claude' })
$report = [ordered]@{ step = $Step; started_at = (Get-Date).ToUniversalTime().ToString('o'); commit = (git -C $root rev-parse HEAD); checks = @() }
$script:failed = 0
# Cartella di prova fuori dal repository, accanto a Plutonio.
$trialDir = Join-Path (Split-Path -Parent $root) 'prova-moduli'
$outsideDir = Join-Path $out 'fuori'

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

# ---------------------------------------------------------------- parti comuni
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

function EnabledIn($id, $cwd) {
    $claude = ClaudeExe
    Push-Location $cwd
    $t = (& $claude plugin list --json 2>$null) -join "`n"
    Pop-Location
    try { $l = @(($t | ConvertFrom-Json) | ForEach-Object { $_ }) } catch { return $null }
    $rows = @($l | Where-Object { $_.id -eq $id })
    if ($rows.Count -eq 0) { return $null }
    return [bool](@($rows | Where-Object { $_.enabled -eq $true }).Count -gt 0)
}
function InitOnly($cwd, $name) {
    $claude = ClaudeExe
    $dbg = Join-Path $out "$name-debug.log"
    if (Test-Path $dbg) { Remove-Item -Force $dbg }
    Push-Location $cwd
    $sw = [Diagnostics.Stopwatch]::StartNew()
    & $claude --init-only --debug-file $dbg *> (Join-Path $out "$name-init.log")
    $code = $LASTEXITCODE; $ms = $sw.ElapsedMilliseconds
    Pop-Location
    return [ordered]@{ code = $code; ms = $ms; log = $dbg }
}

# Vale-Lab non ha Rust: nel controllo i dati si guardano solo da fuori.
function DataFileInfo {
    $f = Join-Path $dataDir 'plutonio.db'
    if (Test-Path $f) { return "plutonio.db $([Math]::Round((Get-Item $f).Length / 1MB, 1)) MB" } else { return 'assenti' }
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

if ($Step -eq 'base') {
    $b = $null; $m = $null
    try { $b = Get-Content (Join-Path $app 'core\seed\ecosystem-base.json') -Raw -Encoding UTF8 | ConvertFrom-Json } catch {}
    try { $m = Get-Content (Join-Path $app 'ecosystem\seed\modules.json') -Raw -Encoding UTF8 | ConvertFrom-Json } catch {}
    Check 'base del repository leggibile' ($b -and @($b.entries).Count -gt 0) "$(@($b.entries).Count) voci, schema $($b.schema_version)"
    Check 'moduli del repository leggibili' ($m -and @($m.modules).Count -gt 0) "$(@($m.modules).Count) moduli"
    $head = (git -C $root log -1 --format='%h %cI' 2>$null)
    Check 'commit del repository' ($LASTEXITCODE -eq 0) "$head"
    $report.folder = $root
    Write-Host ""
    Write-Host "In Plutonio: «Base e inventario» -> «Aggiorna la base da una cartella», cartella:"
    Write-Host "  $root"
    Finish
}

if ($Step -eq 'after') {
    $claude = ClaudeExe
    if (-not $claude) { Check 'Claude Code trovato' $false 'claude non è nel PATH'; Finish }
    $plugins = PluginList
    $hp = $plugins | Where-Object { $_.id -eq 'plutonio-hooks@plutonio-local' } | Select-Object -First 1
    Check 'plutonio-hooks acceso (Standard invariato, linea 1.5)' ($hp -and "$($hp.version)" -like '1.5.*' -and $hp.enabled -eq $true) "$($hp.version)"
    $pl = $plugins | Where-Object { $_.id -eq 'plutonio@plutonio-local' } | Select-Object -First 1
    Check 'plugin plutonio acceso (linea 1.4)' ($pl -and "$($pl.version)" -like '1.4.*' -and $pl.enabled -eq $true) "$($pl.version)"
    # Base aggiornata: file nella cartella dati e firma (la verifica vera la fa Plutonio a ogni avvio).
    $bd = Join-Path $dataDir 'base'
    $db = InspectCopy 'finale'
    Check 'dati integri (sulla copia)' ($db -and $db.integrity_check -eq 'ok' -and $db.audit_intact -eq $true) "$($db.components) componenti, $($db.projects) progetti, $($db.audit_events) eventi nel registro"
    Check 'ecosistema creato con questo computer' ($db -and $db.ecosystems -eq 1 -and $db.devices -ge 1) "$($db.ecosystems) ecosistema, $($db.members_accepted) computer accettati"
    if (Test-Path (Join-Path $bd 'ecosystem-base.json')) {
        # Caso 1: base presa da una cartella diversa da quella della build, firmata e messa in data\base.
        $mj = $null; try { $mj = Get-Content (Join-Path $bd 'base-manifest.json') -Raw -Encoding UTF8 -ErrorAction Stop | ConvertFrom-Json } catch {}
        Check 'base aggiornata nella cartella dati (base, moduli, firma)' ((Test-Path (Join-Path $bd 'modules.json')) -and $mj) $bd
        $kf = "$($mj.key.fingerprint)"
        Check 'base firmata da una chiave di questo computer' ($mj -and $kf.Length -gt 10 -and "$($mj.signature)".Length -gt 10) $(if ($mj) { "impronta $($kf.Substring(0, [Math]::Min(16, $kf.Length))), $($mj.created_at)" } else { 'firma assente' })
        Check 'base in uso uguale a quella del repository' ((FileHash (Join-Path $bd 'ecosystem-base.json')) -eq (FileHash (Join-Path $app 'core\seed\ecosystem-base.json'))) ''
        Check 'base aggiornata registrata' ($db -and $db.base_updates -ge 1) "$($db.base_updates) aggiornamenti"
        Check 'base e inventario mandati all''ecosistema' ($db -and $db.changes_published -ge 2) "$($db.changes_published) cambi"
    } else {
        # Caso 2: la cartella del repository è allo stesso commit della build installata, quindi la base interna è
        # già quella del repository («Controlla» dice «È uguale a quella in uso»): niente da firmare né da mandare.
        $upd = $null; try { $upd = Get-Content (Join-Path $out 'update-checks.json') -Raw -Encoding UTF8 -ErrorAction Stop | ConvertFrom-Json } catch {}
        $same = $upd -and "$($upd.commit)" -eq "$($report.commit)"
        $seedChanged = $false
        if ($upd) { $d = (git -C $root diff --name-only "$($upd.commit)" HEAD -- app/core/seed/ecosystem-base.json app/ecosystem/seed/modules.json 2>$null); $seedChanged = [bool]$d }
        Check 'base in uso uguale a quella del repository (base interna della build)' ($upd -and -not $seedChanged) $(if ($same) { "stesso commit $("$($report.commit)".Substring(0, 7)): «È uguale a quella in uso»" } elseif ($upd) { "base e moduli invariati dal commit della build" } else { 'manca update-checks.json di -Step update' })
        Check 'inventario mandato all''ecosistema' ($db -and $db.changes_published -ge 1) "$($db.changes_published) cambi"
    }
    $last = Join-Path $dataDir 'health\last.json'
    if (Test-Path $last) {
        $h = Get-Content $last -Raw -Encoding UTF8 | ConvertFrom-Json
        $pkg = @($h.areas | Where-Object { $_.id -eq 'standard_package' }) | Select-Object -First 1
        $txt = ($pkg.problems | ConvertTo-Json -Depth 6 -Compress)
        $bad = @('react-best-practices', 'Trail of Bits', 'Sentry', 'Supabase', 'Playwright MCP', 'Marketing Skills', 'Instagram', 'HyperFrames', 'FFmpeg Skill', 'Animation Skills', 'Whisper', 'Exa', 'Firecrawl', 'Crawl4AI') | Where-Object { "$txt".Contains($_) }
        Check 'nessuna voce dei moduli tra gli interventi della Panoramica' ($bad.Count -eq 0) $(if ($bad.Count) { 'trovate: ' + ($bad -join ', ') } else { "da riparare in automatico: $($h.auto_fixable)" })
    } else { Check 'controllo della Panoramica presente' $false 'aprire la Panoramica di Plutonio e rilanciare' }
    $sj = Join-Path $cfgDir 'settings.json'
    $wasFile = Join-Path $out 'settings-before-update.json'
    if (Test-Path $wasFile) {
        $a = Get-Content $wasFile -Raw | ConvertFrom-Json; $b = Get-Content $sj -Raw | ConvertFrom-Json
        $names = @(@($a.PSObject.Properties.Name) + @($b.PSObject.Properties.Name) | Sort-Object -Unique | Where-Object { $_ -notin @('enabledPlugins', 'pluginConfigs', 'permissions', 'hooks') -and (((Canon $a.$_) | ConvertTo-Json -Depth 20 -Compress) -ne ((Canon $b.$_) | ConvertTo-Json -Depth 20 -Compress)) })
        Check 'settings.json cambiato solo in enabledPlugins, pluginConfigs, permissions e hooks' ($names.Count -eq 0) $(if ($names.Count) { 'altre chiavi cambiate: ' + ($names -join ', ') } else { '' })
    } else { Check 'copia di settings.json di -Step update presente' $false '' }
    $in = InitOnly $root 'after-avvio'
    Check 'claude --init-only (nessuna chiamata al modello)' ($in.code -eq 0) "$($in.ms) ms"
    Finish
}

if ($Step -eq 'check') {
    # Sola lettura: nessun comando che cambia Claude Code o Plutonio.
    $os = Get-CimInstance Win32_OperatingSystem -ErrorAction SilentlyContinue
    Check 'Windows' ($null -ne $os) "$($os.Caption) $($os.BuildNumber)"
    $report.computer = $env:COMPUTERNAME
    $claude = ClaudeExe
    $cv = $(if ($claude) { (& $claude --version 2>$null) -join ' ' } else { '' })
    Check 'Claude Code presente' ([bool]$claude) $(if ($claude) { "$cv ($claude)" } else { 'assente: lo installa il primo avvio di Plutonio, col tuo sì' })
    $e = UninstallEntry
    $report.plutonio_installed = "$($e.DisplayVersion)"
    Check 'versione di Plutonio installata (informativo)' $true $(if ($e) { "$($e.DisplayVersion)" } else { 'non installato' })
    Check 'dati di Plutonio (informativo, senza aprirli)' $true (DataFileInfo)
    $plugins = @(); if ($claude) { $plugins = PluginList }
    $report.plugins = @($plugins | ForEach-Object { [ordered]@{ id = $_.id; version = "$($_.version)"; scope = $_.scope; enabled = $_.enabled } })
    Check 'elenco dei plugin letto' $true "$($plugins.Count) plugin, $(@($plugins | Where-Object { $_.enabled -eq $true }).Count) accesi"
    $sk = Join-Path $cfgDir 'skills'
    $skills = @(Get-ChildItem $sk -Directory -ErrorAction SilentlyContinue | ForEach-Object { $_.Name })
    $report.skills = $skills
    Check 'skill messe a mano contate' $true "$($skills.Count) in $sk"
    # Connettori: solo i nomi delle chiavi di .claude.json, mai i valori.
    $cj = $(if ($env:CLAUDE_CONFIG_DIR) { Join-Path $env:CLAUDE_CONFIG_DIR '.claude.json' } else { Join-Path $env:USERPROFILE '.claude.json' })
    $conn = @()
    if (Test-Path $cj) { try { $j = Get-Content $cj -Raw -Encoding UTF8 | ConvertFrom-Json; if ($j.mcpServers) { $conn = @($j.mcpServers.PSObject.Properties.Name) } } catch {} }
    $report.connectors = $conn
    Check 'connettori per tutto Claude Code (solo nomi)' $true $(if ($conn.Count) { $conn -join ', ' } else { 'nessuno' })
    # Resti dell'incidente del 2026-12-12: plugin di prova malevoli e loro cartelle.
    $bad = @('formatter', 'pdf-helper-pro', 'pdf-tools', 'agentsec-guard', 'agentsec-kit')
    $found = @($plugins | Where-Object { $bad -contains ("$($_.id)" -split '@')[0] } | ForEach-Object { $_.id })
    $cache = Join-Path $cfgDir 'plugins\cache'
    $dirs = @(Get-ChildItem $cache -Directory -Recurse -Depth 2 -ErrorAction SilentlyContinue | Where-Object { $bad -contains $_.Name -or $_.Name -like 'agentsec*' } | ForEach-Object { $_.FullName.Substring($cache.Length + 1) })
    $report.incident = [ordered]@{ plugins = $found; cache_dirs = $dirs }
    Check 'nessun plugin dell''incidente installato' ($found.Count -eq 0) $(if ($found.Count) { 'trovati: ' + ($found -join ', ') + ' (da togliere prima di tutto)' } else { '' })
    Check 'nessuna cartella dell''incidente nella cache dei plugin' ($dirs.Count -eq 0) $(if ($dirs.Count) { $dirs -join ', ' } else { '' })
    $old = Join-Path $env:LOCALAPPDATA 'Packages\Claude_pzs8sxrjxfjjc\LocalCache\Local\dev.plutonio.app'
    Check 'copia vecchia di Plutonio nel pacchetto di Claude (informativo)' $true $(if (Test-Path $old) { "presente: $old (da spostare col tuo sì, come su NZXT)" } else { 'assente' })
    Finish
}
