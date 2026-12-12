# Costruisce e prova Plutonio su Windows (Fase 1, tappa 1.5).
# Uso, dalla radice del repository:  powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\build_windows.ps1
# Non installa nulla nel sistema, non usa la rete oltre al download delle dipendenze fissate, e usa una
# cartella dati temporanea: i dati veri di Plutonio (%LOCALAPPDATA%\dev.plutonio.app\data) non vengono toccati.
$ErrorActionPreference = 'Continue'
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$app = Join-Path $root 'app'
$out = Join-Path $root '.tmp\build-windows'
New-Item -ItemType Directory -Force -Path $out | Out-Null
$report = [ordered]@{ started_at = (Get-Date).ToUniversalTime().ToString('o'); steps = @() }

function Step($name, [scriptblock]$body) {
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $global:LASTEXITCODE = 0
    $log = Join-Path $out (($name -replace '[^a-zA-Z0-9]+', '-') + '.log')
    & $body *> $log
    $code = $global:LASTEXITCODE
    $sw.Stop()
    $ok = ($code -eq 0)
    $script:report.steps += [ordered]@{ name = $name; ok = $ok; exit_code = $code; seconds = [math]::Round($sw.Elapsed.TotalSeconds, 1); log = $log }
    Write-Host ("{0}  {1}  ({2} s)" -f $(if ($ok) { 'PASS' } else { 'FAIL' }), $name, [math]::Round($sw.Elapsed.TotalSeconds, 1))
    return $ok
}

$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
$commit = (git -C $root rev-parse HEAD)
$report.commit = $commit
$report.versions = [ordered]@{
    rustc = (rustc --version); cargo = (cargo --version); node = (node --version); npm = (npm --version)
}

$ok = $true
$ok = (Step 'core-tests' { Set-Location $app; cargo test --locked --no-fail-fast }) -and $ok
$ok = (Step 'ui-install' { Set-Location (Join-Path $app 'ui'); npm ci }) -and $ok
$ok = (Step 'ui-build' { Set-Location (Join-Path $app 'ui'); npm run build }) -and $ok
# Fase 7: libreria ONNX Runtime 1.31.1 ufficiale di Microsoft (GitHub), per la ricerca per significato.
# Si scarica una volta in .tmp\ort-cache, si controllano le impronte fissate (zip e dll) e la dll va nell'installatore.
$ok = (Step 'ort-runtime' {
    $ortVer = '1.31.1'
    $cache = Join-Path $root '.tmp\ort-cache'
    New-Item -ItemType Directory -Force -Path $cache | Out-Null
    $zip = Join-Path $cache "onnxruntime-win-x64-$ortVer.zip"
    if (-not (Test-Path $zip) -or (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower() -ne '5869e26bb25314375f2d5ef1877e3ea06b1543d6c710e6e4a1ec2f7177ab4b2c') {
        Invoke-WebRequest -UseBasicParsing -Uri "https://github.com/microsoft/onnxruntime/releases/download/v$ortVer/onnxruntime-win-x64-$ortVer.zip" -OutFile $zip
    }
    $zipSha = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
    if ($zipSha -ne '5869e26bb25314375f2d5ef1877e3ea06b1543d6c710e6e4a1ec2f7177ab4b2c') { Write-Output "impronta dello zip diversa: $zipSha"; $global:LASTEXITCODE = 1; return }
    Expand-Archive -Path $zip -DestinationPath (Join-Path $cache 'ort') -Force
    $dll = Get-ChildItem (Join-Path $cache 'ort') -Recurse -Filter 'onnxruntime.dll' | Select-Object -First 1
    $dllSha = (Get-FileHash $dll.FullName -Algorithm SHA256).Hash.ToLower()
    if ($dllSha -ne 'cb2fa518b18356617f6f9f460c012501da2819ec7e5c1d80bd8f5de20492db0c') { Write-Output "impronta della dll diversa: $dllSha"; $global:LASTEXITCODE = 1; return }
    $res = Join-Path $app 'desktop\resources'
    New-Item -ItemType Directory -Force -Path $res | Out-Null
    Copy-Item $dll.FullName (Join-Path $res 'onnxruntime.dll') -Force
    Write-Output "onnxruntime.dll $ortVer copiata, sha256 $dllSha"
}) -and $ok
# Fase 9 (tappa 9.9, D-38): il programma del connettore `plutonio-brain`, che Claude Code avvia per leggere il Second Brain.
$ok = (Step 'mcp-brain' {
    Set-Location $app
    cargo build --release --locked -p plutonio-mcp
    if ($LASTEXITCODE -ne 0) { return }
    $res = Join-Path $app 'desktop\resources'
    New-Item -ItemType Directory -Force -Path $res | Out-Null
    Copy-Item (Join-Path $app 'target\release\plutonio-mcp.exe') (Join-Path $res 'plutonio-mcp.exe') -Force
    Write-Output "plutonio-mcp.exe copiato, sha256 $((Get-FileHash (Join-Path $res 'plutonio-mcp.exe') -Algorithm SHA256).Hash.ToLower())"
}) -and $ok
# 1.5.0 (D-61): il programma degli hook, che Claude Code avvia per il plugin generato `plutonio-hooks`.
$ok = (Step 'hook' {
    Set-Location $app
    cargo build --release --locked -p plutonio-hook
    if ($LASTEXITCODE -ne 0) { return }
    $res = Join-Path $app 'desktop\resources'
    New-Item -ItemType Directory -Force -Path $res | Out-Null
    Copy-Item (Join-Path $app 'target\release\plutonio-hook.exe') (Join-Path $res 'plutonio-hook.exe') -Force
    Write-Output "plutonio-hook.exe copiato, sha256 $((Get-FileHash (Join-Path $res 'plutonio-hook.exe') -Algorithm SHA256).Hash.ToLower())"
}) -and $ok
$ok = (Step 'desktop-install' { Set-Location (Join-Path $app 'desktop'); npm ci }) -and $ok
$ok = (Step 'tauri-build' { Set-Location (Join-Path $app 'desktop'); npx tauri build }) -and $ok

$exe = Join-Path $app 'target\release\plutonio-desktop.exe'
# L'installer della versione appena compilata: nella cartella possono restare quelli delle build precedenti.
$version = (Get-Content (Join-Path $app 'desktop\tauri.conf.json') -Raw -Encoding UTF8 | ConvertFrom-Json).version
$report.version = $version
$installer = Get-ChildItem (Join-Path $app 'target\release\bundle\nsis') -Filter "*_$($version)_*-setup.exe" -ErrorAction SilentlyContinue | Select-Object -First 1
if ($installer) {
    $report.installer = [ordered]@{
        file = $installer.Name
        megabytes = [math]::Round($installer.Length / 1MB, 2)
        sha256 = (Get-FileHash $installer.FullName -Algorithm SHA256).Hash.ToLower()
    }
}
if (Test-Path $exe) { $report.exe_megabytes = [math]::Round((Get-Item $exe).Length / 1MB, 2) }

# Avvio di prova dalla cartella di build, senza installare, su dati temporanei.
# Per dimostrare che i dati veri non vengono toccati si confronta l'ora di modifica del loro database prima e dopo.
$realDb = Join-Path $env:LOCALAPPDATA 'dev.plutonio.app\data\plutonio.db'
$realDbBefore = $(if (Test-Path $realDb) { (Get-Item $realDb).LastWriteTimeUtc.ToString('o') } else { $null })
if (Test-Path $exe) {
    $data = Join-Path $out ('data-' + [Guid]::NewGuid().ToString('N').Substring(0, 8))
    $env:PLUTONIO_DATA_DIR = $data
    $starts = @()
    $alive = $true
    for ($i = 0; $i -lt 5; $i++) {
        $sw = [Diagnostics.Stopwatch]::StartNew()
        $p = Start-Process -FilePath $exe -PassThru
        $window = $false
        while ($sw.ElapsedMilliseconds -lt 15000) {
            $p.Refresh()
            if ($p.HasExited) { break }
            if ($p.MainWindowHandle -ne 0) { $window = $true; break }
            Start-Sleep -Milliseconds 20
        }
        $sw.Stop()
        if ($window) { $starts += $sw.ElapsedMilliseconds } else { $alive = $false }
        Start-Sleep -Seconds 3
        $p.Refresh()
        if ($p.HasExited) { $alive = $false } else {
            if ($i -eq 4) {
                $tree = @(Get-CimInstance Win32_Process | Where-Object { $_.ProcessId -eq $p.Id -or $_.ParentProcessId -eq $p.Id })
                $report.idle_processes = $tree.Count
                $report.idle_working_set_mb = [math]::Round((($tree | ForEach-Object { (Get-Process -Id $_.ProcessId -ErrorAction SilentlyContinue).WorkingSet64 }) | Measure-Object -Sum).Sum / 1MB, 1)
            }
            # Chiusura forzata (P1-11 sull'app vera): il database deve restare integro al riavvio successivo.
            Stop-Process -Id $p.Id -Force
            Start-Sleep -Milliseconds 500
        }
    }
    Remove-Item Env:\PLUTONIO_DATA_DIR
    $report.smoke = [ordered]@{
        window_appeared_all_runs = ($starts.Count -eq 5)
        stayed_alive = $alive
        window_ms = $starts
        window_ms_avg = $(if ($starts.Count) { [math]::Round(($starts | Measure-Object -Average).Average) } else { $null })
        database_created = (Test-Path (Join-Path $data 'plutonio.db'))
        log_created = (Test-Path (Join-Path $data 'logs\plutonio.log'))
        data_dir_entries = @(Get-ChildItem $data -ErrorAction SilentlyContinue | ForEach-Object { $_.Name })
        real_data_db_modified = ($realDbBefore -ne $(if (Test-Path $realDb) { (Get-Item $realDb).LastWriteTimeUtc.ToString('o') } else { $null }))
    }
    $ok = $ok -and $report.smoke.window_appeared_all_runs -and $alive -and $report.smoke.database_created
}
else { $ok = $false }

$report.ok = $ok
$report.finished_at = (Get-Date).ToUniversalTime().ToString('o')
$json = Join-Path $out 'report.json'
$report | ConvertTo-Json -Depth 6 | Set-Content -Path $json -Encoding UTF8
Write-Host ""
Get-Content $json
if ($ok) { exit 0 } else { exit 1 }
