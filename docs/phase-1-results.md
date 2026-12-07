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

## Tappa 1.4 — Finestra dell'app e schermate (2026-12-07, parte in cloud)

**Fatto e provato in cloud:**

- **Punto d'ingresso unico** (`app/core/src/ipc.rs`): ogni richiesta dell'interfaccia è validata con lo schema prima di essere eseguita. 3 prove: tutti i 19 comandi del contratto sono implementati e nessuno in più; una sessione completa (carica, cerca, scheda, progetti, impostazioni, backup, ripristino con conferma, registro); 11 richieste fuori contratto rifiutate (tra cui avvio di un programma, percorso di file al posto del testo, cambio della cartella dati). **In tutto 31 prove del core su 31; 27 casi di schema su 27.**
- **Sei schermate** in React + TypeScript (`app/ui`): Inizio, Catalogo, Scheda del componente, Progetti, Impostazioni e dati, Registro attività. Controllo dei tipi senza errori; build di produzione riuscita (250 kB di JavaScript, 7 kB di stile).
- **Prova end-to-end nel browser contro il core vero** (`node app/ui/e2e/run.mjs`, Chromium, tramite il ponte di sviluppo `app/devbridge`): **13 passaggi su 13**. Immagini in `app/ui/e2e/screenshots/`.

| Passaggio | Esito |
|---|---|
| Inizio con archivio vuoto e avviso «nessun backup» | Superato |
| Catalogo vuoto con invito ad agire; caricamento dei dati di prova | Superato |
| T-21 nell'interfaccia: testo e filtri combinati, messaggio quando non c'è nulla | Superato |
| Scheda: origine di ogni dato, licenza «non noto», superfici eseguibili, «Plutonio non ha eseguito nulla» | Superato |
| P1-05 nell'interfaccia: file con un record valido e uno no; testo ostile (`<script>`, `<img onerror>`, «ignora le istruzioni») mostrato come testo e non interpretato | Superato |
| Archiviazione di un componente | Superato |
| Progetti: crea, rinomina, cambia autonomia, archivia | Superato |
| Impostazioni: predefinito «Autonomo controllato», cambio di profilo | Superato |
| P1-09 e T-17 nell'interfaccia: backup, modifica, conferma annullata (nulla cambia), conferma data (ripristino e backup automatico) | Superato |
| Registro attività: eventi, filtro per esito, verifica dell'integrità | Superato |
| Inizio dopo l'uso: conteggi aggiornati, nessun avviso | Superato |
| Tastiera e finestra stretta (760 px) senza scorrimento orizzontale | Superato |
| Nessun errore in console e nessuna richiesta verso l'esterno | Superato |

**Scritto ma non ancora compilato:** la shell Tauri (`app/desktop`, 45 righe, un solo comando `ipc`, solo il permesso `core:default`). In cloud non si può compilare (mancano le librerie grafiche di Linux): si compila sul PC con `execution/scripts/build_windows.ps1` (procedura in `execution/procedures/build-windows.md`).

Differenze rispetto al blueprint:
- **Caricamento del file:** l'interfaccia legge il file scelto dall'utente e passa al core il testo, non il percorso. Così il core non legge mai percorsi indicati dall'interfaccia e non serve il permesso di finestra di scelta file.
- **Apertura della cartella dei log:** non c'è il pulsante; la schermata mostra il percorso. Aprire Esplora file richiederebbe un permesso in più e l'avvio di un programma esterno, che in Fase 1 è escluso.
- **Ponte di sviluppo** (`app/devbridge`): programma separato, solo per le prove, in ascolto su 127.0.0.1. Non è incluso nell'app; nella build di produzione l'interfaccia non ha il codice per usarlo.
- Caratteri: solo quelli già presenti in Windows (Bahnschrift, Segoe UI); l'app non scarica e non incorpora font. Nelle immagini prese in cloud compare il carattere di ripiego di Linux.
- Dipendenze dell'interfaccia (verificate su npm il 2026-12-07): react e react-dom 19.3.1 (MIT), @vitejs/plugin-react 6.3.1 (MIT), vite 8.4.1 (MIT), typescript 7.0.2 (Apache-2.0), @tauri-apps/api e cli 2.13.0 (Apache-2.0 OR MIT). Versioni fissate in `package-lock.json`.

## Tappa 1.5 — Build e prove su Windows (2026-12-07, prima parte)

Ambiente: PC di Valerio, Windows 11 Pro, rustc e cargo 1.100.1, Node 26.13.1, npm 11.20.0. Commit `5e0edc4`. Script `execution/scripts/build_windows.ps1`, durata totale 2,1 minuti, tutti i passi con esito positivo.

| Verifica | Esito |
|---|---|
| Prove del core su Windows (`cargo test --locked`) | **31 su 31** in 26,7 s |
| Interfaccia: installazione delle dipendenze e build | Riuscite (2 s e 1,1 s) |
| Shell Tauri: prima compilazione in assoluto | Riuscita al primo tentativo, 73,4 s |
| Programma di installazione | `Plutonio_0.1.0_x64-setup.exe`, **4,23 MB** (soglia P1-14: 15 MB), sha256 `2fe853659624f659a52bc8a452e13297d1b333e8751a80fcce67f71c0e90406d` |
| Eseguibile | 17,86 MB |
| P1-13 Avvio: comparsa della finestra, 5 giri | 295, 76, 46, 46, 46 ms (media 102 ms; soglia 1,5 s) |
| Memoria a riposo | 155,4 MB, 2 processi |
| P1-11 sull'app vera: 5 chiusure forzate e riavvii | L'app riparte ogni volta; database presente |
| Dati creati nella cartella temporanea | `plutonio.db`, `logs/plutonio.log`, `backups/`, `blobs/` |
| Dati veri (`%LOCALAPPDATA%\Plutonio`) | Non toccati: la cartella non esiste |

Limiti:
- Il tempo di avvio è la comparsa della finestra vista dall'esterno, non il primo contenuto disegnato: il valore reale percepito è più alto (il prototipo, misurato dall'interno, dava 533 ms). Il primo giro (295 ms) è quello a freddo.
- La memoria conta solo il processo dell'app e i suoi figli diretti; nel prototipo, contando tutti i processi di WebView2, erano 360 MB. I due numeri non sono confrontabili.
- Dopo le chiusure forzate è stato verificato che l'app riparte e che il database c'è, non l'integrità riga per riga (quella è coperta da P1-11 nel core).
- **Non ancora fatto:** installazione vera, uso, aggiornamento sopra, disinstallazione (T-19) e prova senza rete sull'app installata (T-25). Richiedono il consenso di Valerio all'installazione.

## Tappa 1.5 — Installazione reale su Windows, T-19 (2026-12-07, seconda parte)

Consenso di Valerio all'installazione: scritto nel thread il 7 dicembre 2026 («sì, installa»). Commit `7aec3e7`. Script `execution/scripts/t19_install_test.ps1`: **25 controlli su 25**.

Prima della prova è emerso un difetto, corretto: l'installer per utente di Tauri mette il programma in `%LOCALAPPDATA%\Plutonio`, la stessa cartella che il blueprint indicava per i dati. **I dati ora stanno in `%LOCALAPPDATA%\dev.plutonio.app\data`**, separati dal programma. La prima versione installata (commit `5e0edc4`) non era mai stata aperta e non conteneva dati; è stata disinstallata.

| Controllo | Esito |
|---|---|
| Build ripetuta sul commit corretto: 31 prove del core su 31, installer 4,23 MB (sha256 `a12fc4c35f5cfc0f032564af62bed77b8e65006d0a07a7b5d933225b3ad10334`), 5 avvii di prova (288, 45, 46, 46, 46 ms) | Superato |
| Installazione silenziosa per utente, senza amministratore; «Plutonio 0.1.0» tra le app installate | Superato |
| Programma in `%LOCALAPPDATA%\Plutonio\plutonio-desktop.exe`; dati in una cartella separata; nessun database nella cartella del programma | Superato |
| Primo avvio dell'app installata: finestra aperta, database creato | Superato |
| Uso: 30 componenti, 1 progetto, 1 backup caricati; archivio integro | Superato |
| Aggiornamento (reinstallazione sopra) e nuovo avvio: **impronta dei dati identica** prima e dopo | Superato |
| Ripristino del backup: rifiutato senza approvazione valida; riuscito con approvazione; registro integro | Superato |
| Disinstallazione: voce tra le app, eseguibile, cartella del programma e collegamenti rimossi; nessun processo, servizio, avvio automatico o attività pianificata | Superato |
| I dati dell'utente restano dopo la disinstallazione | Superato |
| Reinstallazione finale: app installata e pronta | Superato |

Stato lasciato sul PC: Plutonio 0.1.0 installato, con collegamenti nel menu Start e sul Desktop; dati di prova in `%LOCALAPPDATA%\dev.plutonio.app\data` (30 componenti, 1 progetto, 1 backup). Resta anche `%LOCALAPPDATA%\dev.plutonio.app\EBWebView`, la cartella di lavoro di WebView2.

Limiti e differenze, dichiarati:
- **«Aggiornamento» è una reinstallazione della stessa versione sopra quella esistente**, non il passaggio a una versione con numero più alto né un aggiornamento automatico (fuori dalla Fase 1). Il passaggio tra schemi di dati diversi è coperto da P1-02 nel core.
- **I dati di prova sono stati caricati con uno strumento di prova** (`cargo run --example t19`), non cliccando nell'interfaccia installata; l'approvazione del ripristino in quella prova l'ha data lo script, su dati di prova. Le schermate sono state provate nel browser (tappa 1.4), non dentro la finestra installata: **la prova d'uso della finestra vera spetta a Valerio**.
- **T-25 (senza rete) non è stata eseguita staccando la rete dal PC**: disattivare la rete è una modifica al sistema. Prove indirette: l'app non ha permessi né codice di rete (controllo automatico sul core, CSP di Tauri, nessuna richiesta esterna nella prova nel browser).
- La disinstallazione lascia i dati dell'utente e la cartella di WebView2: è il comportamento voluto per i dati; per cancellarli serve una scelta esplicita, non ancora offerta dall'app.
- L'app non è firmata.
- Nei rapporti prodotti sul PC le lettere accentate dei nomi dei controlli risultavano storpiate (script salvati senza BOM, letti come ANSI da PowerShell 5.1): corretto dopo la prova, non riverificato.

## Riepilogo della Fase 1 rispetto al blueprint (§11 e §15)

| Caso | Dove è provato | Esito |
|---|---|---|
| T-21 Ricerca | core + interfaccia | Superato |
| T-25 Offline | prove indirette (vedi limiti) | **Parziale** |
| T-19 Build reale | PC di Valerio, 25 controlli | Superato, con «aggiornamento» = reinstallazione |
| T-15 Confine di progetto | core, livello archivio | Superato |
| T-14 Segreti (log, registro, errori) | core, P1-12 | Superato |
| T-17 Autonomia e approvazione | core + interfaccia | Superato |
| T-23 Blocco dei non approvati (transizioni) | core, P1-07 | Superato |
| T-06 Licenza ignota | core + interfaccia | Superato |
| P1-01 … P1-05, P1-07 … P1-12 | core (anche su Windows) | Superati |
| P1-06 Volume | core, dati sintetici | Superato; dati reali in Fase 2 |
| P1-13 Avvio | PC, misura esterna | Superato entro soglia; misura grossolana |
| P1-14 Installer | PC | 4,23 MB, soglia 15 MB |

Conteggi: 31 prove automatiche del core (Linux e Windows), 27 casi di schema, 13 passaggi end-to-end nel browser, 25 controlli di installazione su Windows.

Manca per chiudere la fase (blueprint §15, punto 5): la prova diretta di Valerio e la sua approvazione.
