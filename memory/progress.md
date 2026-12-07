# Avanzamento — PLUTONIO

**Aggiornato:** 7 dicembre 2026

## Completato
- Lettura integrale del master v0.3 (1.652 righe, 34 sezioni).
- Workspace documentale creato in `PLUTONIO/` nella cartella del progetto, secondo la struttura del §9.3. Nessun file preesistente è stato sovrascritto: la cartella non esisteva. Il master resta al suo posto, non modificato.
- Metriche di 37 repository rilevate da GitHub API il 7 dicembre 2026 alle 09:42 UTC.
- 14 repository prioritari ispezionati in sola lettura, senza eseguire nulla.
- Cinque pagine della documentazione ufficiale dei plugin di Claude Code lette e riassunte.
- Dieci documenti di discovery scritti (elenco in `README.md`).

## Decisioni prese
- D-02: prima versione solo per Windows (Valerio, 7 dicembre 2026).
- D-07: profilo di autonomia predefinito "Autonomo controllato" (Valerio, 7 dicembre 2026).

- D-13: il progetto vive in un repository privato su GitHub (Valerio, 7 dicembre 2026).

- D-14: documenti di Fase 0 approvati; autorizzato il prototipo tecnico (Valerio, 7 dicembre 2026).

## Completato dopo l'approvazione (7 dicembre 2026)
- Schemi JSON con 16 casi di prova, tutti con l'esito atteso.
- Prova di importazione in sola lettura: 23 controlli su 23; 2.196 componenti reali trasformati in record conformi.
- Benchmark SQLite su dati reali: ricerche sotto i 3 millisecondi.
- Comandi `claude plugin` provati in profilo isolato: 21 passaggi su 21.
- Risultati in `docs/prototype-results.md`.

## Completato su Windows (7 dicembre 2026, computer di Valerio)
- Consenso scritto di Valerio; installati Visual Studio Build Tools 2022 (17.14.45) e Rust 1.100.1. Nessun riavvio.
- Confronto Tauri/Electron misurato: Tauri confermato (ADR-003). Numeri in `docs/prototype-results.md` §5.
- Comandi `claude plugin` in Git Bash su Windows: 21 passaggi su 21 (ADR-005 confermato anche su Windows).
- Il push dal PC è stato fermato dal controllo dei permessi di Claude Code; l'ha eseguito Valerio a mano (commit e728758).

## In corso
- Nessuna attività in corso.

## Bloccato in attesa di Valerio
Nulla di bloccante. Non urgenti: D-05 ("SIGMA MCP"), D-08 (modello AI e costi, prima della Fase 4).

## Non fatto, e perché
- **Casi di accettazione:** T-01 e T-13 sono stati anticipati in forma ridotta dal prototipo; gli altri restano "non eseguiti" perché l'app non esiste.
- **Comandi `claude plugin`** non provati con ambiti `project` e `local`, né chiamati da PowerShell.
- **Windows Sandbox e WSL** non attivi sul PC (Windows 11 Pro: la Sandbox è attivabile, con consenso).
- **Dati delle app di prova** rimasti sul PC in `%LOCALAPPDATA%\dev.plutonio.shellcmp.tauri` e `%APPDATA%\plutonio-shellcmp-electron`: cancellabili, serve il consenso di Valerio.

## Prossima azione
Blueprint della Fase 1 scritto (`specs/phase-1-blueprint.md`) e sottoposto a Valerio il 7 dicembre 2026: in attesa di approvazione. Nessun codice dell'app prima. Le pagine rimanenti della documentazione di Claude Code servono dalla Fase 2 e vanno lette prima del suo blueprint.
