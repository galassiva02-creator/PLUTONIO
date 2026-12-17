# Prove di Plutonio 1.8.7 — «Ripristina»

Blueprint `specs/release-1.8.7-blueprint.md`, approvato da Valerio il 2026-12-17 (D-69). Ramo `claude/project-thread-27fiyx`, da `main` 1.8.6 (`49cf44f`).

## Che cosa è stato fatto

- **Motore** `app/installer/src/reset.rs`: anteprima in sola lettura, copia controllata (SHA-256 di ogni file, poi copia del database di Plutonio), svuotamento con i comandi ufficiali, spostamento di ciò che nessun comando toglie, controllo finale; «Rimetti com'era» con copia dello stato del momento; elenco ed eliminazione delle copie.
- **Comandi** `install_reset_preview`, `install_reset_apply`, `install_reset_restore`, `install_reset_list`, `install_reset_delete` (contratto IPC: 203 comandi). `apply` e `restore` sono nel blocco `cc_lock` (FR-084) e rifiutati mentre «Crea» lavora.
- **Nomi per togliere:** `claude plugin uninstall`, `marketplace remove` e `mcp remove --scope local` accettano anche maiuscole, `_` e `.` (voci messe da altri programmi); installare e accendere restano come prima (`adapter-claude/tests/phase5.rs`).
- **Interfaccia:** scheda Claude Code › **Ripristina** (`ui/src/screens/ResetCard.tsx`): conteggi per tipo, elenco completo e «Che cosa resta e perché», casella «Ho chiuso Claude Code e l'app Claude», parola `RIPRISTINA`, esito con «Rimetti Plutonio» (apre la Configurazione per «Prepara tutto») e «Rimetti com'era», copie salvate.
- **Script per il PC** `execution/scripts/r187_windows.ps1 -Step check|after` (sola lettura, T-155).

## Prove eseguite (2026-12-17, Linux, Claude Code 2.1.348 vero in profilo separato)

| Prova | Esito |
|---|---|
| T-149 anteprima senza cambiamenti | superata (`ecosystem/tests/t150_reset.rs`) |
| T-150 ripristino completo; accesso, cronologia e preferenze intatti | superata (`t150_reset.rs`, `installer/tests/reset.rs`) |
| T-151 caso Vale-Lab (elenco sparito, rimasto solo in `settings.json`) | superata |
| T-152 «Rimetti com'era» (plugin, connettori, skill, `settings.json` byte per byte, dati di Plutonio) | superata |
| T-153 parola sbagliata, elenco cambiato, blocco attivo, eliminazione senza conferma | superata |
| T-154 scheda nell'app | superata, e2e **69/69** (schermate `73-ripristina-anteprima.png`, `74-ripristina-fatto.png`) |
| `cargo test --workspace --exclude plutonio-desktop --no-fail-fast` | **441/441** |
| `validate_schemas.py` | 269/269 |
| `check_ui_text.py` | 0 problemi |
| T-155 su NZXT e Vale-Lab | **da fare** (`r187_windows.ps1`) |

## Difetto trovato e corretto durante le prove

- Dopo il ripristino, reinstallare un plugin di Plutonio falliva: «nell'elenco di plugin di Plutonio c'è già una cartella con questo nome». Le cartelle dei plugin tolti restavano nell'elenco `plutonio-local` dei dati di Plutonio. Ora si spostano nella copia del ripristino e l'indice dell'elenco si riscrive; l'elenco intero è tra i file copiati, così «Rimetti com'era» lo riporta (`installer/tests/reset.rs`: ripristino → rimetti → ripristino → reinstallazione riuscita).

## Scostamenti dal blueprint

- §3.1 «se un passo fallisce ci si ferma»: una voce che Claude Code non toglie **non** ferma le altre (come la Pulizia in blocco); ci si ferma solo se la copia di sicurezza non riesce. Il rapporto elenca le voci rimaste e l'interfaccia propone «Rimetti com'era».
- «Rimetti Plutonio» porta a **«Prepara tutto»**, non a «Ripara»: «Ripara» (D-55) non reinstalla ciò che c'era già, mentre dopo il ripristino le installazioni di Plutonio risultano tolte e «Prepara tutto» le rimette. I moduli accesi nei progetti si riaccendono dalla scheda Moduli.
- Un plugin o un connettore acceso in un progetto la cui cartella non esiste più non si può togliere con il comando (serve la cartella): resta nel rapporto come voce da togliere a mano.

## Passi sul PC (dopo l'unione)

NZXT: `git pull`, `build_windows.ps1`, `r18_windows.ps1 -Step update` (legge la versione 1.8.7), `r187_windows.ps1 -Step check`, Ripristina dall'app (Claude Code chiuso), `r187_windows.ps1 -Step after`, poi «Rimetti Plutonio» → «Prepara tutto» oppure «Rimetti com'era». Vale-Lab: installatore 1.8.7, stessi passi da `-Step check`. Nessun passo usa l'abbonamento.
