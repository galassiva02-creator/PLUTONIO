# R161 — aggiornamento e controllo della 1.6.1 «Moduli Sviluppo e Sicurezza» (specs/release-1.6.1-blueprint.md §7, §9,
# D-63). Lo lancia Valerio in PowerShell, dalla radice del repository. Sul PC niente commit né push. Risultati in
# .tmp\r161\<passo>-checks.json. Nessun passo usa l'abbonamento e nessuno avvia il connettore del browser.
#
#   (build_windows.ps1, Plutonio chiuso)
#   powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\r161_windows.ps1 -Step update
#   («Ripara» in Plutonio; nel progetto «Prova moduli» accesi Sviluppo e Sicurezza, Impeccable, security-guidance e il browser)
#   powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\r161_windows.ps1 -Step after
#
# -Step update  — come r16: installatore precedente conservato in .tmp\r161\rollback, copia di settings.json,
#                 installazione silenziosa, avvio, dati sulla copia, Claude Code invariato.
# -Step after   — T-106: plutonio-mod-sviluppo e plutonio-mod-sicurezza validi, solo testo, con i loro testi, accesi nella
#                 cartella di prova e spenti fuori e per tutto Claude Code; Impeccable e security-guidance accesi solo lì;
#                 connettore playwright solo nel progetto (si guardano solo i nomi in .claude.json, mai i valori);
#                 nessuna voce dei moduli tra gli interventi della Panoramica; Standard invariato; dati integri.
param([Parameter(Mandatory = $true)][ValidateSet('update', 'after')][string]$Step)
$ErrorActionPreference = 'Continue'
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$app = Join-Path $root 'app'
$out = Join-Path $root '.tmp\r161'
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

if ($Step -eq 'after') {
    $claude = ClaudeExe
    if (-not $claude) { Check 'Claude Code trovato' $false 'claude non è nel PATH'; Finish }
    New-Item -ItemType Directory -Force -Path $outsideDir | Out-Null
    $plugins = PluginList
    $hp = $plugins | Where-Object { $_.id -eq 'plutonio-hooks@plutonio-local' } | Select-Object -First 1
    Check 'plutonio-hooks acceso (Standard invariato, linea 1.5)' ($hp -and "$($hp.version)" -like '1.5.*' -and $hp.enabled -eq $true) "$($hp.version)"
    $pl = $plugins | Where-Object { $_.id -eq 'plutonio@plutonio-local' } | Select-Object -First 1
    Check 'plugin plutonio acceso (linea 1.4)' ($pl -and "$($pl.version)" -like '1.4.*' -and $pl.enabled -eq $true) "$($pl.version)"
    $refs = Join-Path $market 'plugins\plutonio\skills\orchestratore\references\codice.md'
    $codice = $(if (Test-Path $refs) { Get-Content $refs -Raw -Encoding UTF8 } else { '' })
    Check 'tabella del settore codice con Sviluppo e Sicurezza' ($codice.Contains('plutonio-mod-sviluppo:sviluppatore-esperto') -and $codice.Contains('plutonio-mod-sicurezza:revisore-sicurezza')) $refs
    $texts = @{ 'sviluppo' = @('supabase-postgres-best-practices', 'find-bugs', 'claude-settings-audit'); 'sicurezza' = @('differential-review', 'sharp-edges', 'security-review') }
    foreach ($m in @('sviluppo', 'sicurezza')) {
        $id = "plutonio-mod-$m@plutonio-local"
        $mp = $plugins | Where-Object { $_.id -eq $id } | Select-Object -First 1
        Check "plutonio-mod-$m installato (linea 1.6)" ($mp -and "$($mp.version)" -like '1.6.*') $(if ($mp) { "versione $($mp.version), ambito $($mp.scope)" } else { "non installato: accendere il modulo nel progetto di prova" })
        $md = Join-Path $market "plugins\plutonio-mod-$m"
        $val = (& $claude plugin validate $md --strict 2>&1) -join ' '
        Check "plutonio-mod-$m valido (validate --strict)" ($LASTEXITCODE -eq 0) $val.Substring(0, [Math]::Min(300, $val.Length))
        $scripts = @(Get-ChildItem $md -Recurse -File -ErrorAction SilentlyContinue | Where-Object { $_.Extension -notin @('.md', '.json', '.txt', '.markdown') })
        Check "plutonio-mod-$m solo testo" ($scripts.Count -eq 0) (($scripts | ForEach-Object { $_.Name }) -join ', ')
        $missing = @($texts[$m] | Where-Object { -not (Test-Path (Join-Path $md "skills\kit-$m\references\$_.md")) })
        Check "kit-$m con i suoi testi" ($missing.Count -eq 0) $(if ($missing.Count) { 'mancano: ' + ($missing -join ', ') } else { ($texts[$m] -join ', ') })
        Check "$m acceso nella cartella di prova" ((EnabledIn $id $trialDir) -eq $true) $trialDir
        Check "$m spento fuori" ((EnabledIn $id $outsideDir) -eq $false) $outsideDir
    }
    $lic = Join-Path $market 'plugins\plutonio-mod-sicurezza\skills\kit-sicurezza\LICENSES.md'
    Check 'licenze del kit di Sicurezza con CC BY-SA' ((Test-Path $lic) -and ((Get-Content $lic -Raw -Encoding UTF8) -match 'CC-BY-SA-4.0')) $lic
    foreach ($f in @('impeccable', 'security-guidance')) {
        $row = $plugins | Where-Object { $_.id -like "$f@*" -and $_.id -notlike '*@plutonio-local' -and $_.scope -eq 'user' } | Select-Object -First 1
        if (-not $row) { Check "$f installato (ambito utente)" $false 'non installato'; continue }
        Check "$f spento per tutto Claude Code" ($row.enabled -ne $true) "$($row.id)"
        Check "$f acceso nella cartella di prova" ((EnabledIn $row.id $trialDir) -eq $true) $trialDir
        Check "$f spento fuori" ((EnabledIn $row.id $outsideDir) -eq $false) $outsideDir
    }
    # Connettore: solo i nomi delle chiavi di .claude.json, mai i valori.
    $cj = $(if ($env:CLAUDE_CONFIG_DIR) { Join-Path $env:CLAUDE_CONFIG_DIR '.claude.json' } else { Join-Path $env:USERPROFILE '.claude.json' })
    $inProject = $false; $inUser = $false; $elsewhere = 0
    if (Test-Path $cj) {
        $j = Get-Content $cj -Raw -Encoding UTF8 | ConvertFrom-Json
        if ($j.mcpServers -and @($j.mcpServers.PSObject.Properties.Name) -contains 'playwright') { $inUser = $true }
        $want = (Fwd $trialDir).TrimEnd('/').ToLower()
        foreach ($k in @($j.projects.PSObject.Properties.Name)) {
            $has = $j.projects.$k.mcpServers -and (@($j.projects.$k.mcpServers.PSObject.Properties.Name) -contains 'playwright')
            if (-not $has) { continue }
            if ((Fwd $k).TrimEnd('/').ToLower() -eq $want) { $inProject = $true } else { $elsewhere++ }
        }
    }
    Check 'browser (playwright) collegato nel progetto di prova' $inProject $trialDir
    Check 'browser non collegato per tutto Claude Code né in altri progetti' ((-not $inUser) -and $elsewhere -eq 0) "utente=$inUser, altri progetti=$elsewhere"
    $last = Join-Path $dataDir 'health\last.json'
    if (Test-Path $last) {
        $h = Get-Content $last -Raw -Encoding UTF8 | ConvertFrom-Json
        $pkg = @($h.areas | Where-Object { $_.id -eq 'standard_package' }) | Select-Object -First 1
        $txt = ($pkg.problems | ConvertTo-Json -Depth 6 -Compress)
        $bad = @('react-best-practices', 'Trail of Bits', 'Sentry', 'Supabase', 'Playwright MCP') | Where-Object { "$txt".Contains($_) }
        Check 'nessuna voce dei moduli tra gli interventi della Panoramica' ($bad.Count -eq 0) $(if ($bad.Count) { 'trovate: ' + ($bad -join ', ') } else { "da riparare in automatico: $($h.auto_fixable)" })
    } else { Check 'controllo della Panoramica presente' $false 'aprire la Panoramica di Plutonio e rilanciare' }
    $sj = Join-Path $cfgDir 'settings.json'
    $wasFile = Join-Path $out 'settings-before-update.json'
    if (Test-Path $wasFile) {
        $a = Get-Content $wasFile -Raw | ConvertFrom-Json; $b = Get-Content $sj -Raw | ConvertFrom-Json
        $names = @(@($a.PSObject.Properties.Name) + @($b.PSObject.Properties.Name) | Sort-Object -Unique | Where-Object { $_ -notin @('enabledPlugins', 'pluginConfigs', 'permissions', 'hooks') -and (((Canon $a.$_) | ConvertTo-Json -Depth 20 -Compress) -ne ((Canon $b.$_) | ConvertTo-Json -Depth 20 -Compress)) })
        Check 'settings.json cambiato solo in enabledPlugins, pluginConfigs, permissions e hooks' ($names.Count -eq 0) $(if ($names.Count) { 'altre chiavi cambiate: ' + ($names -join ', ') } else { '' })
    } else { Check 'copia di settings.json di -Step update presente' $false '' }
    $in = InitOnly $trialDir 'after-dentro'
    Check 'claude --init-only nella cartella di prova (nessuna chiamata al modello)' ($in.code -eq 0) "$($in.ms) ms"
    $db = InspectCopy 'finale'
    Check 'dati integri (sulla copia)' ($db -and $db.integrity_check -eq 'ok' -and $db.audit_intact -eq $true) "$($db.components) componenti, $($db.projects) progetti, $($db.audit_events) eventi nel registro"
    Finish
}
