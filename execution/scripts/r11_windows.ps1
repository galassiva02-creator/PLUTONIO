# R11 — Plutonio 1.1.0 «Messa in sicurezza» sul PC (specs/release-1.1-blueprint.md §6.3 e §13, T-60).
# Lo lancia Valerio in PowerShell, dalla radice del repository (la modalità automatica di Claude Code sul PC lo rifiuta).
# Sul PC niente commit né push. Rapporto JSON in .tmp\r11\<passo>-report.json, righe PASS/FAIL come p9_08_windows.ps1.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\r11_windows.ps1 -Step check
#   powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\r11_windows.ps1 -Step update   (dopo build_windows.ps1)
#   powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\r11_windows.ps1 -Step after    (dopo «Ripara» e la Pulizia)
#
# -Step check  (sola lettura) — plugin e connettori di Claude Code (i campioni dell'incidente e gli agentsec-* assenti);
#              connettore plutonio-brain: programma e argomenti registrati, confronto di --data con la cartella vera (H1);
#              cartelle dei pacchetti di Windows con dev.plutonio.app e file plutonio.db / -wal / -shm (H2); processo padre dei
#              plutonio-mcp.exe in corso; avvio a mano con gli stessi argomenti registrati; copia del database in .tmp\r11\copia
#              e controllo sulla copia (integrity_check, versione, journal_mode, righe dei plugin dell'incidente); rapporto p9_08;
#              elenco (solo nomi) di plutonio-local, della sua cache e della quarantena; impronte del plugin «plutonio» e di
#              rules\plutonio.md per il confronto di -Step after. Non scrive fuori da .tmp\r11, non avvia l'app.
# -Step update — conserva l'installatore 1.0.6 in .tmp\r11\rollback se c'è; installa la versione del repository (1.1.0) sopra,
#              per utente e silenziosa; avvia l'app una volta; controlla versione, schema 9, componenti, progetti e registro,
#              evento d'incidente una volta, voce howardhsieh assente, plutonio-mcp.exe uguale al compilato e
#              «plutonio-mcp --diagnose» con gli argomenti registrati. Non preme «Ripara», non pulisce, non cambia Claude Code.
# -Step after  — plutonio-brain «Connected» in «claude mcp list»; 10 avvii di fila del connettore con gli argomenti registrati
#              (MC-01); con una cartella dei dati inesistente la frase chiara (ER-04); plugin «plutonio» e rules\plutonio.md
#              com'erano a -Step check; resti di plutonio-local (cartelle e cache) che Valerio ha lasciato.
# Nessun passo usa l'abbonamento (niente «claude -p»).
param([Parameter(Mandatory = $true)][ValidateSet('check', 'update', 'after')][string]$Step)
$ErrorActionPreference = 'Continue'
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$app = Join-Path $root 'app'
$out = Join-Path $root '.tmp\r11'
New-Item -ItemType Directory -Force -Path $out | Out-Null
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
$dataDir = Join-Path $env:LOCALAPPDATA 'dev.plutonio.app\data'
$cfgDir = $(if ($env:CLAUDE_CONFIG_DIR) { $env:CLAUDE_CONFIG_DIR } else { Join-Path $env:USERPROFILE '.claude' })
$market = Join-Path $dataDir 'claude-marketplace'
$cache = Join-Path $cfgDir 'plugins\cache\plutonio-local'
$quarantine = Join-Path $root '.tmp\quarantena-2026-12-12'
$incident = @('formatter', 'pdf-helper-pro', 'pdf-tools', 'agentsec-guard', 'agentsec-kit')
$ver = (Get-Content (Join-Path $app 'desktop\tauri.conf.json') -Raw | ConvertFrom-Json).version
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
    $json = Join-Path $out "$Step-report.json"
    $script:report | ConvertTo-Json -Depth 10 | Set-Content -Path $json -Encoding UTF8
    Write-Host ""; Write-Host "Rapporto: $json"
    if ($script:failed -eq 0) { exit 0 } else { exit 1 }
}
function ClaudeExe {
    $c = Get-Command claude.exe -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($c) { return $c.Source }
    $local = Join-Path $env:USERPROFILE '.local\bin\claude.exe'
    if (Test-Path $local) { return $local }
    return $null
}
function Claude([string[]]$argv) {
    $exe = ClaudeExe
    if (-not $exe) { return $null }
    return ((& $exe @argv 2>&1) | Out-String)
}
# «claude mcp get plutonio-brain»: righe «Command:» e «Args:»; --data va fino a « --runtime» o alla fine (come connector::data_arg).
function BrainRegistration {
    $text = Claude @('mcp', 'get', 'plutonio-brain')
    $reg = [ordered]@{ raw_found = [bool]$text; command = $null; args = $null; data = $null; runtime = $null; status = $null; scope = $null }
    if (-not $text) { return $reg }
    foreach ($line in ($text -split "`r?`n")) {
        $l = $line.Trim()
        if ($l -like 'Command:*') { $reg.command = $l.Substring(8).Trim() }
        elseif ($l -like 'Args:*') { $reg.args = $l.Substring(5).Trim() }
        elseif ($l -like 'Status:*') { $reg.status = $l.Substring(7).Trim() }
        elseif ($l -like 'Scope:*') { $reg.scope = $l.Substring(6).Trim() }
    }
    if ($reg.args -and $reg.args.Contains('--data ')) {
        $rest = $reg.args.Substring($reg.args.IndexOf('--data ') + 7)
        $end = $rest.IndexOf(' --runtime'); if ($end -lt 0) { $end = $rest.Length }
        $reg.data = $rest.Substring(0, $end).Trim().Trim('"')
    }
    if ($reg.args -and $reg.args.Contains('--runtime ')) {
        $rest = $reg.args.Substring($reg.args.IndexOf('--runtime ') + 10)
        $end = $rest.IndexOf(' --data'); if ($end -lt 0) { $end = $rest.Length }
        $reg.runtime = $rest.Substring(0, $end).Trim().Trim('"')
    }
    return $reg
}
function SameDir($a, $b) {
    if (-not $a -or -not $b) { return $false }
    try { $x = (Resolve-Path -LiteralPath $a -ErrorAction Stop).Path.TrimEnd('\') } catch { $x = "$a".TrimEnd('\') }
    try { $y = (Resolve-Path -LiteralPath $b -ErrorAction Stop).Path.TrimEnd('\') } catch { $y = "$b".TrimEnd('\') }
    return ($x -ieq $y)
}
# Una sessione stdio breve con il connettore: initialize, tools/list, tools/call «progetti». Restituisce risposte e stderr.
function Mcp($exe, $data, $runtime) {
    $lines = @(
        '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"r11","version":"1"}}}',
        '{"jsonrpc":"2.0","method":"notifications/initialized"}',
        '{"jsonrpc":"2.0","id":2,"method":"tools/list"}',
        '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"progetti","arguments":{}}}'
    )
    $psi = New-Object Diagnostics.ProcessStartInfo
    $psi.FileName = $exe
    $psi.Arguments = "--data `"$data`"" + $(if ($runtime) { " --runtime `"$runtime`"" } else { '' })
    $psi.RedirectStandardInput = $true; $psi.RedirectStandardOutput = $true; $psi.RedirectStandardError = $true; $psi.UseShellExecute = $false
    $psi.StandardOutputEncoding = [Text.Encoding]::UTF8; $psi.StandardErrorEncoding = [Text.Encoding]::UTF8
    $p = [Diagnostics.Process]::Start($psi)
    $errTask = $p.StandardError.ReadToEndAsync()
    foreach ($l in $lines) { $p.StandardInput.WriteLine($l) }
    $p.StandardInput.Close()
    $outText = $p.StandardOutput.ReadToEnd()
    [void]$p.WaitForExit(30000)
    $replies = @($outText -split "`n" | Where-Object { $_.Trim() } | ForEach-Object { try { $_ | ConvertFrom-Json } catch { $null } })
    return [ordered]@{ exit = $(if ($p.HasExited) { $p.ExitCode } else { 'in corso' }); replies = $replies; stderr = $errTask.Result }
}
function McpOk($r) {
    $init = $r.replies | Where-Object { $_.id -eq 1 } | Select-Object -First 1
    $tools = $r.replies | Where-Object { $_.id -eq 2 } | Select-Object -First 1
    $proj = $r.replies | Where-Object { $_.id -eq 3 } | Select-Object -First 1
    return [ordered]@{
        initialize = [bool]($init -and $init.result.serverInfo.name)
        tools = @($tools.result.tools).Count
        tool_ok = [bool]($proj -and $proj.result -and -not $proj.result.isError)
        tool_text = "$(($proj.result.content | Select-Object -First 1).text)"
    }
}
function Names($dir) {
    if (-not (Test-Path $dir)) { return @() }
    return @(Get-ChildItem $dir -Directory -ErrorAction SilentlyContinue | ForEach-Object { $_.Name } | Sort-Object)
}
function FileFacts($path) {
    if (-not (Test-Path $path)) { return [ordered]@{ path = $path; exists = $false } }
    $i = Get-Item $path
    return [ordered]@{ path = $path; exists = $true; bytes = $i.Length; modified_utc = $i.LastWriteTimeUtc.ToString('o') }
}
# Impronta di una cartella: percorsi relativi e SHA-256 dei file, in ordine.
function TreeHash($dir) {
    if (-not (Test-Path $dir)) { return 'assente' }
    $rows = Get-ChildItem $dir -Recurse -File -ErrorAction SilentlyContinue | Sort-Object FullName | ForEach-Object {
        $_.FullName.Substring($dir.Length).Replace('\', '/') + ' ' + (Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLower()
    }
    $bytes = [Text.Encoding]::UTF8.GetBytes(($rows -join "`n"))
    $sha = [Security.Cryptography.SHA256]::Create()
    return (($sha.ComputeHash($bytes) | ForEach-Object { $_.ToString('x2') }) -join '')
}
function FileHash($path) { if (Test-Path $path) { return (Get-FileHash $path -Algorithm SHA256).Hash.ToLower() } else { return 'assente' } }
# Copia del database (con -wal se c'è) in .tmp\r11\<nome>, poi controllo in sola lettura sulla copia.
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
function PluginsListed {
    $text = Claude @('plugin', 'list', '--json')
    try { return @(($text | ConvertFrom-Json)) } catch { return $null }
}
function PluginIds($list) {
    return @($list | ForEach-Object { if ($_.id) { $_.id } elseif ($_.name) { $_.name } } | Where-Object { $_ })
}
function Leftovers {
    $listed = PluginsListed
    $local = @(PluginIds $listed | Where-Object { $_ -like '*@plutonio-local' } | ForEach-Object { $_.Substring(0, $_.Length - '@plutonio-local'.Length) })
    return [ordered]@{
        marketplace_not_installed = @(Names (Join-Path $market 'plugins') | Where-Object { $local -notcontains $_ })
        cache_not_installed = @(Names $cache | Where-Object { $local -notcontains $_ })
        installed_from_plutonio_local = $local
    }
}

$claudeExe = ClaudeExe
Check 'Claude Code trovato (PATH o %USERPROFILE%\.local\bin)' ($null -ne $claudeExe) "$claudeExe"

if ($Step -eq 'check') {
    # 1. Plugin e connettori in Claude Code: i campioni dell'incidente non ci sono più.
    $listed = PluginsListed
    $ids = @(PluginIds $listed)
    $report.plugins = $ids
    $found = @($ids | Where-Object { $n = ($_ -split '@')[0]; $incident -contains $n })
    Check 'plugin dell''incidente assenti da Claude Code' ($null -ne $listed -and $found.Count -eq 0) "$(if ($found.Count) { $found -join ', ' } else { "$($ids.Count) plugin, nessuno dei cinque" })"
    $mcpList = Claude @('mcp', 'list')
    $report.mcp_list = "$mcpList"
    Check 'elenco dei connettori letto' ([bool]$mcpList) "$((("$mcpList" -split "`n") | Where-Object { $_ -match 'plutonio-brain' }) -join ' ')"
    # 2. Registrazione del connettore (H1).
    $reg = BrainRegistration
    $report.brain_registration = $reg
    Check 'connettore plutonio-brain registrato' ($reg.command) "$($reg.command) | $($reg.args) | $($reg.status)"
    $h1 = -not (SameDir $reg.data $dataDir)
    $report.h1_data_mismatch = $h1
    Check 'H1: --data registrato uguale alla cartella dei dati vera (FAIL = H1 confermata)' (-not $h1) "registrato: $($reg.data) | vera: $dataDir"
    # 3. Cartelle dei pacchetti (H2) e file del database.
    $pk = @(Get-ChildItem (Join-Path $env:LOCALAPPDATA 'Packages') -Directory -ErrorAction SilentlyContinue | ForEach-Object {
        $d = Join-Path $_.FullName 'LocalCache\Local\dev.plutonio.app'
        if (Test-Path $d) { [ordered]@{ package = $_.Name; files = @(Get-ChildItem $d -Recurse -File -ErrorAction SilentlyContinue | ForEach-Object { FileFacts $_.FullName }) } }
    })
    $report.h2_packaged_copies = $pk
    Check 'H2: nessuna copia di dev.plutonio.app nelle cartelle dei pacchetti (FAIL = H2 probabile)' ($pk.Count -eq 0) "$(($pk | ForEach-Object { $_.package }) -join ', ')"
    $report.db_files = @('plutonio.db', 'plutonio.db-wal', 'plutonio.db-shm' | ForEach-Object { FileFacts (Join-Path $dataDir $_) })
    Check 'file plutonio.db nella cartella vera' (Test-Path (Join-Path $dataDir 'plutonio.db')) (($report.db_files | ForEach-Object { "$(Split-Path -Leaf $_.path)=$(if ($_.exists) { "$($_.bytes) B $($_.modified_utc)" } else { 'assente' })" }) -join ' ')
    $running = @(Get-CimInstance Win32_Process -Filter "Name='plutonio-mcp.exe'" -ErrorAction SilentlyContinue | ForEach-Object {
        $parent = Get-CimInstance Win32_Process -Filter "ProcessId=$($_.ParentProcessId)" -ErrorAction SilentlyContinue
        [ordered]@{ pid = $_.ProcessId; command_line = $_.CommandLine; parent = "$($parent.Name)"; parent_path = "$($parent.ExecutablePath)" }
    })
    $report.mcp_running = $running
    Check 'connettori in corso letti (processo padre)' $true "$($running.Count) in corso$(if ($running.Count) { ': ' + (($running | ForEach-Object { "$($_.parent) -> $($_.command_line)" }) -join ' | ') })"
    # 4. Avvio a mano con gli stessi argomenti registrati.
    if ($reg.command -and (Test-Path $reg.command)) {
        $r = Mcp $reg.command $reg.data $reg.runtime
        $ok = McpOk $r
        $report.manual_start = [ordered]@{ result = $ok; exit = $r.exit; stderr = $r.stderr }
        Check 'avvio a mano con gli argomenti registrati: initialize e 6 strumenti' ($ok.initialize -and $ok.tools -eq 6) "uscita $($r.exit); stderr: $(("$($r.stderr)" -split "`n" | Select-Object -First 2) -join ' ')"
        Check 'avvio a mano: lo strumento «progetti» risponde' $ok.tool_ok "$($ok.tool_text.Substring(0, [Math]::Min(160, $ok.tool_text.Length)))"
    } else {
        Check 'programma del connettore registrato presente' $false "$($reg.command)"
    }
    # 5. Copia del database e controllo sulla copia.
    $db = InspectCopy 'copia'
    $report.db_copy = $db
    Check 'copia del database: integrity_check' ($db -and $db.integrity_check -eq 'ok') "$($db.integrity_check); versione $($db.schema_version) (supportata $($db.supported_version)); journal_mode $($db.journal_mode)"
    Check 'copia del database: catena del registro intatta' ($db -and $db.audit_intact -eq $true) "$($db.audit_events) eventi"
    $report.incident_rows = $db.incident_plugins
    Check 'righe dei plugin dell''incidente nei dati (solo conteggi)' ($null -ne $db) (($incident | ForEach-Object { $x = $db.incident_plugins.$_; "$_ c=$($x.components) g=$($x.standing_grants) i=$($x.installations_live)" }) -join '; ')
    # 6. Rapporto p9_08 dell'11 dicembre.
    $p908 = Join-Path $root '.tmp\p9-08\report.json'
    if (Test-Path $p908) {
        $pr = Get-Content $p908 -Raw | ConvertFrom-Json
        $conn = @($pr.checks | Where-Object { $_.name -like 'connettore*' })
        $report.p9_08 = [ordered]@{ started_at = $pr.started_at; connector_checks = $conn }
        Check 'rapporto p9_08 letto' $true "$($pr.started_at): $(($conn | ForEach-Object { "$($_.name)=$($_.ok)" }) -join '; ')"
    } else {
        Check 'rapporto p9_08 letto' $true 'non c''è (.tmp\p9-08\report.json)'
    }
    # 7. Elenco locale, cache e quarantena (solo nomi); impronte per -Step after.
    $mj = Join-Path $market '.claude-plugin\marketplace.json'
    $entries = $(if (Test-Path $mj) { @((Get-Content $mj -Raw | ConvertFrom-Json).plugins).Count } else { 'assente' })
    $report.plutonio_local = [ordered]@{ plugins = (Names (Join-Path $market 'plugins')); cache = (Names $cache); quarantine = (Names $quarantine); marketplace_entries = $entries }
    Check 'plutonio-local letto (solo nomi)' $true "$(@($report.plutonio_local.plugins).Count) cartelle, $entries voci in marketplace.json, $(@($report.plutonio_local.cache).Count) nella cache, $(@($report.plutonio_local.quarantine).Count) in quarantena"
    $report.fingerprints = [ordered]@{ plutonio_plugin = (TreeHash (Join-Path $market 'plugins\plutonio')); rules = (FileHash (Join-Path $cfgDir 'rules\plutonio.md')) }
    Check 'impronte del plugin «plutonio» e della regola salvate' $true "$($report.fingerprints.plutonio_plugin.Substring(0, [Math]::Min(12, $report.fingerprints.plutonio_plugin.Length))) / $($report.fingerprints.rules.Substring(0, [Math]::Min(12, $report.fingerprints.rules.Length)))"
    Finish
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

if ($Step -eq 'update') {
    $nsis = Join-Path $app 'target\release\bundle\nsis'
    $installer = Get-ChildItem $nsis -Filter "*_${ver}_*-setup.exe" -ErrorAction SilentlyContinue | Select-Object -First 1
    if (-not $installer) { Check "installatore $ver presente" $false 'eseguire prima build_windows.ps1'; Finish }
    $report.installer = [ordered]@{ file = $installer.Name; sha256 = (FileHash $installer.FullName) }
    Check "installatore $ver presente" $true "$($installer.Name)"
    $old = Get-ChildItem $nsis -Filter '*_1.0.6_*-setup.exe' -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($old) {
        $rb = Join-Path $out 'rollback'
        New-Item -ItemType Directory -Force -Path $rb | Out-Null
        Copy-Item -LiteralPath $old.FullName -Destination $rb -Force
        Check 'installatore 1.0.6 conservato per tornare indietro' (Test-Path (Join-Path $rb $old.Name)) "$rb\$($old.Name)"
    } else {
        Check 'installatore 1.0.6 conservato per tornare indietro' $true 'non più presente: si ricompila dal commit c9b5fbb se serve'
    }
    if (@(Get-Process -Name 'plutonio-desktop' -ErrorAction SilentlyContinue).Count -gt 0) { Check 'Plutonio chiuso prima dell''aggiornamento' $false 'chiudere Plutonio e rilanciare'; Finish }
    Check 'Plutonio chiuso prima dell''aggiornamento' $true
    $built = Join-Path $app 'desktop\resources\plutonio-mcp.exe'
    $builtSha = FileHash $built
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
    Check 'schema ancora 9 (nessuna migrazione nella 1.1.0)' ($after -and $after.schema_version -eq 9) "versione $($after.schema_version)"
    Check 'componenti e progetti conservati' ($after -and $after.components -eq $before.components -and $after.projects -eq $before.projects) "$($after.components) componenti, $($after.projects) progetti"
    Check 'registro conservato e catena intatta' ($after -and $after.audit_intact -eq $true -and $after.audit_events -ge $before.audit_events) "$($before.audit_events) -> $($after.audit_events) eventi"
    Check 'evento d''incidente INC-2026-12-12-01 presente una volta' ($after -and $after.incident_events -eq 1) "$($after.incident_events)"
    Check 'voce howardhsieh assente dai componenti previsti' ($after -and $after.howardhsieh_expected -eq 0) "$($after.howardhsieh_expected)"
    $mcp = Join-Path $inst.dir 'plutonio-mcp.exe'
    $mcpSha = FileHash $mcp
    Check 'plutonio-mcp.exe accanto all''app, uguale a quello compilato' ($mcpSha -ne 'assente' -and $mcpSha -eq $builtSha) "$mcp $mcpSha"
    $reg = BrainRegistration
    $report.brain_registration = $reg
    $data = $(if ($reg.data) { $reg.data } else { $dataDir })
    $diag = $(if ($mcpSha -ne 'assente') { (& $mcp --diagnose --data $data 2>$null | Out-String) } else { '' })
    try { $d = $diag | ConvertFrom-Json } catch { $d = $null }
    $report.diagnose = $d
    Check 'plutonio-mcp --diagnose con gli argomenti registrati: dati alla versione giusta' ($d -and $d.found -eq $d.supported) "cartella $data; trovata $($d.found), supportata $($d.supported); in pacchetto: $($d.packaged.packaged)"
    Finish
}

if ($Step -eq 'after') {
    $mcpList = Claude @('mcp', 'list')
    $line = (("$mcpList" -split "`n") | Where-Object { $_ -match 'plutonio-brain' } | Select-Object -First 1)
    Check 'plutonio-brain «Connected» in claude mcp list' ("$line" -match 'Connected') "$line"
    $reg = BrainRegistration
    $report.brain_registration = $reg
    Check 'connettore registrato con la cartella dei dati vera' (SameDir $reg.data $dataDir) "registrato: $($reg.data)"
    $good = 0; $runs = @()
    if ($reg.command -and (Test-Path $reg.command)) {
        for ($i = 1; $i -le 10; $i++) {
            $ok = McpOk (Mcp $reg.command $reg.data $reg.runtime)
            $runs += $ok
            if ($ok.initialize -and $ok.tools -eq 6 -and $ok.tool_ok) { $good++ }
        }
    }
    $report.mc01 = $runs
    Check 'MC-01: 10 avvii di fila con gli argomenti registrati' ($good -eq 10) "$good su 10"
    $missing = Join-Path $out 'cartella-dati-inesistente'
    if (Test-Path $missing) { Remove-Item -Recurse -Force $missing }
    if ($reg.command -and (Test-Path $reg.command)) {
        $r = Mcp $reg.command $missing $null
        $ok = McpOk $r
        $report.er04 = [ordered]@{ stderr = $r.stderr; result = $ok }
        Check 'ER-04: guasto simulato segnalato con frase chiara' ($ok.initialize -and -not $ok.tool_ok -and "$($r.stderr)$($ok.tool_text)" -match 'Second Brain non è disponibile') "$(("$($r.stderr)" -split "`n" | Select-Object -First 1))"
    }
    $prev = Join-Path $out 'check-report.json'
    if (Test-Path $prev) {
        $c = Get-Content $prev -Raw | ConvertFrom-Json
        $now = [ordered]@{ plutonio_plugin = (TreeHash (Join-Path $market 'plugins\plutonio')); rules = (FileHash (Join-Path $cfgDir 'rules\plutonio.md')) }
        $report.fingerprints = $now
        Check 'plugin «plutonio» com''era prima di «Ripara»' ($now.plutonio_plugin -eq $c.fingerprints.plutonio_plugin) "$($now.plutonio_plugin)"
        Check 'rules\plutonio.md com''era prima di «Ripara»' ($now.rules -eq $c.fingerprints.rules) "$($now.rules)"
    } else {
        Check 'rapporto di -Step check presente per il confronto' $false $prev
    }
    $db = InspectCopy 'finale'
    $report.db_copy = $db
    Check 'voce howardhsieh assente e nessun consenso sui plugin dell''incidente' ($db -and $db.howardhsieh_expected -eq 0 -and (@($incident | Where-Object { $db.incident_plugins.$_.standing_grants -gt 0 }).Count -eq 0)) "consensi automatici in tutto: $($db.standing_grants)"
    $left = Leftovers
    $report.cleanup_left = $left
    Check 'resti di plutonio-local lasciati da Valerio (solo nomi)' $true "cartelle non installate: $(@($left.marketplace_not_installed) -join ', '); cache: $(@($left.cache_not_installed) -join ', ')"
    Finish
}
