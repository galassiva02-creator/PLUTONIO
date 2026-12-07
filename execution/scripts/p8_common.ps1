# Parti comuni delle prove della Fase 8 sul PC (tappa 8.7). Non si lancia da solo: lo caricano p8_14, p8_15 e p8_16.
$ErrorActionPreference = 'Continue'
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$app = Join-Path $root 'app'
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\.local\bin;$env:APPDATA\npm;$env:Path"
$utf8 = New-Object System.Text.UTF8Encoding($false)
$report = [ordered]@{ started_at = (Get-Date).ToUniversalTime().ToString('o'); commit = (git -C $root rev-parse HEAD); checks = @() }
$script:failed = 0
function Check($name, $ok, $detail = '') {
    $script:report.checks += [ordered]@{ name = $name; ok = [bool]$ok; detail = "$detail" }
    if (-not $ok) { $script:failed++ }
    Write-Host ("{0}  {1}  {2}" -f $(if ($ok) { 'PASS' } else { 'FAIL' }), $name, $detail)
}
function Finish {
    $script:report.ok = ($script:failed -eq 0)
    $script:report.finished_at = (Get-Date).ToUniversalTime().ToString('o')
    [IO.File]::WriteAllText((Join-Path $out 'report.json'), ($script:report | ConvertTo-Json -Depth 12), $utf8)
    Write-Host ""; Write-Host "Rapporto: $(Join-Path $out 'report.json')"
    if ($script:failed -eq 0) { exit 0 } else { exit 1 }
}
# Copia dei dati di Plutonio (i dati veri non vengono aperti).
function CopyData($dest) {
    $real = Join-Path $env:LOCALAPPDATA 'dev.plutonio.app\data'
    if (Test-Path (Join-Path $real 'plutonio.db')) { Copy-Item -Recurse -Path $real -Destination $dest; return 'copia dei dati di Plutonio' }
    New-Item -ItemType Directory -Force -Path $dest | Out-Null
    return 'dati vuoti (Plutonio non ha ancora dati su questo PC)'
}
function BuildExample($offline) {
    # L'uscita di cargo va anche in build.log, così l'errore si legge dal rapporto.
    $log = Join-Path $out 'build.log'
    $flag = $(if ($offline) { '--offline ' } else { '' })
    Push-Location $app
    cmd /c "cargo build $flag--locked --release -p plutonio-ecosystem --example p8_pc 2>&1" | Tee-Object -FilePath $log | Out-Host
    $ok = ($LASTEXITCODE -eq 0)
    Pop-Location
    $tail = $(if (-not $ok -and (Test-Path $log)) { (Get-Content $log | Select-Object -Last 25) -join "`n" } else { '' })
    Check 'compilazione della prova' $ok $tail
    return (Join-Path $app 'target\release\examples\p8_pc.exe')
}
# Lancia un passo della prova e ne riporta i controlli nel rapporto.
function Step($exe, $label, $json, [string[]]$args2) {
    # Out-Host: l'uscita del programma va a schermo, non nel valore restituito.
    & $exe @args2 | Out-Host
    $code = $LASTEXITCODE
    $t = $null
    try { $t = Get-Content $json -Raw -Encoding UTF8 | ConvertFrom-Json } catch {}
    $n = @($t.checks).Count; $okN = @($t.checks | Where-Object { $_.ok }).Count
    Check $label ($code -eq 0) "$okN/$n"
    return $t
}
