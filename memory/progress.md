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

## Fase 1 (dal 7 dicembre 2026)
- D-15: blueprint di Fase 1 approvato da Valerio.
- Tappa 1.0 fatta: schemi dei comandi e degli errori (26 casi di schema su 26), migrazione 0001.
- Tappa 1.1 fatta: archivio, migrazioni, registro attività, mascheramento; 11 prove su 11 in cloud (`docs/phase-1-results.md`).

- Tappa 1.2 fatta: catalogo, caricamento da JSON, ricerca; 8 prove su 8 (19 in tutto).

- Tappa 1.3 fatta: progetti, impostazioni, permessi e approvazioni, backup e ripristino, log; 9 prove su 9 (28 in tutto). Il core della Fase 1 è completo.

- Tappa 1.4 fatta: punto d'ingresso unico, sei schermate, shell Tauri; 31 prove del core, 13 passaggi end-to-end.
- Tappa 1.5, prima parte: sul PC di Valerio 31 prove su 31, build Tauri riuscita, installer 4,23 MB, 5 avvii di prova riusciti.

- Tappa 1.5, seconda parte: consenso scritto di Valerio; T-19 con 25 controlli su 25. Corretto un difetto (dati nella cartella del programma). Plutonio 0.1.0 è installato sul PC con dati di prova.
- Tappa 1.6: riepilogo di fase in `docs/phase-1-results.md`.

## In corso
- In attesa che Valerio provi l'app installata.

## Bloccato in attesa di Valerio
| Che cosa | Perché blocca |
|---|---|
| Prova diretta dell'app e approvazione della chiusura della Fase 1 | Blueprint §15 punto 5 |

## Non fatto, e perché
- Le prove del core girano su Linux in cloud; su Windows verranno ripetute alla tappa 1.5.
- **Dati delle app di prova della Fase 0** ancora sul PC in `%LOCALAPPDATA%\dev.plutonio.shellcmp.tauri` e `%APPDATA%\plutonio-shellcmp-electron`: cancellabili, serve il consenso di Valerio.

## Prossima azione
Fase 1 chiusa (D-16). Blueprint della Fase 2 scritto in `specs/phase-2-blueprint.md` e presentato a Valerio il 7 dicembre 2026: in attesa di approvazione. Dopo l'approvazione: tappa 2.0 (dipendenze, schemi, migrazione). Resta da proporre l'unione dei rami `fase0-prototipo` e `fase1-fondamenta` in `main`.
