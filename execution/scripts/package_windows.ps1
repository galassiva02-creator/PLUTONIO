# Prepara il pacchetto di installazione di Plutonio da portare su un altro computer (richiesta di Valerio, 2026-12-08).
# Uso, dalla radice del repository, DOPO build_windows.ps1:
#   powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\package_windows.ps1
# Crea sul Desktop la cartella «Plutonio-<versione>-installazione» e lo zip con lo stesso nome:
#   - l'installatore di Plutonio (quello appena costruito, con la sua impronta SHA-256);
#   - la guida illustrata (docs\guida\Guida-Plutonio.pdf), se c'è;
#   - LEGGIMI.txt con i passi da fare sul nuovo computer.
# Non installa nulla, non usa la rete, non copia dati, token o chiavi di questo computer.
# Se la cartella o lo zip esistono già, si ferma senza toccarli.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$app = Join-Path $root 'app'
$version = (Get-Content (Join-Path $app 'desktop\tauri.conf.json') -Raw -Encoding UTF8 | ConvertFrom-Json).version
$installer = Get-ChildItem (Join-Path $app 'target\release\bundle\nsis') -Filter "*_$($version)_*-setup.exe" -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $installer) { Write-Host "FAIL  manca l'installatore della versione ${version}: lancia prima build_windows.ps1"; exit 1 }

$desktop = [Environment]::GetFolderPath('Desktop')
$name = "Plutonio-$version-installazione"
$dir = Join-Path $desktop $name
$zip = "$dir.zip"
if ((Test-Path $dir) -or (Test-Path $zip)) { Write-Host "FAIL  esiste già $dir (o lo zip): spostalo o rinominalo, poi rilancia"; exit 1 }
New-Item -ItemType Directory -Path $dir | Out-Null

Copy-Item $installer.FullName (Join-Path $dir $installer.Name)
$sha = (Get-FileHash $installer.FullName -Algorithm SHA256).Hash.ToLower()
$guide = Join-Path $root 'docs\guida\Guida-Plutonio.pdf'
$hasGuide = Test-Path $guide
if ($hasGuide) { Copy-Item $guide (Join-Path $dir 'Guida-Plutonio.pdf') }

$readme = @"
PLUTONIO $version — come installarlo su un altro computer
==========================================================

Serve: Windows 10 o 11 a 64 bit e una connessione a internet.

1. Fai doppio clic su $($installer.Name).
   Windows può mostrare «PC protetto da Windows»: il programma non ha una firma a pagamento.
   Premi «Ulteriori informazioni», poi «Esegui comunque».
2. Apri Plutonio dall'icona sul desktop o dal menu Start.
3. Vai su «Quick Setup» e premi «Controlla il computer».
   Se Claude Code manca, Plutonio te lo installa (premi il pulsante che ti propone);
   poi entra con il tuo account Claude quando si apre la finestra.
4. Incolla il token di GitHub di sola lettura (lo spiega la guida, capitolo «Primo avvio»).
5. Premi «Prepara tutto». Plutonio prende, controlla e installa da solo il pacchetto standard.
   Ci vuole qualche minuto: puoi usare le altre sezioni intanto.
6. Gli accessi ai tuoi account (Figma, ElevenLabs, Hostinger) li fai tu:
   apri Claude Code, scrivi /mcp e scegli il connettore.
7. Apri la «Panoramica»: se tutto è verde, hai finito.

Dati: i progetti, il Second Brain e le impostazioni dell'altro computer NON sono in questo pacchetto.
Restano sul computer dove li hai creati.

Impronta SHA-256 dell'installatore (per controllare che non sia stato cambiato):
$sha
"@
if ($hasGuide) { $readme += "`r`nGuida illustrata: Guida-Plutonio.pdf, in questa stessa cartella.`r`n" }
Set-Content -Path (Join-Path $dir 'LEGGIMI.txt') -Value $readme -Encoding UTF8

Compress-Archive -Path (Join-Path $dir '*') -DestinationPath $zip
Write-Host "PASS  cartella: $dir"
Write-Host "PASS  zip:      $zip  ($([math]::Round((Get-Item $zip).Length / 1MB, 1)) MB)"
Write-Host ("{0}  guida illustrata inclusa" -f $(if ($hasGuide) { 'PASS' } else { 'WARN' }))
Write-Host "      installatore $($installer.Name), SHA-256 $sha"
