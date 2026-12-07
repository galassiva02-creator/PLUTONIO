# Blueprint della Fase 1 — Fondamenta desktop e dati

**Data:** 2026-12-07 · **Stato:** **approvato da Valerio il 7 dicembre 2026** (D-15) · **Autore:** Claude
**Fonti:** master v0.3 §10 (Fase 1), §30, §4.1, §8, §20, §24, §26; documenti di Fase 0; misure in `docs/prototype-results.md`.

Il codice dell'applicazione è autorizzato solo entro il perimetro di questo documento (invariante 1 di `CLAUDE.md`).

---

## 1. Che cosa si ottiene alla fine della Fase 1

Un'app Windows vera, che si installa con un normale programma di installazione, si apre, e permette di:

1. vedere un **catalogo** di componenti, cercarli a parole e filtrarli per tipo, host, rischio e stato;
2. aprire la **scheda** di un componente, con ogni dato marcato come letto, dichiarato, dedotto o ignoto;
3. creare e gestire **progetti**, ognuno con il suo profilo di autonomia;
4. fare e ripristinare un **backup** dei dati;
5. consultare il **registro delle attività** (chi ha fatto che cosa e quando), non modificabile.

Tutto funziona **senza rete**. L'app in questa fase **non importa repository, non avvia programmi esterni, non tocca Claude Code e non installa nulla**: sono compiti delle Fasi 2, 4 e 5.

Uscita richiesta dal master: «app desktop che avvia, salva e ricerca elementi del catalogo, senza ancora eseguire plugin esterni».

## 2. Dentro e fuori

| Dentro la Fase 1 | Fuori (fase) |
|---|---|
| Finestra, navigazione, cinque schermate (§3) | Importazione da GitHub, cartelle, archivi (2) |
| Database locale con migrazioni | Parser di skill, plugin, agent, hook, MCP (2) |
| Catalogo: elenco, scheda, ricerca testuale e filtri | Auditor e report (3) |
| Inserimento di componenti da **file JSON conforme allo schema** e da un insieme di **dati di prova** incluso | Guided Builder, modello AI (4) |
| Progetti e impostazioni | Rilevamento e uso di Claude Code (4) |
| Motore dei permessi e delle approvazioni, usato qui per le sole azioni dell'app (ripristino, cancellazione) | Installazione, rollback di componenti (5) |
| Backup e ripristino dei dati dell'app | Orchestrazione (6) |
| Registro delle attività con catena di hash | Ricerca semantica, grafo avanzato, vettori (7) |
| Tabelle del Second Brain **solo come schema**, con confine di progetto | Aggiornamento automatico dell'app, firma digitale, pubblicazione |
| Programma di installazione Windows (NSIS, per utente) | macOS, Linux (D-02) |

Perché il caricamento da file JSON: senza l'importazione (Fase 2) il catalogo sarebbe vuoto e non si potrebbe provare la ricerca. Il file viene solo letto e validato con lo schema; nulla viene eseguito. I 2.196 record prodotti dal prototipo di importazione sono già in questo formato e servono da prova di volume.

## 3. Le schermate

| Schermata | Che cosa mostra | Azioni |
|---|---|---|
| **Inizio** | Stato dell'app: numero di componenti, progetti, ultimo backup, versione dello schema, avvisi | Vai a… |
| **Catalogo** | Elenco con ricerca e filtri (tipo, ruolo, host, portabilità, rischio, stato, licenza) | Cerca, filtra, apri scheda, carica file JSON, carica dati di prova |
| **Scheda componente** | Descrizione, tipo, provenienza (repository, commit, percorso, hash), licenza con evidenza, permessi richiesti, superfici eseguibili, stato; ogni campo con la sua origine; `unknown` mostrato come «non noto» | Archivia (cancellazione logica) |
| **Progetti** | Elenco dei progetti, cartella, profilo di autonomia | Crea, modifica, archivia |
| **Impostazioni e dati** | Profilo predefinito (Autonomo controllato), cartella dei dati, backup esistenti | Backup ora, ripristina (chiede sempre conferma), apri cartella dei log |
| **Registro attività** | Eventi in ordine di tempo, con esito e verifica dell'integrità della catena | Filtra, verifica integrità |

Lingua dell'interfaccia: italiano, con i testi in file separati per poter aggiungere altre lingue (**assunzione**, modificabile). Aspetto: sobrio e funzionale; la cura grafica è la tappa "Stylize" del metodo BLAST e arriva dopo che le funzioni sono verificate.

## 4. Architettura

Scelte già motivate e misurate in Fase 0: Tauri 2 (ADR-003), SQLite con FTS5 (ADR-004), core in Rust, interfaccia React + TypeScript.

```
app/
  core/            crate Rust «plutonio-core»: nessuna dipendenza da Tauri, provabile da solo
    registry/      modello canonico, stati e transizioni
    store/         SQLite, migrazioni, ricerca FTS5
    policy/        profili di autonomia, regole allow/ask/deny, approvazioni
    audit_log/     registro con catena di hash, mascheramento dei segreti
    backup/        creazione, verifica, ripristino
  desktop/         crate Rust «plutonio-desktop»: finestra Tauri e comandi tipizzati (strato sottile)
  ui/              React + TypeScript: schermate, nessuna logica di dominio
  schemas/         → usa `architecture/schemas/` come fonte unica dei tipi
  tests/           dati fissi (30 componenti di T-21) e prove end-to-end
```

Regole:

- **L'interfaccia non tocca mai il database né i file:** passa solo per i comandi del §6. Vale la stessa disciplina provata nel prototipo.
- **Il core non conosce Tauri:** così i test del core girano ovunque, anche in cloud, e un eventuale cambio di shell non lo tocca.
- **Permessi Tauri al minimo:** solo `core:default` più l'apertura di una cartella nel gestore file e la finestra di scelta file. Nessun plugin shell, nessun accesso di rete, CSP restrittiva. In Fase 1 l'app **non avvia alcun processo esterno**.
- **Versioni fissate** con `Cargo.lock` e `package-lock.json`. Base di partenza: quelle provate il 7 dicembre 2026 (tauri 2.13.0, rusqlite 0.43.0 con SQLite incluso, vite 8.4.1, typescript 7.0.2). La versione di React e le altre librerie dell'interfaccia vanno verificate alla fonte al momento della creazione del progetto e annotate.
- **Dipendenze nuove:** ognuna con licenza verificata e motivo, elencate in `docs/dependencies.md`.

## 5. Dati

**Dove:** `%LOCALAPPDATA%\dev.plutonio.app\data\` (per utente, senza diritti di amministratore). Corretto il 2026-12-07: la proposta iniziale `%LOCALAPPDATA%\Plutonio\` coincideva con la cartella in cui l'installer mette il programma.

```
plutonio.db        database SQLite (WAL)
blobs/             archivio dei contenuti indirizzato per hash (vuoto o quasi in Fase 1)
backups/           copie verificate
logs/              log tecnici a rotazione
```

**Tabelle create in Fase 1** (dal modello canonico, `architecture/canonical-data-model.md`):

| Gruppo | Tabelle | Uso in Fase 1 |
|---|---|---|
| Sistema | `schema_migrations`, `settings` | Pieno |
| Catalogo | `source_repository`, `import`, `component`, `component_version`, `permission_requirement`, `executable_surface`, `component_fts` | Pieno (popolate da file JSON) |
| Governo | `project`, `policy`, `approval`, `audit_event` | Pieno |
| Second Brain | `knowledge_item`, `knowledge_version`, `chunk`, `edge` | Solo schema, con `project_id` obbligatorio e test del confine |
| Rinviate | analisi, pacchetti, installazioni, runtime | Non create: arrivano con la migrazione della loro fase |

**Regole fatte rispettare dal database, non solo dal codice:**

- stati ammessi e transizioni valide tramite vincoli e trigger (una versione non diventa `approved` se non da `reviewed` e con un'approvazione dell'utente);
- `scripts_executed` sempre falso;
- `audit_event` solo in aggiunta: aggiornamenti e cancellazioni rifiutati da trigger; ogni evento porta l'hash del precedente;
- identificatori ULID, orari UTC ISO 8601, hash con prefisso `sha256:`.

**Migrazioni:** file SQL numerati, applicati in una transazione all'avvio; prima di ogni migrazione viene fatto un backup verificato; se la migrazione fallisce il database resta com'era e l'app lo dice. Un database creato da una versione più nuova dell'app non viene aperto in scrittura.

## 6. Comandi tra interfaccia e core

Ogni comando ha ingresso e uscita tipizzati e restituisce o un risultato o un errore tipizzato (§7). Gli schemi dei comandi stanno in `architecture/schemas/ipc/`, con esempi validi e non validi, **prima** dell'implementazione (metodo data-first).

| Comando | Ingresso | Uscita | Scrive? |
|---|---|---|---|
| `app_status` | — | versione app e schema, conteggi, ultimo backup, avvisi | No |
| `catalog_search` | testo, filtri, pagina, `project_id` | elenco di schede brevi, totale | No |
| `component_get` | `id` | scheda completa con origini | No |
| `component_archive` | `id` | esito | Sì |
| `catalog_load_json` | percorso scelto dall'utente | accettati, rifiutati con motivo | Sì |
| `catalog_load_fixtures` | — | accettati | Sì |
| `project_list` / `project_create` / `project_update` / `project_archive` | dati del progetto | progetto | Sì |
| `settings_get` / `settings_set` | chiave, valore | impostazioni | Sì |
| `backup_create` | — | backup con hash e verifica | Sì |
| `backup_list` | — | elenco | No |
| `backup_restore` | `id`, `approval_id` | esito | Sì, **solo con approvazione** |
| `approval_request` / `approval_decide` | soggetto, piano e suo hash | approvazione | Sì |
| `audit_list` | filtri, pagina | eventi | No |
| `audit_verify` | — | catena integra oppure primo punto di rottura | No |

Ogni comando che scrive registra un evento nel registro attività nella stessa transazione.

## 7. Errori

Un solo formato: `code`, `message` (in italiano, comprensibile), `details` (mascherati), `retryable`.
Codici della Fase 1: `validation_failed`, `not_found`, `conflict`, `invalid_transition`, `approval_required`, `approval_mismatch` (il piano è cambiato dopo l'approvazione), `schema_too_new`, `migration_failed`, `backup_failed`, `backup_unverified`, `storage_error`, `io_denied`, `internal`.

L'app non mostra mai «riuscito» se non ha verificato l'esito.

## 8. Backup e ripristino

- **Creazione:** copia coerente del database con il meccanismo di backup di SQLite, più l'elenco dei blob con i loro hash; poi verifica (`integrity_check`, hash del file). Un backup non verificato non è utilizzabile.
- **Quando:** a richiesta; automaticamente prima di ogni migrazione e prima di ogni ripristino.
- **Ripristino:** è un'azione distruttiva, quindi chiede sempre conferma (anche con il profilo Autonomo controllato), mostra che cosa verrà sostituito, e prima salva lo stato corrente.
- **Conservazione:** gli ultimi 10 backup automatici; quelli manuali restano finché l'utente non li cancella.

## 9. Registro attività e log

- **Registro attività** (`audit_event`): attore, azione, soggetto, esito, dettagli mascherati, hash dell'evento precedente. Serve a T-17 e, più avanti, a installazioni e orchestrazione.
- **Log tecnici:** file a rotazione in `logs/`, solo locali.
- **Segreti:** un filtro unico maschera token e chiavi (modelli noti e valori registrati come segreti) prima di scrivere in log, registro ed errori. In Fase 1 l'app non gestisce ancora segreti; il filtro e il suo test ci sono già perché tutto ciò che verrà dopo scrive attraverso di lui.

## 10. Sicurezza in questa fase

| Regola | Come si verifica |
|---|---|
| Nessuna connessione di rete | Nessun permesso di rete in Tauri; prova con rete disattivata (T-25) |
| Nessun processo esterno avviato | Nessun plugin shell; ricerca nel codice di chiamate di avvio processi come controllo automatico |
| Il file JSON caricato è un dato | Validazione con lo schema; testo mostrato senza interpretarlo come HTML; caso di prova con testo di prompt injection |
| Azioni distruttive sempre confermate | Test del motore dei permessi (P1-10) |
| Nessuna scrittura fuori dalla cartella dei dati | Test che confronta l'elenco dei file prima e dopo |
| Niente diritti di amministratore | Installazione per utente |

## 11. Prove

Criteri di accettazione già definiti che la Fase 1 copre:

| Caso | Copertura in Fase 1 |
|---|---|
| T-21 Ricerca | Completa: 30 componenti fissi, filtri combinati |
| T-25 Offline | Completa per le funzioni presenti |
| T-19 Build reale | Parziale: installo, uso, installo una build più nuova sopra, i dati restano, disinstallo senza residui attivi, il backup si ripristina. L'aggiornamento automatico non è in questa fase |
| T-15 Confine di progetto | A livello di archivio: una ricerca dal progetto B non restituisce righe del progetto A |
| T-14 Segreti | Per log, registro ed errori dell'app |
| T-17 Autonomia e approvazione | Per le azioni dell'app: una a basso rischio procede e viene registrata, il ripristino attende l'approvazione |
| T-23 Blocco dei non approvati | A livello di transizioni di stato |
| T-06 Licenza ignota | Visualizzazione: «non nota», mai un valore plausibile |

Prove proprie della Fase 1:

| ID | Prova | Esito atteso |
|---|---|---|
| P1-01 | Primo avvio su un PC senza dati | Database creato, schema alla versione corrente, evento registrato |
| P1-02 | Migrazione da uno schema precedente | Backup automatico verificato, dati conservati |
| P1-03 | Migrazione che fallisce a metà | Database identico a prima (hash), errore `migration_failed` |
| P1-04 | Database di una versione futura | Non aperto in scrittura, errore `schema_too_new` |
| P1-05 | File JSON con record non validi | I validi entrano, gli altri sono rifiutati con il motivo; nessun record parziale |
| P1-06 | Caricamento dei 2.196 record reali | Sotto i 5 secondi; ricerca sotto i 50 ms percepiti |
| P1-07 | Transizione di stato vietata tentata direttamente sul database | Rifiutata dal vincolo |
| P1-08 | Modifica o cancellazione di un evento del registro | Rifiutata; `audit_verify` segnala una manomissione fatta a file |
| P1-09 | Backup, modifica dei dati, ripristino | Dati uguali al momento del backup (hash) |
| P1-10 | Ripristino senza approvazione, o con piano cambiato | `approval_required` / `approval_mismatch` |
| P1-11 | Chiusura forzata durante una scrittura | Alla riapertura nessun dato corrotto |
| P1-12 | Token fittizio in un file caricato e in un errore | Mai in chiaro in log e registro |
| P1-13 | Avvio dell'app | Finestra pronta entro 1,5 s sul PC di riferimento (il prototipo: 0,5 s) |
| P1-14 | Dimensione dell'installer | Sotto i 15 MB (il prototipo: 2,6 MB) |

Dove si eseguono: le prove del core (Rust) in cloud a ogni modifica; la build Windows, l'installer e le prove sull'app vera sul computer di Valerio, come ha scelto. Le prove manuali hanno una lista di controllo in `execution/procedures/`.

## 12. Ordine di lavoro

Ogni tappa finisce con prove eseguite e risultati scritti in `memory/progress.md`.

| Tappa | Contenuto | Prova di chiusura |
|---|---|---|
| 1.0 | Schemi dei comandi, degli errori e SQL della prima migrazione, con esempi validi e non validi | Validatore degli schemi verde |
| 1.1 | Core: archivio, migrazioni, registro attività | P1-01…04, P1-07, P1-08, P1-11 |
| 1.2 | Core: catalogo, caricamento da JSON, ricerca | T-21, T-06, P1-05, P1-06 |
| 1.3 | Core: progetti, impostazioni, permessi, backup | T-15, T-17, P1-09, P1-10, P1-12 |
| 1.4 | Shell Tauri e schermate collegate ai comandi | Prova end-to-end delle sei schermate |
| 1.5 | Installer Windows e prove sul PC | T-19 (parziale), T-25, P1-13, P1-14 |
| 1.6 | Rapporto di fase, aggiornamento di requisiti e decisioni | Presentazione a Valerio |

## 13. Che cosa serve da Valerio

- **Ora:** l'approvazione di questo blueprint.
- **Alla tappa 1.5:** il consenso a installare sul suo PC l'app di prova (è un'installazione di software), e pochi minuti per provarla di persona.
- **Come lavoreremo con il suo PC:** il codice viene scritto e caricato su GitHub dal cloud; il PC lo scarica e lo compila soltanto. Così non serve più alcun caricamento dal PC, che il controllo dei permessi blocca.
- **Non serve ora:** nessuna spesa, nessun account, nessuna credenziale.

## 14. Rischi e punti aperti

| Punto | Che cosa si propone |
|---|---|
| App non firmata: Windows mostra un avviso a chi la scarica | Accettabile finché la usa solo Valerio. La firma ha un costo: si decide prima di distribuirla ad altri |
| Compilazione Rust lenta (70 s a freddo) | Accettata; quella incrementale è più rapida. Da misurare |
| Una sola macchina di prova, molto potente | Soglie di prestazione prudenti; prova su un PC modesto prima del rilascio dell'MVP |
| Tipi generati dagli schemi JSON per Rust e TypeScript | Strumento da scegliere e verificare alla tappa 1.0; in alternativa tipi scritti a mano con test di conformità agli schemi |
| Vocabolario delle capacità e duplicati per host (punti aperti del modello dati) | Non bloccano la Fase 1: si affrontano in Fase 2 con dati reali |
| D-05 («SIGMA MCP») e D-08 (modello AI e costi) | Non toccano la Fase 1 |

## 15. Quando la Fase 1 è finita

1. Tutte le prove del §11 eseguite, con esiti consultabili nel repository; quelle non eseguibili dichiarate come tali.
2. Installer Windows costruito da un commit preciso e provato sul PC di Valerio.
3. Nessuna connessione di rete e nessun processo esterno nell'app.
4. `docs/requirements-matrix.md`, `memory/decisions.md` e `memory/progress.md` aggiornati.
5. Valerio ha provato l'app e approva il passaggio alla Fase 2.
