# P8-14 — Prova vera con Gemini CLI sul PC (Fase 8, tappa 8.7, blueprint §11). In due passi, ognuno col «sì» scritto di Valerio.
# Uso, dalla radice del repository:
#   powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\p8_14_windows.ps1 -Step setup
#     installa Gemini CLI 0.72.1 (pacchetto npm ufficiale @google/gemini-cli, licenza Apache-2.0, versione fissata).
#     Poi Valerio apre PowerShell, scrive `gemini`, sceglie «Sign in with Google» con il suo account e chiude con /quit.
#     Plutonio non vede né salva l'accesso.
#   powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\p8_14_windows.ps1 -Step test
#     1. copia i dati di Plutonio in .tmp\p8-14-<ora>\data;
#     2. con i soli comandi dell'interfaccia (cargo example p8_pc): importa, verifica e approva una skill di prova con licenza MIT
#        e una parola d'ordine nuova, e la installa nella cartella vera delle skill di Gemini (%USERPROFILE%\.gemini\skills);
#     3. `gemini skills list` la deve elencare; `gemini -p` in una cartella vuota deve rispondere con la parola d'ordine
#        (che Gemini può sapere solo leggendo la skill): una sola domanda, con il tuo account Google (livello gratuito);
#     4. la mette da parte (Gemini non la vede), la riattiva (la vede), la rimuove (sparisce);
#     5. controlla che in %USERPROFILE%\.gemini nulla sia cambiato fuori da skills (impostazioni, accesso).
# Gemini parte con `--allowed-tools activate_skill`: in modo non interattivo Gemini 0.72.1 rifiuta di attivare le skill
# se non è permesso esplicitamente (regola «Headless Denial» nel sorgente, policies/write.toml). Nessun altro strumento
# è permesso: Gemini non può scrivere file né lanciare comandi. Non tocca Claude Code né i dati veri di Plutonio.
param([ValidateSet('setup', 'test')][string]$Step = 'test')
. (Join-Path $PSScriptRoot 'p8_common.ps1')
$out = Join-Path $root ('.tmp\p8-14-' + $Step + '-' + (Get-Date).ToUniversalTime().ToString('yyyyMMdd-HHmmss'))
New-Item -ItemType Directory -Force -Path $out | Out-Null
$want = '0.72.1'
function GeminiCmd { Get-Command gemini.cmd -ErrorAction SilentlyContinue | Select-Object -First 1 }
function Strip($s) { ("$s" -replace ([string][char]27 + '\[[0-9;]*m'), '') }
# Lancia Gemini con un tempo massimo; restituisce codice e uscita.
function RunGemini($argLine, $cwd, $seconds) {
    $g = GeminiCmd
    $o = Join-Path $out ('gemini-' + [guid]::NewGuid().ToString('N').Substring(0, 6))
    # Ingresso vuoto: se Gemini chiede qualcosa (per esempio l'accesso) non resta in attesa.
    [IO.File]::WriteAllText("$o.in", '')
    $p = Start-Process -FilePath $g.Source -ArgumentList $argLine -WorkingDirectory $cwd -NoNewWindow -PassThru -RedirectStandardOutput "$o.out" -RedirectStandardError "$o.err" -RedirectStandardInput "$o.in"
    if (-not $p.WaitForExit($seconds * 1000)) { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue; return @{ code = -1; text = 'tempo scaduto' } }
    $text = Strip ((Get-Content "$o.out" -Raw -Encoding UTF8) + "`n" + (Get-Content "$o.err" -Raw -Encoding UTF8))
    return @{ code = $p.ExitCode; text = $text }
}

if ($Step -eq 'setup') {
    $node = "$(node --version 2>$null)".Trim()
    Check 'Node.js 20 o più recente' ($node -match '^v(\d+)\.' -and [int]$Matches[1] -ge 20) $node
    $before = GeminiCmd
    $report.gemini_before = $(if ($before) { "$(& $before.Source --version 2>$null)".Trim() } else { 'assente' })
    npm install -g "@google/gemini-cli@$want"
    Check 'installazione di Gemini CLI con npm' ($LASTEXITCODE -eq 0)
    $g = GeminiCmd
    $v = $(if ($g) { "$(& $g.Source --version 2>$null)".Trim() } else { '' })
    Check "Gemini CLI $want installato" ($v -eq $want) "$($g.Source) $v"
    Write-Host ""
    Write-Host "Ora: apri PowerShell, scrivi  gemini  e premi Invio, scegli «Sign in with Google», entra con il tuo account, poi scrivi /quit."
    Finish
}

# Passo «test»
$g = GeminiCmd
$v = $(if ($g) { "$(& $g.Source --version 2>$null)".Trim() } else { '' })
Check "Gemini CLI $want presente" ($v -eq $want) "$($g.Source) $v"
if ($v -ne $want) { Finish }
$gemHome = Join-Path $env:USERPROFILE '.gemini'
$settings = Join-Path $gemHome 'settings.json'
$settingsBefore = $(if (Test-Path $settings) { (Get-FileHash $settings -Algorithm SHA256).Hash } else { 'absent' })
$dest = Join-Path $gemHome 'skills\plutonio-prova-p8-14'
Check 'nessuna skill di prova rimasta da una prova precedente' (-not (Test-Path $dest)) $dest
if (Test-Path $dest) { Finish }
$report.data = CopyData (Join-Path $out 'data')
$exe = BuildExample $false
if ($script:failed -gt 0) { Finish }
$empty = Join-Path $out 'vuota'
New-Item -ItemType Directory -Force -Path $empty | Out-Null
function Listed { $r = RunGemini 'skills list' $empty 120; $script:report.lists += , $r.text; return ($r.text -match 'plutonio-prova-p8-14') }
$report.lists = @()

$t = Step $exe 'Plutonio installa la skill nella cartella di Gemini' (Join-Path $out 'install.json') @('skill', 'install', $out, (Join-Path $out 'install.json'))
$word = $t.codeword
Check '`gemini skills list` la elenca' (Listed)
$sw = [Diagnostics.Stopwatch]::StartNew()
$ans = RunGemini '-p "Usa la skill plutonio-prova-p8-14 e dimmi la parola della prova P8-14." --allowed-tools activate_skill --skip-trust' $empty 300
$report.answer = [ordered]@{ seconds = [math]::Round($sw.Elapsed.TotalSeconds); code = $ans.code; text = $ans.text }
if ($ans.text -match 'authentication page') { Write-Host 'Gemini non ha un accesso salvato: apri PowerShell, scrivi gemini, entra con «Sign in with Google» e fai una domanda di prova; poi rilancia.' }
Check 'Gemini usa la skill: risponde con la parola d''ordine' ($word -and $ans.text -match [regex]::Escape($word)) "$word; codice $($ans.code); $($ans.text.Trim() | Select-Object -First 1)"

Step $exe 'Plutonio mette da parte la skill' (Join-Path $out 'disable.json') @('skill', 'disable', $out, (Join-Path $out 'disable.json')) | Out-Null
Check 'messa da parte: Gemini non la elenca più' (-not (Listed))
Step $exe 'Plutonio riattiva la skill' (Join-Path $out 'enable.json') @('skill', 'enable', $out, (Join-Path $out 'enable.json')) | Out-Null
Check 'riattivata: Gemini la elenca di nuovo' (Listed)
Step $exe 'Plutonio rimuove la skill' (Join-Path $out 'remove.json') @('skill', 'remove', $out, (Join-Path $out 'remove.json')) | Out-Null
Check 'rimossa: Gemini non la elenca, cartella tolta' ((-not (Listed)) -and -not (Test-Path $dest))
$settingsAfter = $(if (Test-Path $settings) { (Get-FileHash $settings -Algorithm SHA256).Hash } else { 'absent' })
Check 'impostazioni di Gemini (settings.json) invariate' ($settingsBefore -eq $settingsAfter)
Finish
