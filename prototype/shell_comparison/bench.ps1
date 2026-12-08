# Misure del prototipo shell (Fase 0). Uso:
#   powershell -File bench.ps1 -Shell tauri -Exe <percorso exe> [-Runs 5]
# Avvia l'eseguibile compilato (senza installarlo), con --bench <file>: l'app scrive i tempi e si chiude da sola.
# Poi lo avvia una volta senza flag, attende 10 s a riposo, somma la memoria dell'albero di processi e lo chiude.
param(
  [Parameter(Mandatory)][ValidateSet('tauri', 'electron')][string]$Shell,
  [Parameter(Mandatory)][string]$Exe,
  [int]$Runs = 5
)
$ErrorActionPreference = 'Stop'
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$out = Join-Path $here 'bench-out'
$rt = Join-Path $here '.runtime'
New-Item -ItemType Directory -Force $out, $rt | Out-Null
$env:PLUTONIO_DB_DIR = $rt

function Get-Tree([int]$root) {
  $all = Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId, Name
  $ids = [System.Collections.Generic.List[int]]::new(); $ids.Add($root)
  $i = 0
  while ($i -lt $ids.Count) {
    foreach ($c in $all | Where-Object { $_.ParentProcessId -eq $ids[$i] }) { if (-not $ids.Contains([int]$c.ProcessId)) { $ids.Add([int]$c.ProcessId) } }
    $i++
  }
  return $all | Where-Object { $ids.Contains([int]$_.ProcessId) }
}

$runsData = @()
for ($r = 1; $r -le $Runs; $r++) {
  $f = Join-Path $out "$Shell-run$r.json"
  Remove-Item $f -ErrorAction SilentlyContinue
  $launch = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
  $p = Start-Process -FilePath $Exe -ArgumentList '--bench', "`"$f`"" -PassThru
  if (-not $p.WaitForExit(120000)) { $p.Kill(); throw "timeout al giro $r" }
  $exitMs = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
  $j = Get-Content $f -Raw | ConvertFrom-Json
  $runsData += [pscustomobject]@{
    run = $r
    launchToReadyMs = [math]::Round($j.readyEpochMs - $launch, 1)
    mainToReadyMs = [math]::Round($j.readyEpochMs - $j.processStartEpochMs, 1)
    dbInitMs = [math]::Round($j.dbInitMs, 2)
    launchToExitMs = $exitMs - $launch
    json = $j
  }
  Start-Sleep -Milliseconds 1500
}

# FTS: mediana e massimo su tutte le ripetizioni di tutti i giri (5 giri x 5 ripetizioni per query)
$fts = $runsData | ForEach-Object { $_.json.results.fts }
$ftsByQ = $fts | Group-Object q | ForEach-Object {
  $rtv = @($_.Group | ForEach-Object roundtripMs | Sort-Object)
  $bev = @($_.Group | ForEach-Object backendMs | Sort-Object)
  [pscustomobject]@{
    query = $_.Name; total = $_.Group[0].total
    roundtripMedianMs = [math]::Round($rtv[[int]($rtv.Count / 2)], 2)
    backendMedianMs = [math]::Round($bev[[int]($bev.Count / 2)], 2)
    roundtripMaxMs = [math]::Round(($rtv | Measure-Object -Maximum).Maximum, 2)
  }
}
$tools = $runsData | ForEach-Object { $_.json.results.tools } | Group-Object program | ForEach-Object {
  [pscustomobject]@{
    program = $_.Name
    allOk = -not ($_.Group | Where-Object { -not $_.ok })
    output = $_.Group[0].stdout.Trim()
    roundtripAvgMs = [math]::Round(($_.Group | Measure-Object roundtripMs -Average).Average, 1)
  }
}

# Memoria dopo 10 s a riposo
$p = Start-Process -FilePath $Exe -PassThru
Start-Sleep -Seconds 10
$tree = Get-Tree $p.Id
$procs = foreach ($t in $tree) { Get-Process -Id $t.ProcessId -ErrorAction SilentlyContinue }
$mem = [pscustomobject]@{
  processes = @($procs).Count
  names = (($procs | Group-Object ProcessName | ForEach-Object { "$($_.Name) x$($_.Count)" }) -join ', ')
  workingSetMB = [math]::Round((($procs | Measure-Object WorkingSet64 -Sum).Sum) / 1MB, 1)
  privateMB = [math]::Round((($procs | Measure-Object PrivateMemorySize64 -Sum).Sum) / 1MB, 1)
}
foreach ($t in ($tree | Sort-Object ProcessId -Descending)) { Stop-Process -Id $t.ProcessId -Force -ErrorAction SilentlyContinue }

$launchVals = $runsData | ForEach-Object launchToReadyMs
$summary = [pscustomobject]@{
  shell = $Shell
  exe = $Exe
  runs = $runsData | Select-Object run, launchToReadyMs, mainToReadyMs, dbInitMs, launchToExitMs
  launchToReadyAvgMs = [math]::Round(($launchVals | Measure-Object -Average).Average, 1)
  launchToReadyMinMs = ($launchVals | Measure-Object -Minimum).Minimum
  launchToReadyMaxMs = ($launchVals | Measure-Object -Maximum).Maximum
  fts = $ftsByQ
  tools = $tools
  notAllowedProgram = $runsData[0].json.results.notAllowedProgram
  idleMemory10s = $mem
}
$summary | ConvertTo-Json -Depth 6 | Set-Content -Encoding utf8 (Join-Path $out "$Shell-summary.json")
$summary | ConvertTo-Json -Depth 6
