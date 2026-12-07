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

## In corso
- Confronto Tauri/Electron: in attesa di sapere dove eseguirlo (serve Windows).

## Bloccato in attesa di Valerio
| Che cosa | Decisione | Perché blocca |
|---|---|---|
| Dove eseguire le prove su Windows | — | Il confronto Tauri/Electron e la verifica dell'adapter su Windows non si possono fare in cloud Linux |

Non urgenti: D-05 ("SIGMA MCP"), D-08 (modello AI e costi, prima della Fase 4).

## Non fatto, e perché
- **Prototipo Tauri/Electron non eseguito:** richiede Windows.
- **Casi di accettazione:** T-01 e T-13 sono stati anticipati in forma ridotta dal prototipo; gli altri restano "non eseguiti" perché l'app non esiste.
- **Comandi `claude plugin` non provati su Windows**, né con ambiti `project` e `local`.
- **Nessun accesso al computer di Valerio** oltre al dato "Windows a 64 bit" fornito dal collegamento.

## Prossima azione
Eseguire su Windows il confronto Tauri/Electron e la verifica dell'adapter, dove Valerio indica. Poi aggiornare ADR-003 e scrivere il blueprint della Fase 1 per l'approvazione.
