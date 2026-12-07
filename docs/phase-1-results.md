# Risultati della Fase 1 — prove eseguite

Aggiornato tappa per tappa. Ogni riga è una prova eseguita davvero; ciò che non è stato provato è dichiarato.

**Come ripetere:** `python3 execution/validation/validate_schemas.py` e `cd app && cargo test`.

## Tappa 1.0 — Schemi e prima migrazione (2026-12-07)

- `architecture/schemas/ipc-request.schema.json`: i 19 comandi del blueprint §6; `ipc-error.schema.json`: i 13 codici di errore.
- Validatore: **26 casi su 26** con l'esito atteso (16 della Fase 0 più 4 validi e 6 non validi nuovi). Tra i non validi: un comando che avvia un programma, un ripristino senza approvazione, un filtro per stelle.
- `app/core/migrations/0001_init.sql`: 18 tabelle (una è l'indice di ricerca FTS5), con le regole del modello dati imposte da vincoli e trigger.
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

## Tappa 1.2 — Catalogo, caricamento da JSON, ricerca (2026-12-07)

Ambiente: come sopra. **8 prove su 8** (in tutto 19 prove del core).

| Prova | Che cosa verifica | Esito |
|---|---|---|
| T-21 | Ricerca sui 30 componenti fissi (`app/core/fixtures/catalog-30.json`): per tipo, host, superfici eseguibili, stato, licenza, ruolo, testo; tutti i filtri insieme; ricerca mentre si scrive; maiuscole; paginazione. I risultati attesi sono calcolati dai dati fissi, non dal database | Superata |
| — | Testo di ricerca con sintassi FTS o SQL (`OR`, `NEAR(`, `name:*`, `'; DROP TABLE`): trattato come parole, nessun errore, dati intatti | Superata |
| T-06 | Licenza ignota: resta `unknown` senza evidenza; una licenza dichiarata senza evidenza viene rifiutata | Superata (a livello di dati; la visualizzazione «non nota» arriva con la tappa 1.4) |
| P1-05 | File con 3 record validi e 4 non validi (campo `stars` in più, tipo inventato, hook senza permesso di esecuzione, non-oggetto): entrano solo i validi, nessun pezzo dei rifiutati; testo di prompt injection conservato come dato; `scripts_executed: false` nel registro | Superata |
| T-27 (parte) | Un record che si dichiara `approved` e `trusted_source` entra come `parsed` e `untrusted`; nessuna approvazione creata | Superata |
| — | Ricaricare lo stesso file non duplica; un contenuto cambiato crea una versione nuova e la ricerca vede solo l'ultima | Superata |
| — | Archiviazione: cancellazione logica, registrata; errori `conflict` e `not_found` | Superata |
| P1-06 | 2.196 record: caricamento in 0,9 s (build ottimizzata; 2,2 s in build di prova), ricerca peggiore 12 ms in build di prova. Soglie: 5 s e 50 ms | Superata |

Differenze e limiti:
- **P1-06 usa dati sintetici**, non i 2.196 record reali della Fase 0: il prototipo non li aveva salvati (solo i conteggi) e rigenerarli richiede di riscaricare 11 repository. Sono 2.196 record validi ottenuti variando i 30 fissi; i testi sono quindi più ripetitivi di quelli reali. La prova con dati reali si fa in Fase 2, quando esiste l'importatore.
- Il filtro «rischio» in Fase 1 è la presenza di superfici eseguibili (hook, script, comandi MCP): è un fatto letto, non un giudizio. Il livello di rischio vero è compito dell'auditor (Fase 3).
- `catalog_search` non riceve più `project_id`: il catalogo è globale; il confine di progetto riguarda la conoscenza e si prova alla tappa 1.3.
- Nuova dipendenza: `jsonschema` 0.64.1 senza funzioni di rete, per validare i record con lo stesso schema dei documenti.

## Tappa 1.3 — Progetti, impostazioni, permessi, backup, log (2026-12-07)

Ambiente: come sopra. **9 prove su 9** (in tutto 28 prove del core, nessun avviso del controllo statico `cargo clippy`).

| Prova | Che cosa verifica | Esito |
|---|---|---|
| — | Progetti: creazione, modifica parziale, archiviazione, nomi vuoti e profili inventati rifiutati, campi sconosciuti rifiutati | Superata |
| — | Impostazioni: predefinito «Autonomo controllato» (D-07); valori e chiavi inventati rifiutati; un progetto può restringere il profilo generale ma non superarlo | Superata |
| T-17 + P1-10 | Con il profilo predefinito la creazione di un progetto procede ed è registrata. Il ripristino è rifiutato senza approvazione, con approvazione inventata, rifiutata, di un altro backup, scaduta, già usata, o se il file di backup è cambiato dopo l'approvazione (`approval_mismatch`); un backup alterato non viene usato nemmeno se approvato (`backup_unverified`). Ogni rifiuto è nel registro | Superata |
| P1-09 | Backup, modifiche (archiviazione, rinomina, nuovo progetto, impostazione), ripristino: i dati tornano identici riga per riga; la ricerca funziona; **il registro non perde eventi** e la catena resta integra; prima del ripristino viene fatta una copia di sicurezza da cui si può tornare indietro | Superata |
| — | Un backup che viene da altri dati è rifiutato (`conflict`) | Superata |
| — | Restano gli ultimi 10 backup automatici; quelli manuali non vengono toccati | Superata |
| T-15 | Confine di progetto a livello di archivio: dal progetto B non si ottiene nulla del progetto A, nemmeno con testo vuoto, caratteri jolly o un frammento etichettato male; senza progetto non si può scrivere conoscenza | Superata |
| P1-12 (parte 2) | Log tecnici: token e password mai in chiaro, una riga per evento, rotazione entro 5 file | Superata |
| §10 | Controllo automatico: nel core nessun avvio di processi, nessuna connessione di rete, nessuna dipendenza di rete | Superata |

Scelte fatte in questa tappa, da conoscere:
- **Il ripristino non cancella il registro delle attività.** Sostituisce catalogo, progetti, impostazioni e conoscenza con quelli del backup; gli eventi successivi al backup vengono conservati e il ripristino stesso è registrato.
- **Un'approvazione vale per un piano preciso, una volta sola, per 10 minuti.** Il piano del ripristino include l'hash del file di backup.
- **Il profilo di autonomia regola ciò che Plutonio fa di propria iniziativa.** Le azioni che l'utente compie direttamente nell'interfaccia sono sue; quelle distruttive chiedono comunque conferma con qualunque profilo.
- Le schede dei backup sono file accanto ai backup (`backups/*.json`), non righe del database: altrimenti un ripristino le farebbe sparire.

Limiti:
- Tra la sostituzione dei dati e la riscrittura degli eventi successivi c'è un istante in cui un'interruzione di corrente lascerebbe il registro fermo al momento del backup. La copia di sicurezza fatta subito prima contiene il registro completo; il recupero in quel caso è manuale. Non provato.
- L'archivio dei contenuti (`blobs/`) è vuoto in Fase 1 e non entra ancora nel backup.
- Eseguito solo su Linux.
