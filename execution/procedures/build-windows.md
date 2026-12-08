# Procedura: costruire e provare Plutonio su Windows

**Stato:** scritta il 2026-12-07; i passi in cloud sono verificati, quelli su Windows vanno confermati alla prima esecuzione (esito in `docs/phase-1-results.md`).

## Che cosa serve sul PC
Già presenti sul PC di Valerio dal 2026-12-07: Git, Node 26, npm 11, Rust 1.100 (toolchain MSVC), Visual Studio Build Tools 2022 con Windows SDK, WebView2. Non serve installare altro.

## Passi
1. Aggiornare la copia locale: `git fetch origin` e `git checkout <ramo>` seguito da `git pull --ff-only`. Sul PC non si fanno commit né push: il codice si scrive e si carica dal cloud.
2. Dalla radice del repository:
   `powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\build_windows.ps1`
3. Leggere `.tmp\build-windows\report.json` (la cartella `.tmp` è esclusa da Git).

## Che cosa fa lo script
| Passo | Comando | Che cosa verifica |
|---|---|---|
| core-tests | `cargo test --locked` in `app/` | Le prove del core anche su Windows |
| ui-install, ui-build | `npm ci`, `npm run build` in `app/ui` | Interfaccia compilata, tipi controllati |
| desktop-install | `npm ci` in `app/desktop` | Strumento di build di Tauri alla versione fissata |
| tauri-build | `npx tauri build` in `app/desktop` | Eseguibile e programma di installazione NSIS per utente |
| avvio di prova | 5 avvii dell'eseguibile dalla cartella di build, con `PLUTONIO_DATA_DIR` su una cartella temporanea | Finestra comparsa, tempo di comparsa, database e log creati, chiusura forzata e riavvio |

Lo script **non installa** l'app, non tocca `%LOCALAPPDATA%\dev.plutonio.app\data` e non usa credenziali. L'installazione del programma (T-19) è un passo separato che richiede il consenso di Valerio.

## Limiti noti
- Il tempo «finestra comparsa» è misurato dall'esterno (comparsa della finestra principale), non dal primo contenuto disegnato.
- L'app non è firmata: Windows SmartScreen può mostrare un avviso all'avvio dell'installer.
