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

## In corso
- Nulla: la Fase 0 è ferma al gate di approvazione.

## Bloccato in attesa di Valerio
| Che cosa | Decisione | Perché blocca |
|---|---|---|
| Approvazione del blueprint di Fase 0 | D-14 | Il master vieta di programmare prima |

Non urgenti: D-05 ("SIGMA MCP"), D-08 (modello AI e costi, prima della Fase 4).

## Non fatto, e perché
- **Prototipo Tauri/Electron non eseguito:** è codice e richiede strumenti di sviluppo; rinviato a dopo il gate.
- **Prova di importazione di 3–5 componenti non eseguita:** richiede il parser. È stata sostituita, per ora, dall'ispezione manuale in sola lettura di 14 repository.
- **Nessun test eseguito:** non esiste ancora codice. I 27 casi di `specs/acceptance-criteria.md` sono tutti "non eseguiti".
- **Nessun comando `claude plugin` provato:** il contratto dell'adapter si basa sulla documentazione, non su una prova.
- **Nessun accesso al computer di Valerio** oltre al dato "Windows a 64 bit" fornito dal collegamento.

## Prossima azione
Raccogliere le decisioni del gate, una per volta. Poi avviare il prototipo comparativo e gli schemi JSON.
