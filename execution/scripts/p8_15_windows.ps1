# P8-15 — Raccolta firmata con la chiave vera protetta da Windows (Fase 8, tappa 8.7, blueprint §11). Col «sì» scritto di Valerio.
# Uso, dalla radice del repository:
#   powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\p8_15_windows.ps1
# Che cosa fa, tutto dentro .tmp\p8-15-<ora> (copia dei dati di Plutonio e un secondo archivio vuoto):
#  1. crea la chiave di firma, protetta da Windows (DPAPI) per il tuo utente: controlla che il file sia il contenitore protetto;
#  2. importa, verifica e approva una skill di prova (MIT) e crea una raccolta firmata;
#  3. la reimporta (deve risultare «firmata da me»), la importa nel secondo archivio (chiave sconosciuta: chiede se
#     fidarsi, poi «fidata»), e ne importa una copia manomessa (deve essere rifiutata con il motivo).
# Niente rete, niente abbonamento, niente pubblicazione: la raccolta resta in .tmp. Non tocca i dati veri di Plutonio.
. (Join-Path $PSScriptRoot 'p8_common.ps1')
$out = Join-Path $root ('.tmp\p8-15-' + (Get-Date).ToUniversalTime().ToString('yyyyMMdd-HHmmss'))
New-Item -ItemType Directory -Force -Path $out | Out-Null
$report.data = CopyData (Join-Path $out 'data')
New-Item -ItemType Directory -Force -Path (Join-Path $out 'data-altro') | Out-Null
$exe = BuildExample $false
if ($script:failed -gt 0) { Finish }
$t = Step $exe 'controlli della raccolta firmata' (Join-Path $out 'collection.json') @('collection', $out, (Join-Path $out 'collection.json'))
$report.key = $t.key
Finish
