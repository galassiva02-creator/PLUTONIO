# Risultati della Fase 1 — prove eseguite

Aggiornato tappa per tappa. Ogni riga è una prova eseguita davvero; ciò che non è stato provato è dichiarato.

**Come ripetere:** `python3 execution/validation/validate_schemas.py` e `cd app && cargo test`.

## Tappa 1.0 — Schemi e prima migrazione (2026-12-07)

- `architecture/schemas/ipc-request.schema.json`: i 19 comandi del blueprint §6; `ipc-error.schema.json`: i 13 codici di errore.
- Validatore: **26 casi su 26** con l'esito atteso (16 della Fase 0 più 4 validi e 6 non validi nuovi). Tra i non validi: un comando che avvia un programma, un ripristino senza approvazione, un filtro per stelle.
- `app/core/migrations/0001_init.sql`: 17 tabelle (una è l'indice di ricerca FTS5), con le regole del modello dati imposte da vincoli e trigger.
- Non fatto: gli schemi delle risposte, che vengono definiti con la tappa che implementa ciascun comando.

## Tappa 1.1 — Archivio, migrazioni, registro attività (2026-12-07)

Ambiente: macchina cloud Linux, Rust 1.97.0, SQLite incluso in rusqlite 0.43. **11 prove su 11.**

| Prova | Che cosa verifica | Esito |
|---|---|---|
| P1-01 | Primo avvio: database e cartelle creati, schema v1, evento `store.created`, riapertura senza modifiche | Superata |
| P1-02 | Migrazione v1→v2: backup verificato prima, dati conservati, evento registrato | Superata |
| P1-03 | Migrazione che fallisce a metà (aggiunge una colonna, cancella righe, poi errore): dati e schema come prima, errore `migration_failed`, fallimento scritto nel registro | Superata |
| P1-04 | Database di versione futura: rifiutato con `schema_too_new`, file identico byte per byte | Superata |
| — | Una migrazione già applicata e poi alterata viene rifiutata (controllo dell'impronta) | Superata |
| P1-07 | Stati: niente salti, niente nascita già approvata, approvazione solo dell'utente e solo per quel contenuto, versione immutabile | Superata |
| — | Invarianti strutturali: `scripts_executed` sempre falso, licenza nota solo con evidenza, conoscenza sempre legata a un progetto, inferenze con confidenza e metodo | Superata |
| P1-08 | Registro: modifica, cancellazione e inserimento fuori catena rifiutati; manomissione fatta sul file scoperta con il punto esatto | Superata |
| P1-11 | Scrittura interrotta senza conferma: database integro, nessuna scrittura a metà, quelle confermate restano | Superata (simulata nel processo di prova; la chiusura forzata dell'app vera si prova alla tappa 1.5) |
| P1-12 | Token finti (GitHub, Anthropic, AWS, Bearer, `password=`, chiavi JSON sensibili, valore registrato): mai in chiaro nel registro e negli errori; il testo innocuo resta leggibile | Superata per registro ed errori; i log tecnici arrivano con la tappa 1.3 |
| — | Elenco del registro: ordine e filtri | Superata |

Differenza rispetto al blueprint: per P1-03 il blueprint diceva «database identico a prima (hash)». In realtà resta una differenza voluta: l'evento che registra il fallimento. La prova verifica che dati e schema siano invariati e che quell'evento sia l'unica aggiunta.

Limiti: eseguito solo su Linux; su Windows si ripete alla tappa 1.5. Il mascheramento riconosce modelli noti e valori registrati: un segreto in forma sconosciuta e non registrato non viene riconosciuto.
