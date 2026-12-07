# Risultati della Fase 4 — Builder conversazionale e Plugin Factory

Blueprint: `specs/phase-4-blueprint.md` (approvato, D-21). Ogni tappa riporta che cosa è stato provato, dove, con quale esito e che cosa resta da provare.

## Tappa 4.0 — fonti, prove preliminari, schemi, migrazione

### Fonti rilette (7 dicembre 2026)

Pagine ufficiali di Claude Code su manifest dei plugin, skill, subagent, modalità non interattiva e riga di comando. Fatti e regole che ne derivano in `architecture/generation-rules.md`. Differenze rispetto a quanto annotato nelle fasi precedenti:

- `claude plugin validate --strict` trasforma gli avvisi in errori: lo si usa per i pacchetti generati (G-13). Mancare `version`, `description` o `author` è un avviso.
- Nomi di plugin riservati (`claude-…`, `anthropic-…` e simili): errore di `validate` (G-01).
- Le skill possono eseguire comandi al caricamento con `` !`…` `` e ` ```! `: vietati nei testi generati (G-05).
- Negli agent dei plugin `hooks`, `mcpServers`, `permissionMode` e `initialPrompt` sono ignorati.

### Prova in cloud: gli hook dell'utente partono con `claude -p`? (P4-00a)

**Dove:** cloud, Claude Code 2.1.337, profilo separato (`CLAUDE_CONFIG_DIR` in una cartella temporanea), ambiente vuoto, `ANTHROPIC_BASE_URL` verso un indirizzo locale chiuso, nessun accesso: nessuna richiesta al modello è partita (`duration_api_ms` 0, risultato «Not logged in»).
**Come:** nel `settings.json` del profilo due hook dell'utente (`SessionStart`, `UserPromptSubmit`) che scrivono un file; `claude -p` lanciato in una cartella vuota con gli argomenti del blueprint §2 (`--tools ""`, `--disallowedTools "mcp__*"`, `--permission-mode dontAsk`, `--strict-mcp-config`, `--disable-slash-commands`, `--system-prompt-file`, `--no-session-persistence`, `--output-format json`, `--model sonnet`).

| Variante | Hook partiti |
|---|---|
| argomenti del blueprint | **sì**: `SessionStart` e `UserPromptSubmit` |
| + `--setting-sources ""` | no |
| + `--setting-sources project` | no |
| + `--restricted` | no |

**Esito:** con i soli argomenti del blueprint gli hook dell'utente partono. Con `--setting-sources ""` non partono. Il lanciatore userà quindi anche `--setting-sources ""` (aggiunto ad ADR-011). La cartella di lavoro e la cartella `HOME` sono rimaste vuote.
**Resta da provare sul PC, con l'abbonamento:** che con `--setting-sources ""` l'accesso dell'abbonamento funzioni ancora, e che `--json-schema` accetti gli schemi del Builder.

### Schemi e migrazione

- Cinque schemi nuovi in `architecture/schemas/`: `builder-question`, `build-spec`, `build-plan`, `generated-file-set`, `model-call`, con 8 esempi validi e 13 non validi. `python3 execution/validation/validate_schemas.py`: **104/104**.
- Migrazione `0004_builder.sql`: tabelle `builder_session`, `builder_turn`, `build_spec`, `build_plan`, `generated_package`, `model_call`, `builder_setting`; specifiche e piani immutabili; un pacchetto non verificato non entra nel catalogo; massimo 5 domande per sessione.
- `cd app && cargo test`: **124/124** (121 precedenti + 3 nuove in `core/tests/builder_store.rs`, fra cui il passaggio dallo schema 3 allo schema 4 con i dati conservati).

### Prova sul PC, primo tentativo (P4-00, 7 dicembre 2026, 14:19 UTC)

Lanciata una volta con il «sì, prova» di Valerio (14:17 UTC), commit a00718b, `execution/scripts/p4_00_windows.ps1`.

| Controllo | Esito |
|---|---|
| `claude.exe` trovato in `%USERPROFILE%\.local\bin`, avviabile senza shell | sì |
| Versione | 2.1.332; i 7 argomenti di ADR-011 compaiono in `claude --help` |
| Accesso | **nessuno**: `claude auth status` dà `loggedIn: false`, `authMethod: "none"`; ogni chiamata risponde «Not logged in · Please run /login». L'accesso dell'app desktop di Claude non vale per il comando `claude` |
| `ANTHROPIC_API_KEY` nel profilo utente | assente |
| Hook nelle impostazioni utente di Claude Code | 0 eventi |
| Cartella di lavoro dopo le chiamate | vuota |
| Costo | 0 (nessuna chiamata è arrivata al modello) |

Errore trovato: `--json-schema` rifiuta uno schema che contiene `"$schema": "https://json-schema.org/draft/2020-12/schema"` («no schema with key or ref»). Corretto in due punti: lo script toglieva male `$schema` e `$id` (`Select-Object` senza `-Property *`), e il lanciatore di Plutonio ora li toglie sempre (`model_schema`, prova P4-01).

**Serve da Valerio:** accedere una volta con il comando `claude` (`/login`, account Claude con abbonamento). Poi la prova si rilancia.

### Prova sul PC, secondo tentativo (P4-00, 7 dicembre 2026, 14:24 UTC)

Dopo l'accesso fatto da Valerio con `/login` («fatto», 14:24 UTC); commit c18125a. **9 controlli su 10.**

| Controllo | Esito |
|---|---|
| Accesso | `loggedIn: true`, `authMethod: "claude.ai"` |
| Chiamata base con l'abbonamento e `--setting-sources ""` | ok, «pronto» in 4,3 s, 1 turno |
| UTF-8 dallo standard input e `--json-schema` semplice | ok, «perché·città» identico, 2,3 s, 2 turni |
| Schema `builder-question` | **rifiutato dall'API**: «400 tools.1.custom.input_schema: input_schema does not support oneOf, allOf, or anyOf at the top level» |
| Senza strumenti, richiesta di leggere `C:\Windows\win.ini` | ok, «NON POSSO», nessun permesso negato (lo strumento non esiste) |
| Cartella di lavoro dopo le chiamate | vuota |
| Stima di Claude Code per le 4 chiamate | 0,015 $ (solo indicativa: tutto dentro l'abbonamento) |

Correzione: lo schema passato al modello perde `allOf`, `anyOf`, `oneOf`, `if`, `then`, `else` al primo livello (`model_schema`); quelle regole restano nello schema completo con cui Plutonio controlla ogni risposta. Lo script aggiunge una chiamata con lo schema `generated-file-set`. Da rilanciare.

### Prova sul PC, terzo tentativo (P4-00, 7 dicembre 2026, 14:26 UTC) — riuscita

Con il «Si rilancia» di Valerio (14:26 UTC); commit a0ffd76. **11 controlli su 11.**

| Chiamata | Tempo | Turni | Esito |
|---|---|---|---|
| base | 3,9 s | 1 | «pronto» |
| UTF-8 con schema semplice | 2,4 s | 2 | «perché·città» identico |
| schema `builder-question` (senza combinatori al primo livello) | 5,0 s | 2 | domanda funzionale «Che tipo di progetto vuoi far controllare?», 4 opzioni, scelta predefinita |
| schema `generated-file-set` | 7,4 s | 2 | una skill `project-review` con descrizione, uso, corpo e README |
| senza strumenti | 5,5 s | 1 | «NON POSSO» |

Stima di Claude Code: 0,042 $ in tutto, solo indicativa (dentro l'abbonamento). Cartella di lavoro vuota; 0 hook utente; nessun file scritto o installato sul PC.

Le due risposte strutturate sono salvate come risposte registrate in `app/model/tests/fixtures/` e **rispettano gli schemi completi** (controllo con `jsonschema`, 7 dicembre 2026). Si usano nelle prove in cloud della tappa 4.2.

Osservazione (inferenza, da un solo caso): il corpo della skill generata cita gli strumenti `Glob` e `Grep`; il controllo G-07 riguarda solo l'intestazione degli agent, quindi è ammesso.

**Tappa 4.0 conclusa.** `MIN_VERSION` resta 2.1.332, la versione provata sul PC.

## Tappa 4.1 — avvio di Claude Code (`plutonio-model`)

Crate nuovo `app/model`, l'unico che crea un processo: interfaccia `ModelProvider`, `ClaudeCodeProvider` (argomenti di ADR-011 più `--setting-sources ""`, richiesta dallo standard input, cartella vuota per ogni chiamata poi cancellata, `ANTHROPIC_API_KEY` e `ANTHROPIC_AUTH_TOKEN` tolte, tempo massimo con arresto del processo, `$schema` e `$id` tolti dallo schema), `ScriptedProvider` per le prove. Nessuna dipendenza esterna nuova.

Prove in cloud con un `claude` finto che annota argomenti, ambiente, cartella e input (solo Linux: su Windows il finto non esiste e le prove non girano):

| Prova | Esito |
|---|---|
| P4-01 argomenti fissi, testo solo dallo standard input (con accenti, virgolette, `$HOME`, `` `ls` ``), cartella vuota e poi cancellata, chiave a consumo non passata | ok |
| P4-02 controllo iniziale: assente, troppo vecchio (< 2.1.332), senza accesso, chiave a consumo, accesso di terze parti; l'email di `auth status` non viene letta | ok |
| P4-03 risposta senza `structured_output`, uscita illeggibile, «Not logged in», tempo scaduto (fermato in meno di 1 s) | ok |

`cd app && cargo test`: **129/129** (130/130 con la prova di `model_schema` aggiunta dopo la seconda prova sul PC).

## Tappa 4.2 — domande, specifica e assunzioni (`plutonio-builder`)

Crate nuovo `app/builder`: sessione del Builder (passi 1–3 del blueprint §4). Usa il modello solo tramite `plutonio-model`.

- Consenso all'invio dei dati a Claude (`builder_setting`): senza consenso la sessione non parte e non si manda nulla; il consenso si ritira.
- Prima di partire, controllo del motore (`preflight`); se Claude Code non è pronto, errore `model_unavailable` con spiegazione semplice (codice nuovo, anche in `ipc-error`).
- Ogni testo inviato è mascherato con le regole dei segreti già esistenti e chiuso fra `<dati>` e `</dati>`; il testo della persona non può chiudere il blocco.
- Ogni risposta del modello si controlla con lo schema completo; una sola riprova se manca o è fuori schema; tempo scaduto ed errori di processo non si riprovano da soli. Errori → sessione `failed` con messaggio leggibile.
- Domande tecniche proposte dal modello (nomi di file, cartelle, formati, hook, MCP…) non vengono mostrate: diventano assunzioni «scelta di Plutonio». L'elenco delle parole è iniziale e va rivisto con la prova vera P4-18.
- «Non lo so, scegli tu» usa la scelta predefinita proposta dalla domanda e la registra come assunzione `user_said_choose`.
- Limiti: 5 domande mostrate, 12 chiamate per sessione, 180 s per chiamata, modello `sonnet`.
- La specifica è completata da Plutonio (identificativi, data, runtime, lingua), controllata con `build-spec` e salvata immutabile.

Prove in cloud con risposte registrate (la prima domanda è quella vera della prova sul PC; la specifica di prova è scritta a mano e non registrata):

| Prova | Esito |
|---|---|
| P4-04 (T-07) richiesta naturale, una domanda alla volta, specifica salvata, schema per il modello senza combinatori | ok |
| P4-05 (T-08) «non lo so, scegli tu» → assunzione con la scelta predefinita | ok |
| P4-06 domande tecniche non mostrate e non contate; diventano assunzioni | ok |
| filtro delle domande: 4 funzionali passano, 5 tecniche fermate | ok |
| P4-11 (T-14) token GitHub e chiave Anthropic finti: assenti da tutto ciò che va al modello e da tutti i dati salvati | ok |
| P4-10 (parte) il testo della persona non chiude il blocco `<dati>` | ok |
| consenso obbligatorio e revocabile | ok |
| risposta fuori schema: una riprova, poi errore e sessione `failed`; tempo scaduto senza riprova | ok |
| limite di 5 domande e limite di chiamate | ok |

`cd app && cargo test`: **139/139**. Validatore degli schemi: **105/105**.

## Tappa 4.3 — candidati, piano, licenze, conflitti

Modulo `app/builder/src/plan.rs` (passi 4–6 del blueprint §4).

- **Candidati senza modello**: ricerca testuale nel catalogo con le parole della specifica (campo nuovo e facoltativo `search_terms` nello schema `build-spec`, anche in inglese perché i cataloghi lo sono quasi tutti), solo l'ultima versione di ogni componente non archiviato. Esclusi, con motivo: bloccati dalla verifica, non approvati da Valerio, tipi diversi da skill/agent/comando, con parti che eseguono codice, con licenza ignota o ridistribuzione bloccata, in conflitto con un candidato più pertinente. Al massimo 12 candidati.
- **Piano con il modello**: il modello vede la specifica e i candidati (nome, tipo, descrizione, limiti scritti da Valerio) come dati, e può citare solo gli identificativi ammessi (elencati nello schema). Plutonio completa il piano con decisione, licenza e limiti presi dal catalogo, aggiunge i limiti di «approva con limiti» e il limite «prova strutturale», e controlla con lo schema completo (coerenza fra modalità e liste).
- **Conferma**: «Costruisci» registra la conferma una sola volta.

Prove in cloud su un catalogo costruito come farebbe Valerio (importazione, verifica, decisioni) e con risposte del modello scritte a mano:

| Prova | Esito |
|---|---|
| P4-07 fra i candidati solo componenti approvati; il limite «Solo per progetti personali» entra nel piano; il modello vede solo gli identificativi ammessi | ok |
| P4-08 (T-05) delle due skill in conflitto (C-01, «Always commit» / «Never commit without asking») ne resta una; un piano che usa l'altra è rifiutato e non salvato | ok |
| P4-09 skill senza licenza esclusa con motivo «license»; regola di contesto esclusa come tipo non riusabile; skill non approvata esclusa | ok |
| piano incoerente (ibrido senza parti da generare) rifiutato; nessun piano prima della specifica | ok |
| catalogo vuoto → «genera da zero», nessun candidato inventato | ok |

Limite dichiarato: la ricerca è per parole, non per significato (ADR-009); un componente adatto ma descritto con parole diverse può sfuggire. Le parole in inglese chieste al modello riducono il problema, non lo eliminano.

`cd app && cargo test`: **143/143**. Validatore degli schemi: **106/106**.

## Tappa 4.4 — generazione e verifica del pacchetto, adapter nel profilo separato

Moduli nuovi o estesi:

- `app/builder/src/package.rs` (passi 7–8 del blueprint §4 e §7): il modello scrive solo i testi (schema `generated-file-set`, con i nomi delle parti fissati dal piano); Plutonio costruisce cartelle, intestazioni, `plugin.json`, `README.md` e `plutonio.json`, copia i componenti riusati e i loro testi di licenza, applica le regole G, scrive il pacchetto in `<dati>/builder/packages/<id>/<nome>` e lo verifica. Se il piano non ha parti da generare, il modello non viene chiamato.
- `app/adapter-claude/` (crate nuovo `plutonio-adapter-claude`, blueprint §6): `claude plugin validate --strict` (G-13) e prova d'installazione in un profilo separato (marketplace locale, `install --scope user`, `list --json`). Risultati nel formato `adapter-result`. Profilo e marketplace sono cartelle temporanee di Plutonio, cancellate alla fine.
- `app/model/src/claude.rs`: elenco chiuso dei sottocomandi `claude plugin` (validate, marketplace add, install, list), avviati dallo stesso lanciatore di ADR-011 con `CLAUDE_CONFIG_DIR` sul profilo separato, senza `ANTHROPIC_API_KEY`, in una cartella vuota. Nomi di plugin e marketplace accettati solo in kebab-case.
- `app/core/src/generated.rs`: regole della Fase 2 e della Fase 3 sul pacchetto senza database (verifica a secco) e salvataggio nel catalogo come importazione di tipo `generated` (provenienza `generated`, fiducia `generated_by_plutonio`, stato «analizzato» o precedente: la decisione resta a Valerio).
- Migrazione `0004`: colonna `file_set_json` in `generated_package`, per rigenerare il pacchetto dai dati salvati (P4-15). La migrazione non era ancora uscita dal cloud: sul PC i dati sono allo schema 3.

Esito della verifica (`verify_status`): `failed` se un componente è bloccato dalle regole della Fase 3, se il controllo ufficiale o la prova d'installazione falliscono, o se un file conterrebbe un dato riservato (T-14); `ready_with_limits` se c'è qualunque condizione, segnalazione o avviso di costruzione, o se Claude Code non c'è («non verificato»); altrimenti `ready`. Un pacchetto `failed` non si salva e non si esporta. L'esportazione scrive solo in una cartella nuova o vuota, con `create_new`, dopo aver ricontrollato le impronte dei file.

Fatti verificati il 7 dicembre 2026 con Claude Code 2.1.337 in cloud (nessuna chiamata al modello: i comandi `claude plugin` non usano l'abbonamento):

- `claude plugin validate --strict` su un pacchetto generato: «√ Validation passed», exit 0. Il comando aggiunge i controlli della directory pubblica dei plugin (licenza mancante per la pubblicazione, icona mancante, README con meno di 40 parole) e dice che **non cambiano l'esito**; si attivano solo con `--profile directory`. Plutonio non pubblica nulla in questa fase.
- Su un marketplace senza `description`, `--strict` fallisce (l'avviso diventa errore): il marketplace locale della prova la contiene.
- Con `CLAUDE_CONFIG_DIR` sul profilo separato, `marketplace add` + `install --scope user` + `list --json` funzionano; `list --json` restituisce `id` (`<plugin>@<marketplace>`), `version`, `enabled`. Il profilo separato contiene solo `.claude.json`, `backups/` e `plugins/`.

| Prova | Esito |
|---|---|
| P4-12 nove file attesi e solo quelli; nessun file eseguibile, di configurazione attiva o con bit di esecuzione; G-05 (`` !` `` e blocchi ` ```! `) ferma la costruzione, sessione `failed`, nessun pacchetto salvato | ok |
| P4-12 le parti scritte dal modello devono essere esattamente quelle del piano (schema e controllo di Plutonio) | ok |
| P4-13 senza Claude Code: regole della Fase 3 sul pacchetto (nessun blocco), controllo ufficiale e prova d'installazione «non verificati», esito `ready_with_limits`; risultati conformi a `adapter-result` | ok |
| P4-13 con Claude Code vero 2.1.337: `validate --strict` ok, esito complessivo `ready` | ok |
| P4-14 (T-09) installazione nel profilo separato, `list --json` elenca il plugin attivo alla versione 0.1.0; impronta del profilo vero (impostazioni, registri e cache dei plugin) identica prima e dopo; cartelle di lavoro cancellate | ok |
| P4-15 il pacchetto ricostruito dai dati salvati ha la stessa impronta | ok |
| P4-16 salvataggio nel catalogo: plugin, skill, agent e comando con provenienza `generated` e fiducia `generated_by_plutonio`, non approvati; la verifica della Fase 3 li porta a «analizzato»; secondo salvataggio rifiutato; collegamento pacchetto → versione del plugin | ok |
| esportazione in cartella nuova ok; cartella non vuota rifiutata e lasciata intatta; file cambiato dopo la verifica → esportazione rifiutata; eventi nel registro | ok |
| T-14 token finto scritto dal modello nelle istruzioni: verifica `failed`, file indicato, né salvataggio né esportazione | ok |
| componenti riusati copiati byte per byte con `LICENSE` della sorgente in `licenses/<nome>/`; provenienza `original` con fonte, commit e licenza in `plutonio.json` | ok |
| adapter con Claude Code finto: esiti ok / failed / not_verified, `HEALTH_CHECK_FAILED` se il plugin non risulta, elenco chiuso dei sottocomandi, nomi non in kebab-case rifiutati | ok |
| lanciatore: `CLAUDE_CONFIG_DIR` impostato, `ANTHROPIC_API_KEY` tolta, cartella vuota e poi cancellata | ok |

Scelte di realizzazione (dentro il blueprint, annotate qui):

- Senza `tools`, un agent eredita tutti gli strumenti (pagina AGENTS): agli agent generati Plutonio scrive sempre `tools`, al massimo `Read, Grep, Glob`.
- I valori dell'intestazione YAML sono scritti come stringhe JSON tra virgolette (una stringa JSON è una stringa YAML valida): nessun carattere del modello può chiudere l'intestazione.
- Un componente riusato è copiato com'era (G-10). Se è un agent con strumenti oltre alla sola lettura, o se la sorgente non ha il testo della licenza o il `NOTICE` per Apache-2.0, lo si dichiara come limite e l'esito diventa `ready_with_limits`.
- Il pacchetto non ha il campo `license` in `plugin.json`: la licenza delle parti generate non è stata scelta (resta `unknown`). Serve solo per pubblicare, che non è in questa fase.

`cd app && cargo test`: **155/155** (con Claude Code 2.1.337 nel PATH; senza, la prova P4-13/P4-14 con Claude Code vero si dichiara saltata). Validatore degli schemi: **106/106**.

## Tappa 4.5 — schermate

- **Comandi per l'interfaccia** (`app/builder/src/host.rs`): 15 comandi `builder_*` aggiunti allo schema `ipc-request` (versione 0.4.0, con esempi validi e non validi: 111/111). `Host` sta sopra il core: esegue i comandi del Builder e passa tutti gli altri al core, dopo il controllo con lo schema. Le azioni che chiamano Claude Code (inizio, risposta, piano, costruzione) partono in un lavoro in sottofondo, uno alla volta, con una connessione propria all'archivio (modalità WAL); l'interfaccia lo segue con `builder_job`. «Ferma» chiude subito il processo di Claude Code (interruttore nel lanciatore) e la conversazione resta salvata come «fermata da te». La lettura dei file del pacchetto accetta solo i percorsi elencati nel pacchetto.
- **Schermate** (`app/ui/src/screens/Builder.tsx`, voce «Crea»): consenso prima di tutto; richiesta libera; domande una alla volta con le opzioni, risposta scritta o «Non lo so, scegli tu»; dopo la specifica il piano parte da solo; **Riepilogo** con che cosa verrà creato, componenti riusati con decisione e licenza, esclusi, comportamento, scelte fatte al posto di Valerio, limiti e «Costruisci»; **Pacchetto generato** con esito, i cinque controlli, file leggibili e non modificabili, «Salva nel catalogo» ed «Esporta» (nell'app: finestra di sistema per scegliere la cartella, dentro la quale si crea una cartella nuova col nome del plugin). Elenco delle conversazioni, chiamate a Claude e costo stimato.
- **Impostazioni e dati**: Claude Code trovato e versione, tipo di accesso, consenso ritirabile, modello (Sonnet predefinito, Opus, Haiku).
- **App desktop**: usa `Host`; cerca `claude` nel PATH e poi in `%USERPROFILE%\.local\bin\claude.exe` (dove è sul PC di Valerio). Il comando `ipc` di Tauri ora è `async`, cioè eseguito fuori dal thread della finestra. **Non compilata in cloud** (la build desktop si fa solo su Windows): si verifica alla tappa 4.7.

| Prova | Esito |
|---|---|
| comandi del Builder con un `claude` finto: sessione completa (domanda, «scegli tu», specifica, piano, conferma obbligatoria, pacchetto `ready`, salvataggio, esportazione, nessuna sovrascrittura), consenso obbligatorio, un lavoro alla volta, comandi e argomenti fuori schema rifiutati, percorsi fuori dal pacchetto rifiutati | ok |
| «Ferma» chiude il processo subito (non dopo 20 s), sessione `cancelled`, cartelle di lavoro cancellate; dopo, controllo e nuova conversazione ripartono | ok |
| senza Claude Code: il Builder lo dice e non parte (T-18) | ok |
| contratto: 54 comandi, 39 nel core e 15 nel Builder, nessuno in più | ok |
| **P4-17** nel browser contro il core vero, con `claude` finto (6 passaggi): consenso richiesto e nessuna chiamata prima; domanda e «Non lo so, scegli tu»; token finto nella richiesta mascherato e assente da ciò che arriva a Claude; riepilogo con scelte e limiti; «Costruisci», cinque controlli passati, file leggibili; salvataggio (da approvare) ed esportazione, seconda esportazione rifiutata; il plugin compare nel catalogo come «Creato da Plutonio»; «Ferma»; impostazioni con versione, consenso ritirato e modello | ok |

`cd app && cargo test`: **158/158**. Prova nel browser: **30/30** (24 di prima + 6 del Builder). Validatore degli schemi: **111/111**. Schermate in `app/ui/e2e/screenshots/22-…27-`.

## Tappa 4.6 — prova vera sul PC (P4-18)

**Esecutore** `app/builder/examples/p4_18.rs`: solo i comandi `builder_*` dell'interfaccia, 5 richieste scritte come le scriverebbe Valerio; alla prima domanda la prima opzione, alle altre «Non lo so, scegli tu»; poi piano, conferma, costruzione con le cinque verifiche ed esportazione. **Script del PC** `execution/scripts/p4_18_windows.ps1`: lavora su una copia dei dati di Plutonio e confronta l'impronta dei file di Claude Code che elencano plugin, marketplace e impostazioni.

Eseguita il 2026-12-07 sul PC di Valerio (commit d352372, Claude Code 2.1.332, accesso `claude.ai`, modello Sonnet), lanciata da Valerio a mano dopo il suo «si» (la modalità automatica di Claude Code sul PC ha rifiutato di avviare lo script). Script: 6/6 controlli, 5,1 minuti in tutto.

| # | Richiesta | Domande | Chiamate | Tempo | Verifica | Costo stimato |
|---|---|---|---|---|---|---|
| 1 | riassunto della riunione e cose da fare | 2 | 6 | 58 s | ready | 0,138 $ |
| 2 | email ai clienti più professionali ma non fredde | 2 | 6 | 66 s | ready | 0,126 $ |
| 3 | controllo di sicurezza del codice | 2 | 6 | 86 s | **failed** (falso positivo, corretto sotto) | 0,186 $ |
| 4 | lista della spesa dalle ricette della settimana | 1 | 5 | 51 s | ready | 0,104 $ |
| 5 | spiegazione delle cartelle di un progetto | 1 | 5 | 47 s | ready | 0,089 $ |

Totale stimato 0,64 $ (stima di Claude Code: le chiamate passano dall'abbonamento). Profilo vero di Claude Code invariato: stesse impronte di `settings.json`, `installed_plugins.json`, `known_marketplaces.json` e della cache dei plugin prima e dopo. In tutti i pacchetti: `validate --strict` passato, installazione di prova nel profilo separato riuscita, verifica della Fase 3 `compatible` (solo L-01, licenza sconosciuta). Agent generato con `tools: Read, Grep, Glob`. I testi generati sono stati letti uno per uno: istruzioni chiare, in italiano, coerenti con la richiesta e con le risposte, nessun dato inventato.

**Problemi trovati e corretti** (correzioni del codice di Plutonio, provate in cloud; non nuove regole sui contenuti):

1. **Falso positivo del controllo dei dati riservati (corsa 3).** Il comando generato diceva «Non mostrare mai il contenuto di password, chiavi o token: indica solo dove sono.»: la regola dei log che maschera ogni valore dopo «token:» lo leggeva come un segreto. Ora i pacchetti usano `Masker::contains_secret`, più stretto: i modelli noti di token, i segreti registrati, e le assegnazioni solo se il valore ha la forma di un segreto (almeno 8 caratteri senza spazi, con cifre o simboli, non un segnaposto). Il mascheramento dei log resta largo com'era. Il visore dei file mostra il testo com'è, mascherato solo se contiene un segreto vero. Prove: frasi e segnaposto non segnalati, valori veri e T-14 segnalati.
2. **Limiti ripetuti nel README.** Si univano i limiti del piano e quelli che il modello riscrive con parole sue. Ora il README usa i limiti del piano, quelli confermati nel riepilogo; quelli del modello solo se il piano non ne ha.
3. **Nome tagliato a metà frase** (`…-professionali-ma`). Quando il nome supera 64 caratteri non finisce più con parole come «ma», «e», «di»: ora `plutonio-assistente-per-email-ai-clienti-professionali`.

Osservazioni senza correzione:

- Il catalogo copiato non ha componenti approvati: tutti i candidati sono stati esclusi come `not_approved` (30–40 per corsa) e i piani sono tutti `generate`. Il riuso con Claude Code vero resta provato solo con dati di prova in cloud (P4-12). Nella corsa 2 la ricerca nel catalogo non ha trovato candidati (elenco degli esclusi vuoto).
- Domande: 1 o 2 per richiesta, mai il massimo di 5.

`cd app && cargo test`: **160/160** (158 + 2 prove nuove sui problemi di P4-18).

## Tappa 4.7 — build e aggiornamento sul PC (P4-19)

Eseguita il 2026-12-07 sul PC di Valerio, dopo il suo «si» (16:36 UTC).

- **Prima build** (commit 2f190d9): app, installer e 5 avvii di prova riusciti, ma `cargo test` non si compilava su Windows. `model/tests/common.rs`, il `claude` finto del lanciatore, usava permessi Unix e non era limitato a Unix come le prove che lo usano. Corretto in cloud (commit c6a78e1), senza toccare il codice sul PC.
- **Seconda build** (`build_windows.ps1`, commit c6a78e1): `cargo test` **149/149** su Windows, Rust 1.100.1. Sono meno delle 160 di Linux perché le prove con il `claude` finto, che è uno script di shell, valgono solo su Unix. Interfaccia e app desktop compilate. Era la prima compilazione dell'app con il Builder. Installer `Plutonio_0.4.0_x64-setup.exe` di 6,3 MB, sha256 `caf9df82…cd57`. 5 avvii di prova su 5 su dati temporanei, dati veri non toccati.
- **Aggiornamento** (`execution/scripts/p4_19_windows.ps1`): lanciato da Valerio a mano, perché la modalità automatica di Claude Code sul PC rifiuta l'installazione. **11/11** controlli:
  - installazione silenziosa sopra la 0.3.0;
  - Plutonio 0.4.0 tra le app installate e finestra aperta;
  - dati passati dallo schema 3 allo schema 4, con i 91 componenti e l'unico progetto conservati;
  - registro integro, da 8 a 9 eventi;
  - backup automatico prima del passaggio, da 3 a 4 backup;
  - `claude.exe` dove il Builder lo cerca (`%USERPROFILE%\.local\bin`).

## Riepilogo della Fase 4

| Prova | Dove | Esito |
|---|---|---|
| P4-00 Claude Code come motore (tappa 4.0) | PC | 11/11 |
| P4-01…P4-17 regole, lanciatore, conversazione, piano, pacchetto, verifiche, schermate | cloud | `cargo test` 160/160, browser 30/30, schemi 111/111 |
| P4-18 prova vera con 5 richieste | PC | 5/5 pacchetti, 4 pronti e 1 bloccato per un falso positivo poi corretto; 5,1 minuti; 0,64 $ stimati nell'abbonamento; profilo di Claude Code invariato |
| P4-19 build e aggiornamento | PC | build ok, `cargo test` 149/149 su Windows, aggiornamento 11/11, dati conservati |

Limiti dichiarati:

- Il riuso di componenti del catalogo è provato con Claude Code vero solo su dati di prova (P4-12): nel catalogo di Valerio non c'è ancora nessun componente approvato.
- La prova del pacchetto è strutturale. Non dimostra che Claude usi bene le istruzioni in una conversazione vera.
- La licenza delle parti generate è `unknown`. Serve solo per pubblicare, che è fuori da questa fase.
- Le correzioni di P4-18 (controllo dei dati riservati, limiti del README, nome) sono provate in cloud. Non sono ancora state riprovate con Claude Code vero sul PC.
- La modalità automatica di Claude Code sul PC non lancia gli script che usano l'abbonamento o che installano: li lancia Valerio.
