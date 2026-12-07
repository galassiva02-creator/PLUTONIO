# Confronto Tauri / Electron su Windows — Fase 0

**Data:** 2026-12-07 · **Macchina:** PC di Valerio · **Stato:** eseguito, numeri misurati (non stime).

Codice usa-e-getta: due app minime ed equivalenti, `tauri-app/` ed `electron-app/`. Non fanno parte dell'app vera.

## Ambiente

| Voce | Valore |
|---|---|
| Sistema | Windows 11 Pro 26H2, build 26300.10075, x64 |
| Hardware | Intel i7-13700K (16 core / 24 thread), 31,8 GB RAM, cartella su disco K: (spazio nel percorso: `K:\Claude AI\plutonio`) |
| Strumenti | git 2.56.1, Node 26.13.1, npm 11.20.0, rustc/cargo 1.100.1 (stable-x86_64-pc-windows-msvc, rustup 1.29.3), VS 2022 Build Tools 17.14.45 (MSVC 14.44.35207, Windows SDK 10.0.26100.0), WebView2 Runtime 158.0.4370.61, Claude Code 2.1.332 |
| Tauri | tauri 2.13.0, tauri-build 2.8.0, wry 0.58.2, tao 0.38.0, @tauri-apps/cli e @tauri-apps/api 2.13.0, rusqlite 0.43.0 (`bundled`, libsqlite3-sys 0.40.0) |
| Electron | electron 45.6.1, electron-builder 26.18.0, SQLite tramite il modulo integrato `node:sqlite` (nessun modulo nativo) |
| Frontend (uguale per entrambe) | HTML + TypeScript senza framework, vite 8.4.1, typescript 7.0.2 |

Versioni fissate: `package-lock.json` per entrambe, `Cargo.lock` per Tauri.

## Che cosa fanno le due app (identico)

- Una finestra 900×640 con un campo di ricerca e un pulsante.
- All'avvio creano un database SQLite con tabella FTS5 `docs(title, body)` e 2.000 righe sintetiche. Il testo è generato in modo deterministico (xorshift32, stesso seme e stesso vocabolario), quindi le due app danno gli stessi conteggi: "plugin" 775, "sicurezza agente" 260, "memoria orchestratore" 284, "skill" 739.
- La ricerca passa per un ponte tipizzato (`src/types.ts`, uguale nelle due app): comando Tauri in una, IPC `ipcMain.handle` + `contextBridge` nell'altra. Ogni parola della ricerca viene messa tra virgolette, così l'utente non può usare la sintassi FTS.
- Il pulsante avvia `git --version` e `claude --version` come processi esterni. Il backend ammette solo un elenco esplicito (`ALLOWED_PROGRAMS = git, claude`) e solo l'argomento `--version`; nel benchmark viene provato anche `cmd`, che viene rifiutato.
- Electron: `contextIsolation: true`, `nodeIntegration: false`, `sandbox: true`. Tauri: solo il permesso `core:default`, nessun plugin shell. CSP restrittiva in entrambe.
- Con `--bench <file>` l'app esegue le misure, scrive un JSON e si chiude da sola.

## Misure

| Misura | Tauri | Electron |
|---|---|---|
| Installer NSIS per utente | **2,61 MB** | 115,90 MB |
| Cartella dell'app spacchettata | **10,44 MB** (un solo .exe; usa il WebView2 di sistema) | 357,74 MB (73 file, `win-unpacked`) |
| Compilazione a freddo (release + installer) | 70,7 s (cargo 60 s; crate già scaricati, `cargo fetch` 50 s a parte) | **28,4 s** (include il download di Electron, NSIS e 7zip per electron-builder) |
| Spazio di build nel progetto | target/ 1,24 GB + node_modules 84 MB | node_modules 508 MB + release/ |
| Avvio fino a finestra pronta, media di 5 | 533 ms (466–720) | **419 ms** (373–495) |
| Creazione del DB (2.000 righe FTS5) | 16–21 ms | 26–32 ms |
| Memoria dopo 10 s a riposo (somma dell'albero di processi) | 359,7 MB working set / 157,2 MB privata, 7 processi (app + 6 msedgewebview2) | 323,7 MB working set / 146,0 MB privata, 4 processi |
| Ricerca FTS, mediana andata e ritorno dal frontend | 0,8–1,8 ms | 0,2–0,9 ms |
| Ricerca FTS, mediana nel backend | 0,05–0,52 ms | 0,05–0,58 ms |
| `git --version` (media 5 giri, andata e ritorno) | ok, 63,5 ms | ok, 63,2 ms |
| `claude --version` (media 5 giri) | ok, 73,1 ms | ok, 55,3 ms |
| Programma fuori elenco (`cmd`) | rifiutato | rifiutato |

Come sono state prese le misure:
- **Finestra pronta:** dal momento del lancio (`Start-Process`) fino al primo frame disegnato (doppio `requestAnimationFrame` nel frontend, poi `mark_ready` registra l'ora). Gli eseguibili sono stati avviati direttamente dalla cartella di build, senza installarli.
- **Memoria:** working set e memoria privata sommati su tutti i processi figli. Per Tauri sono inclusi i processi WebView2.
- **FTS:** 5 query × 5 ripetizioni × 5 avvii.

## Comandi usati

```powershell
# Tauri (in tauri-app/)
npm install
npx tauri icon app-icon.png -o src-tauri/icons
cd src-tauri; cargo generate-lockfile; cargo fetch; cd ..
npx tauri build                      # release + NSIS
# Electron (in electron-app/)
npm install
npm run dist                         # tsc + vite + electron-builder --win nsis
# Misure (in prototype/shell_comparison/)
powershell -NoProfile -ExecutionPolicy Bypass -File .\bench.ps1 -Shell tauri -Exe "<...>\tauri-app\src-tauri\target\release\plutonio-shellcmp-tauri.exe"
powershell -NoProfile -ExecutionPolicy Bypass -File .\bench.ps1 -Shell electron -Exe "<...>\electron-app\release\win-unpacked\PlutonioShellElectron.exe"
```

I riepiloghi completi sono in `bench-out/*-summary.json`, che è escluso da Git perché si rigenera.

## Problemi incontrati

- **Spazio nel percorso (`K:\Claude AI`):** nessun problema, né per cargo/MSVC, né per Vite, né per electron-builder, né per l'NSIS di Tauri.
- **PowerShell 5.1:** npm e cargo scrivono avvisi su stderr, che PowerShell mostra come `NativeCommandError` anche quando il comando riesce. Gli esiti vanno letti dal codice di uscita. Dopo l'installazione con winget il PATH non si aggiorna nelle shell già aperte: è servito aggiungere a mano `%USERPROFILE%\.cargo\bin`.
- **npm 11.20 (`allowScripts`):** lo script di installazione di `electron-winstaller` (dipendenza di electron-builder, serve solo per Squirrel) non è stato eseguito e la build NSIS non ne ha avuto bisogno. Il binario di Electron è stato scaricato al primo uso.
- **Antivirus:** nessun blocco o avviso osservato. Non ho verificato quale antivirus sia attivo né quanto rallenti la build.
- **Download fatti durante le build:** Tauri scarica NSIS 3.13 e nsis_tauri_utils da github.com/tauri-apps, con controllo dell'hash. electron-builder scarica lo zip di Electron, 7zip e NSIS 3.0.4.1 nella sua cache.
- **File creati fuori dalla cartella di lavoro dalle app avviate:** dati WebView2 in `%LOCALAPPDATA%\dev.plutonio.shellcmp.tauri` e dati utente di Electron in `%APPDATA%\plutonio-shellcmp-electron`. Si possono cancellare senza conseguenze.
- **Icone e firma:** Electron usa l'icona predefinita. Nessuna delle due app è firmata digitalmente, quindi SmartScreen la segnalerebbe a chi la scarica.

## Limiti

- Una sola macchina, molto potente: su PC modesti le differenze di memoria e di avvio possono cambiare.
- Avvio "a caldo" (file già in cache dopo la compilazione): il primo avvio dopo un riavvio di Windows non è stato misurato.
- La memoria di WebView2 può essere in parte condivisa con altre app che usano WebView2: il working set di Tauri potrebbe sovrastimare il costo marginale (non misurato).
- La compilazione Tauri non usa ottimizzazioni per la dimensione (`opt-level = "s"`, `lto`): l'eseguibile potrebbe essere più piccolo.
- L'IPC di Electron non controlla il frame del mittente (accettabile per una prova, non per l'app vera).
- `processStartEpochMs` di Electron è ricavato da `process.uptime()`; il tempo "dal lancio" è comunque misurato dall'esterno nello stesso modo per entrambe.

## Lettura dei risultati (proposta, da discutere)

- **Tauri** vince nettamente su peso dell'installer (circa 44 volte più piccolo) e spazio occupato.
- **Electron** è un po' più rapido ad avviarsi (circa 100 ms) e a compilare, e usa poco meno memoria a riposo.
- Su ricerca FTS e avvio di processi esterni le due app sono equivalenti per l'utente: tutto resta sotto i 2 ms per la ricerca e sotto i 75 ms per i processi.
- Il controllo dei programmi ammessi è naturale in entrambe; in Tauri sta in Rust, fuori dalla portata del frontend.

## Verifica adapter (`prototype/adapter_probe/probe.sh`) su Windows

Eseguito con Git Bash, in un profilo isolato con `CLAUDE_CONFIG_DIR`. Claude Code 2.1.332.
- Primo giro: 20/21. Il passo "list --json vuoto dopo uninstall" falliva perché in un profilo nuovo questa versione elenca anche il plugin integrato `cc-plugin-agents-md@builtin`. Su Linux, con la 2.1.337, la lista era vuota. Non dipende da Windows: mktemp, sha256sum, timeout e sed funzionano in Git Bash.
- Correzione minima: il passo ora verifica che `plutonio-demo@plutonio-local` non compaia più nella lista.
- Secondo giro: **21/21**, profilo reale `~/.claude` invariato. Log: `prototype/adapter_probe/probe-log-windows-2026-12-07.txt`.
