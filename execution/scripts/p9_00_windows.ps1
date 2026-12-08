# Tappa 9.0 (Fase 9, blueprint §8): prova di SOLA LETTURA sul PC per il primo avvio guidato.
# Non installa nulla, non cambia impostazioni, non apre il browser. Usa solo:
#   winget --version, winget show Anthropic.ClaudeCode (legge la scheda del pacchetto, non installa),
#   claude --version, claude auth status (si tiene solo il tipo di accesso, mai l'email), claude doctor.
# Uso, da K:\Claude AI\plutonio:  powershell -ExecutionPolicy Bypass -File execution\scripts\p9_00_windows.ps1
# Rapporto in .tmp\p9-00-<ora>\report.json
$ErrorActionPreference = 'Continue'
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$out = Join-Path $root (".tmp\p9-00-" + (Get-Date).ToUniversalTime().ToString('yyyyMMdd-HHmmss'))
New-Item -ItemType Directory -Force -Path $out | Out-Null
$utf8 = New-Object System.Text.UTF8Encoding($false)
$report = [ordered]@{ started_at = (Get-Date).ToUniversalTime().ToString('o'); checks = @(); facts = [ordered]@{} }
$script:failed = 0
function Check($name, $ok, $detail = '') {
    $script:report.checks += [ordered]@{ name = $name; ok = [bool]$ok; detail = "$detail" }
    if (-not $ok) { $script:failed++ }
    Write-Host ("{0}  {1}  {2}" -f $(if ($ok) { 'PASS' } else { 'FAIL' }), $name, $detail)
}
function Run($exe, [string[]]$a) {
    $o = & $exe @a 2>&1 | Out-String
    return @{ code = $LASTEXITCODE; text = $o.Trim() }
}

# 1. Computer
$os = Get-CimInstance Win32_OperatingSystem
$report.facts.os = "$($os.Caption) $($os.Version) $($os.OSArchitecture)"
Check 'Windows 10 1809+ o 11, 64 bit' (([version]$os.Version -ge [version]'10.0.17763') -and ($os.OSArchitecture -match '64')) $report.facts.os
$drive = Get-PSDrive -Name ($env:LOCALAPPDATA.Substring(0,1))
$report.facts.free_gb = [math]::Round($drive.Free / 1GB, 1)
Check 'spazio libero >= 2 GB' ($drive.Free -ge 2GB) "$($report.facts.free_gb) GB"
$wv = Get-ItemProperty 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}' -ErrorAction SilentlyContinue
$report.facts.webview2 = $(if ($wv) { $wv.pv } else { $null })
Check 'WebView2 presente' ([bool]$wv) "$($report.facts.webview2)"
$git = Get-Command git -ErrorAction SilentlyContinue
$report.facts.git = $(if ($git) { (Run 'git' @('--version')).text } else { $null })
Check 'Git for Windows (facoltativo)' $true $(if ($git) { $report.facts.git } else { 'assente: facoltativo' })

# 2. WinGet e scheda del pacchetto di Claude Code (nessuna installazione)
$wg = Get-Command winget -ErrorAction SilentlyContinue
if ($wg) {
    $v = Run 'winget' @('--version')
    $report.facts.winget = $v.text
    Check 'winget presente' ($v.code -eq 0) $v.text
    $s = Run 'winget' @('show', '--id', 'Anthropic.ClaudeCode', '--exact', '--accept-source-agreements', '--disable-interactivity')
    $id = ($s.text -split "`n" | Where-Object { $_ -match 'Anthropic\.ClaudeCode|^Version|^Versione|^Publisher|^Editore|^Installer Url|^URL programma' }) -join ' | '
    $report.facts.winget_show = $id
    Check 'winget conosce Anthropic.ClaudeCode' (($s.code -eq 0) -and ($s.text -match 'Anthropic')) $id
} else {
    Check 'winget presente' $false 'winget non trovato'
}

# 3. Claude Code: dove sta, versione, tipo di accesso, diagnosi
$env:Path = "$env:USERPROFILE\.local\bin;$env:APPDATA\npm;$env:Path"
$cl = Get-Command claude -ErrorAction SilentlyContinue
$report.facts.claude_path = $(if ($cl) { $cl.Source -replace [regex]::Escape($env:USERPROFILE), '%USERPROFILE%' } else { $null })
Check 'claude trovato' ([bool]$cl) "$($report.facts.claude_path)"
if ($cl) {
    $how = 'sconosciuto'
    if ($cl.Source -like "*\.local\bin\*") { $how = 'installatore nativo' } elseif ($cl.Source -like '*\npm\*') { $how = 'npm' } elseif ($cl.Source -like '*WinGet*') { $how = 'winget' }
    $report.facts.claude_install_method = $how
    $v = Run 'claude' @('--version')
    $report.facts.claude_version = $v.text
    Check 'claude --version' ($v.code -eq 0) $v.text
    $a = Run 'claude' @('auth', 'status')
    $method = $null; $parsed = $false
    try { $j = $a.text | ConvertFrom-Json; $method = $j.authMethod; $parsed = $true; $report.facts.auth_status_keys = @($j.PSObject.Properties.Name) } catch {}
    $report.facts.auth_method = $method
    $report.facts.auth_exit = $a.code
    Check 'claude auth status leggibile (JSON)' $parsed "chiavi: $($report.facts.auth_status_keys -join ', ')"
    Check 'accesso con abbonamento (claude.ai)' (($a.code -eq 0) -and ($method -eq 'claude.ai')) "authMethod=$method, uscita=$($a.code)"
    $d = Run 'claude' @('doctor')
    $report.facts.doctor_exit = $d.code
    $report.facts.doctor_lines = @($d.text -split "`n" | Where-Object { $_ -notmatch '@' } | Select-Object -First 40)
    Check 'claude doctor si chiude da solo' ($null -ne $d.code) "uscita=$($d.code)"
}

$report.ok = ($script:failed -eq 0)
$report.finished_at = (Get-Date).ToUniversalTime().ToString('o')
[IO.File]::WriteAllText((Join-Path $out 'report.json'), ($report | ConvertTo-Json -Depth 8), $utf8)
Write-Host ""; Write-Host "Rapporto: $(Join-Path $out 'report.json')"
if ($script:failed -eq 0) { exit 0 } else { exit 1 }
