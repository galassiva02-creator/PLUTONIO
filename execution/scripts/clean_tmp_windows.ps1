# Pulizia della cartella .tmp del repository sul PC (resto della Fase 7). Mai senza il «sì» scritto di Valerio.
# Uso, dalla radice del repository:
#   powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\clean_tmp_windows.ps1
#     elenca soltanto: cartelle in .tmp, dimensione, data. Non cancella nulla. L'elenco va anche in .tmp\clean-list.json.
#   powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\clean_tmp_windows.ps1 -Delete p5-15,p5-16
#     cancella solo le cartelle nominate (nomi esatti, niente caratteri jolly), solo dentro .tmp.
# `ort-cache` serve a build_windows.ps1 (si riscarica, ma sono circa 60 MB): conviene tenerla.
param([string[]]$Delete)
$ErrorActionPreference = 'Continue'
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$tmp = Join-Path $root '.tmp'
if (-not (Test-Path $tmp)) { Write-Host 'Non c''è la cartella .tmp: niente da fare.'; exit 0 }
function SizeMb($p) { [math]::Round(((Get-ChildItem $p -Recurse -Force -File -ErrorAction SilentlyContinue | Measure-Object Length -Sum).Sum) / 1MB, 1) }
if (-not $Delete) {
    $rows = Get-ChildItem $tmp -Force | Sort-Object Name | ForEach-Object {
        [pscustomobject]@{ name = $_.Name; folder = $_.PSIsContainer; megabytes = $(if ($_.PSIsContainer) { SizeMb $_.FullName } else { [math]::Round($_.Length / 1MB, 1) }); modified_utc = $_.LastWriteTimeUtc.ToString('yyyy-MM-dd HH:mm') }
    }
    $rows | ForEach-Object { Write-Host ("{0,-40} {1,10} MB  {2}" -f $_.name, $_.megabytes, $_.modified_utc) }
    $total = ($rows | Measure-Object -Property megabytes -Sum).Sum
    Write-Host ("Totale: {0} MB in {1} elementi. Nulla è stato cancellato." -f [math]::Round($total, 1), @($rows).Count)
    [IO.File]::WriteAllText((Join-Path $tmp 'clean-list.json'), (@($rows) | ConvertTo-Json -Depth 4), (New-Object System.Text.UTF8Encoding($false)))
    exit 0
}
$failed = 0
# Con -File i nomi separati da virgole arrivano come un solo testo: si dividono qui.
$names = @($Delete | ForEach-Object { $_ -split "," } | ForEach-Object { $_.Trim() } | Where-Object { $_ })
foreach ($name in $names) {
    if ($name -match '[\\/*?]' -or $name -in @('.', '..', '')) { Write-Host "RIFIUTATO  $name (nome non valido)"; $failed++; continue }
    $p = Join-Path $tmp $name
    if (-not (Test-Path $p)) { Write-Host "ASSENTE    $name"; continue }
    $full = (Resolve-Path $p).Path
    if (-not $full.StartsWith((Resolve-Path $tmp).Path + '\')) { Write-Host "RIFIUTATO  $name (fuori da .tmp)"; $failed++; continue }
    $mb = SizeMb $full
    Remove-Item -Recurse -Force -Path $full -ErrorAction SilentlyContinue
    if (Test-Path $full) { Write-Host "NON RIUSCITO $name"; $failed++ } else { Write-Host "CANCELLATO $name ($mb MB)" }
}
exit $(if ($failed -eq 0) { 0 } else { 1 })
