# PLUTONIO — AI Ecosystem Manager
## Documento master di progetto · Versione 0.3 · 7 dicembre 2026

> **Stato:** specifica master di prodotto e handoff tecnico per Claude Code. La versione 0.3 consolida le decisioni emerse nella conversazione, corregge la classificazione delle componenti, amplia i requisiti funzionali e aggiunge istruzioni operative per la fase di discovery e lo sviluppo progressivo. È una base per avviare il lavoro autonomo di Claude Code, ma non autorizza deploy, acquisti, accessi esterni, installazioni rischiose o modifiche distruttive senza approvazione esplicita.
>
> **Novità v0.3:** revisione completa di coerenza e completezza; aggiunti requisiti verificabili, modello canonico più preciso, contratti degli adapter, flussi end-to-end, threat model, piano di test, istruzioni di handoff per Claude Code e registro esplicito delle decisioni. Le metriche GitHub sono trattate come dati dinamici e non come prova di qualità.

---

# 1. Visione e obiettivo

**PLUTONIO** sarà un'applicazione desktop per costruire, organizzare, verificare e orchestrare ecosistemi di strumenti e competenze per agenti AI.

Il programma dovrà permettere di raccogliere da repository GitHub, directory locali, marketplace e fonti esterne componenti quali:

- Skills e istruzioni operative.
- Agenti e sub-agenti.
- Plugin e relativi manifest.
- Server e connettori MCP.
- Hook e regole automatiche.
- Comandi e strumenti CLI.
- Workflow, procedure e pipeline.
- Framework, librerie e applicazioni utilizzabili dagli agenti.
- Regole di progetto, file di contesto e documentazione.

Plutonio non dovrà limitarsi a scaricare o installare questi elementi. Dovrà comprenderne lo scopo, normalizzarne le informazioni, identificare sovrapposizioni e incompatibilità, controllare i rischi, comporre pacchetti coerenti e coordinare l'esecuzione delle capacità approvate.

Il progetto comprende inoltre un **Second Brain ibrido**: memoria persistente e strutturata che collega progetti, componenti, documenti, decisioni, problemi, soluzioni ed esperienze verificate.

## 1.1 Decisioni già fissate

| Area | Decisione |
|---|---|
| Piattaforma | Applicazione desktop |
| Second Brain | Ibrido: documenti + ricerca semantica + knowledge graph |
| Primo ambiente AI | Claude Code |
| Estendibilità | Preparare l'architettura per altri ambienti e provider futuri |
| Metodo di progetto | BLAST come metodo operativo; A.N.T. come modello architetturale |
| Fase corrente | Ricerca, blueprint, specifiche e approvazione; non programmazione |
| Esperienza utente | Conversazionale e guidata: l'utente descrive cosa vuole ottenere, Plutonio gestisce i dettagli tecnici |
| Creazione | Plutonio deve poter selezionare componenti esistenti, comporle o crearne di nuove in autonomia controllata |
| Installazione | Plutonio deve installare, configurare, aggiornare, disattivare e rimuovere componenti supportate, con backup e rollback |

## 1.2 Direzione architetturale raccomandata

**Applicazione autonoma con integrazione profonda con Claude Code.**

Plutonio avrà interfaccia, catalogo, database, motore di analisi, Second Brain e centro di controllo propri. Claude Code sarà il primo runtime esterno con cui interagire: Plutonio potrà rilevarlo, analizzare la configurazione, preparare e validare plugin, proporre modifiche, avviare operazioni attraverso interfacce supportate e mostrare gli esiti.

Questa direzione è preferibile a un semplice pannello grafico di Claude Code, perché mantiene indipendenti i dati, il catalogo e la logica di Plutonio. È una proposta da confermare nel blueprint definitivo.

## 1.3 Principi guida

1. **Affidabilità prima della velocità.** Nessuna installazione o modifica sensibile senza controlli adeguati.
2. **Data-first.** Prima si definiscono modelli, manifest, input, output e invarianti; poi si implementano.
3. **Local-first.** Dati, memoria e catalogo devono poter funzionare localmente; la rete serve per aggiornamenti e fonti esterne, secondo autorizzazione.
4. **Provider-neutral nel modello interno.** Le capacità si descrivono in un formato canonico Plutonio; gli adapter le traducono nei formati specifici dei runtime.
5. **Least privilege.** Ogni agente, hook, MCP o workflow riceve soltanto i permessi indispensabili.
6. **Human approval.** Installazioni, attivazioni, aggiornamenti rischiosi, esecuzioni esterne e modifiche permanenti alla memoria richiedono approvazione esplicita.
7. **Provenienza e verificabilità.** Ogni informazione e componente conserva fonte, versione, hash, data, licenza e risultati dei controlli.
8. **Modularità.** Non caricare tutto il catalogo nel contesto dell'agente: selezionare solo ciò che serve al compito.
9. **Semplicità intenzionale.** Evitare componenti, agenti e automazioni ridondanti.
10. **Nessun apprendimento incontrollato.** Un errore o una correzione isolata non diventa automaticamente una regola permanente.

---

# 2. Il modello mentale: non tutte le estensioni sono uguali

Plutonio deve distinguere tra il **tipo tecnico** di un componente e il suo **ruolo funzionale**. Un repository GitHub può contenere più tipi diversi e una singola skill può avere più ruoli.

## 2.1 Tassonomia tecnica

| Tipo | Definizione | Esempi di contenuto |
|---|---|---|
| Skill | Istruzioni e procedura riutilizzabile attivata quando pertinente | `SKILL.md`, references, examples, scripts |
| Regola / Context file | Istruzione persistente applicata a progetto o ambiente | `CLAUDE.md`, `AGENTS.md`, regole IDE |
| Agent / Sub-agent | Esecutore specializzato con prompt, strumenti e limiti | file agent, frontmatter, tool allowlist |
| Plugin | Pacchetto distribuibile che raggruppa componenti | manifest, skills, agents, hooks, MCP |
| MCP server | Espone strumenti o risorse attraverso Model Context Protocol | server stdio/HTTP, tool, resources |
| Hook | Automatismo legato a un evento del runtime | PreToolUse, PostToolUse, SessionStart, ecc. |
| Command | Comando o entry point richiamabile dall'utente | slash command, CLI command |
| Workflow | Sequenza coordinata di passaggi, dipendenze e verifiche | DAG, pipeline, n8n workflow |
| Tool / CLI | Programma eseguibile usato dall'agente o da Plutonio | Playwright, FFmpeg, script, binari |
| Framework / SDK | Libreria per costruire un'applicazione o un sistema | Tauri, Remotion, Browser Use |
| Connector / Service | Collegamento a un'applicazione o servizio esterno | Figma, Hostinger API, GitHub |
| Runtime / Host | Ambiente in cui operano agenti ed estensioni | Claude Code, Codex, Gemini CLI |

**Distinzione importante:** Playwright, Whisper, Remotion, FFmpeg, Browser Use, ElevenLabs e Tauri non sono automaticamente “skills”. Sono framework, servizi o strumenti che possono essere utilizzati da una skill, da un workflow o da un plugin. Plutonio dovrà catalogare il tipo reale, non forzare tutto nella categoria plugin.

## 2.2 Tassonomia funzionale delle skill

Ogni skill deve poter avere uno o più tag tra questi:

### A. Meta-skill / Agent Harness
Cambia il modo in cui l'agente lavora: pianificazione, routing, memoria, contesto, delega, coordinamento, apprendimento, policy e gestione delle sessioni.

### B. Skill trasversale
Metodologia valida per molti progetti: TDD, debugging, code review, ricerca, specifiche, documentazione, refactoring, architettura, testing.

### C. Skill specialistica di dominio
Competenze circoscritte: UI/UX, SEO, marketing, video, audio, CAD, database, networking, sicurezza, analytics, ecc.

### D. Skill specifica di ambiente
Dipende dalle funzioni di un determinato host. Esempi: hook ed eventi Claude Code, manifest e percorsi plugin Claude, comandi e configurazioni native di un altro agente.

### E. Skill di integrazione
Serve a configurare o usare uno strumento/servizio: MCP, API, browser automation, GitHub, Figma, database, hosting.

Un repository può essere misto. Per esempio ECC contiene metodi generali di sviluppo, ma anche hook, configurazioni e memoria integrati con diversi ambienti AI. La classificazione deve arrivare al livello della singola skill o componente, quando possibile.

---

# 3. Moduli funzionali di PLUTONIO

## 3.1 Ecosystem Library — Catalogo centrale

È il registro unico di tutto ciò che Plutonio conosce.

Funzioni previste:
- Importare repository GitHub, URL di file, directory locali e archivi.
- Rilevare automaticamente la struttura e i componenti presenti.
- Leggere README, manifest, `SKILL.md`, descrizioni, dipendenze, licenze e script.
- Distinguere repository sorgente, singola skill, plugin, MCP, tool, framework e servizio.
- Salvare metadati e versioni senza perdere la provenienza originale.
- Cercare e filtrare per categoria, host compatibile, funzione, licenza, livello di rischio, popolarità, manutenzione e stato di approvazione.
- Conservare più versioni, commit SHA, checksum e storico delle modifiche.
- Segnalare repository archiviati, inattivi, con release arretrate o dipendenze vulnerabili.

Stati del catalogo:
`Unreviewed → Imported → Analyzing → Reviewed → Approved / Restricted / Rejected`.

Una componente importata non è automaticamente approvata né installabile.

## 3.2 Plugin Factory — Costruzione e composizione

Permette di creare un pacchetto da zero o comporre un plugin a partire da componenti già presenti nel catalogo.

Funzioni:
- Creazione guidata del pacchetto a partire da uno scopo dichiarato, anche quando l'utente non conosce plugin, skill, agenti, MCP o formati tecnici.
- Selezione automatica di skill, agenti, hook, MCP, comandi, regole e tool già presenti nel catalogo.
- Creazione di componenti mancanti quando non esiste una soluzione adeguata, nei limiti delle capacità e dei permessi disponibili.
- Composizione ibrida: riutilizzare componenti approvate e generare soltanto ciò che manca.
- Generazione di manifest, istruzioni, configurazioni, documentazione e test.
- Risoluzione delle dipendenze e indicazione delle capacità mancanti.
- Verifica di naming, percorsi, manifest e convenzioni dell'host di destinazione.
- Creazione di varianti del pacchetto per runtime differenti, quando supportate.
- Anteprima comprensibile del risultato, dei componenti utilizzati, dei permessi e delle modifiche previste.
- Versioning, changelog e rollback.

### 3.2.1 Conversational Builder — l'utente descrive il risultato, Plutonio costruisce

Questa è una funzione centrale del prodotto. Plutonio deve essere utilizzabile anche da una persona che non sa come si crea tecnicamente una skill o un plugin.

Esperienza prevista:
1. L'utente sceglie un obiettivo predefinito oppure scrive in linguaggio naturale cosa vorrebbe ottenere.
2. Plutonio interpreta la richiesta e identifica il risultato atteso, il contesto, l'ambiente di destinazione e gli eventuali vincoli.
3. Il sistema pone soltanto le domande davvero necessarie, una alla volta, usando un linguaggio semplice e spiegando le alternative senza presupporre conoscenze tecniche.
4. Quando possibile, Plutonio ricava autonomamente le informazioni dall'ambiente: rileva il runtime installato, la versione, le cartelle di configurazione, i componenti già presenti e le dipendenze disponibili, dopo aver ottenuto i permessi necessari.
5. Converte le risposte in una specifica strutturata: obiettivo, comportamento, trigger, input, output, strumenti, permessi, criteri di completamento e test.
6. Cerca nel catalogo componenti già esistenti e valuta se conviene riutilizzarle, combinarle o crearne di nuove.
7. Prepara un piano di realizzazione e una stima dei prerequisiti; l'utente vede una spiegazione comprensibile di cosa verrà creato e di cosa sarà in grado di fare.
8. Genera, configura e verifica automaticamente i file e i componenti necessari.
9. Installa o prepara il pacchetto nell'ambiente scelto, secondo il livello di autonomia autorizzato.
10. Esegue test ripetibili e mostra il risultato, eventuali limiti e le azioni che richiedono un intervento umano.

L'utente non deve essere costretto a scegliere nomi di file, scrivere YAML/JSON, creare manifest, conoscere i percorsi interni o decidere manualmente quali skill combinare. Questi sono compiti di Plutonio. L'interfaccia deve comunque permettere a un utente esperto di vedere e modificare i dettagli, senza renderli obbligatori per chi non è tecnico.

Le domande devono essere adattive e minimali: non un questionario lungo e fisso. Se una risposta è già disponibile nel progetto, nel Second Brain o nell'ambiente autorizzato, non va richiesta di nuovo. Se una decisione tecnica è reversibile e a basso rischio, Plutonio può scegliere una soluzione predefinita e dichiararla nel riepilogo. Deve fermarsi e chiedere approvazione quando la scelta comporta rischi, costi, accesso a dati, permessi elevati o conseguenze difficili da annullare.

### 3.2.2 Modalità di creazione

Il Builder deve riconoscere automaticamente quale modalità è più adatta:
- **Trova e installa:** esiste già una componente adatta e approvata.
- **Configura:** la componente esiste ma richiede parametri, dipendenze o collegamenti.
- **Componi:** più componenti esistenti vanno assemblate in un unico pacchetto/workflow.
- **Crea da zero:** non esistono componenti adeguate e occorre generare skill, agente, workflow o plugin.
- **Ibrida:** riutilizza le componenti migliori e genera soltanto gli elementi mancanti.

Plutonio deve preferire il riuso quando questo è affidabile, mantenuto, compatibile e sicuro. Non deve creare una nuova skill se una componente già approvata copre correttamente il bisogno.

### 3.2.3 Generazione autonoma e verifica

Per una componente generata, il sistema deve produrre almeno:
- specifica funzionale leggibile;
- manifest e struttura di file richiesti dall'host;
- contenuto della skill/agent/workflow o codice necessario;
- dipendenze e permessi minimi;
- esempi di utilizzo;
- test automatici e casi limite;
- documentazione e istruzioni di manutenzione;
- metadati di provenienza che distinguano contenuti originali, derivati e generati da Plutonio.

La generazione non equivale ad approvazione. La componente passa attraverso parser, controlli statici, test in sandbox e Compatibility Auditor prima di poter essere considerata installabile. I risultati dei test devono essere collegati alla versione precisa della componente.

Principio fondamentale: il pacchetto deve poter essere ricostruito dal modello canonico Plutonio; non deve essere una copia opaca di una directory installata.

## 3.3 Component Installer — Installazione e gestione automatizzata

Plutonio deve gestire l'intero ciclo di vita delle componenti approvate, non limitarsi a generare file da copiare manualmente.

### Funzioni richieste
- Rilevare gli ambienti supportati e le relative versioni installate.
- Individuare le directory di configurazione utente e progetto, distinguendo installazioni globali e locali.
- Installare plugin, skill, agenti, hook, comandi, MCP e tool secondo le modalità supportate dal runtime.
- Installare prerequisiti e dipendenze, quando consentito e tecnicamente sicuro.
- Configurare automaticamente percorsi, manifest, impostazioni e collegamenti necessari.
- Gestire installazione, attivazione, disattivazione, aggiornamento, downgrade e rimozione.
- Risolvere le dipendenze, segnalare conflitti e impedire installazioni parziali incoerenti.
- Conservare inventario di ciò che Plutonio ha installato, dove, da quale fonte e con quale versione.
- Verificare dopo l'installazione che i file siano presenti, i manifest validi e il runtime riconosca la componente, quando esistono controlli supportati.
- Fornire log comprensibili, diagnosi degli errori e procedura di recupero.

### Procedura standard di installazione
1. Verifica che la componente sia approvata e compatibile con runtime e versione rilevati.
2. Risolve e blocca le versioni delle dipendenze; registra commit, checksum e provenienza.
3. Calcola i file e le configurazioni da creare, modificare o rimuovere.
4. Verifica permessi, credenziali richieste, rete e prerequisiti.
5. Crea un backup o snapshot ripristinabile della configurazione interessata.
6. Prepara l'installazione in staging, senza alterare subito l'ambiente operativo.
7. Esegue scansioni e test in sandbox, quando la componente contiene codice, script, hook o processi eseguibili.
8. Applica la modifica in modo transazionale o con una sequenza compensabile.
9. Esegue verifiche post-installazione e health check.
10. Registra esito, versione, file coinvolti, permessi concessi e log.
11. In caso di errore, interrompe, ripristina lo stato precedente quando possibile e descrive chiaramente cosa è rimasto da sistemare.

### Aggiornamenti e rimozione
Gli aggiornamenti devono essere trattati come nuove installazioni sottoposte a revisione: confronto tra versioni, cambiamenti ai permessi, nuovi script/hook, nuove dipendenze, variazioni di licenza e test di regressione. Deve essere possibile mantenere una versione precedente e tornare indietro. La rimozione deve eliminare solo i file posseduti o gestiti da Plutonio, preservando modifiche manuali e dati dell'utente; in caso di dubbio deve chiedere conferma.

### Livelli di autonomia
- **Manuale:** Plutonio prepara piano e file; l'utente conferma ogni modifica.
- **Guidato:** Plutonio procede con le operazioni a basso rischio e chiede conferma per quelle sensibili.
- **Autonomo entro policy:** Plutonio installa e configura automaticamente componenti già approvate, entro percorsi, permessi e fonti autorizzate.

Anche nella modalità autonoma non sono mai silenziose le azioni che comportano privilegi amministrativi, cancellazione o sovrascrittura di dati non gestiti da Plutonio, uso di credenziali, invio di dati a terzi, installazione di software a pagamento o modifica di impostazioni di sicurezza. Per queste operazioni serve un'autorizzazione esplicita e specifica.

La prima implementazione dovrà concentrarsi sull'installazione locale delle componenti Claude Code supportate. Gli altri runtime saranno aggiunti attraverso adapter separati, ognuno responsabile delle proprie regole e verifiche.

## 3.3 Compatibility Auditor — Analisi tecnica e semantica

Analizza ogni componente singolarmente e ogni ecosistema nel suo insieme.

### Controlli tecnici
- Compatibilità con il runtime e la versione dichiarata.
- Formato e validità dei manifest.
- Dipendenze software, runtime, CLI e versioni.
- Percorsi, file richiesti, variabili d'ambiente e credenziali.
- Conflitti di versione e dipendenze circolari.
- Compatibilità del sistema operativo.
- Requisiti di rete, filesystem, processi e risorse.
- Presenza di test, documentazione e release verificabili.

### Controlli semantici
- Skill duplicate o quasi duplicate.
- Skill con trigger sovrapposti.
- Istruzioni incompatibili o contraddittorie.
- Agenti che dichiarano responsabilità sovrapposte.
- Più componenti che cercano di governare lo stesso evento.
- Workflow ridondanti o che si bloccano a vicenda.
- MCP che espongono strumenti con nomi o finalità simili.
- Conflitti tra regole globali e regole di progetto.

### Controlli di sicurezza
- Prompt injection in istruzioni, README, esempi e contenuti recuperati.
- Script di installazione, hook e comandi shell.
- Esecuzione di processi, scrittura o cancellazione di file.
- Richieste di credenziali, segreti o token.
- Comunicazioni di rete, endpoint e domini esterni.
- Modifica di configurazioni dell'host.
- Permessi MCP eccessivi.
- Dipendenze esterne e codice offuscato.
- Licenze e obblighi di distribuzione.

L'analisi di prompt injection non può garantire che un componente sia sicuro. Il risultato deve riportare evidenze, limiti e controlli eseguiti, non un semplice bollino “sicuro”.

### Esiti
- **Compatibile:** può essere inserito nel pacchetto.
- **Compatibile con condizioni:** richiede dipendenze, permessi o configurazioni aggiuntive.
- **Ridondante:** sovrappone capacità già presenti.
- **Conflittuale:** crea incompatibilità o istruzioni contraddittorie.
- **Non verificabile:** mancano informazioni o strumenti di test.
- **Bloccato:** rischio o incompatibilità non accettabile.

Ogni esito deve essere spiegabile e accompagnato da prove, versione dell'analizzatore e data.

## 3.4 Ecosystem Orchestrator — Motore di orchestrazione

Il compito dell'orchestratore è scegliere **quali capacità attivare** per un determinato obiettivo.

Pipeline proposta:

1. Riceve richiesta e contesto autorizzato.
2. Classifica il compito e individua il progetto di appartenenza.
3. Scompone il compito in sotto-attività e dipendenze.
4. Cerca nel catalogo le skill, gli agenti, gli strumenti e i workflow compatibili.
5. Confronta capacità richieste, vincoli e permessi.
6. Costruisce un grafo di esecuzione (task DAG).
7. Esegue i controlli di compatibilità e sicurezza.
8. Presenta il piano e richiede approvazione per le azioni sensibili.
9. Avvia le attività nel runtime scelto.
10. Raccoglie output, log, errori e prove.
11. Attiva verificatori indipendenti dove necessario.
12. Presenta un risultato con stato, evidenze e attività residue.
13. Propone eventuali nuove conoscenze al Second Brain, senza renderle permanenti automaticamente.

L'orchestratore non deve presumere che una skill sia adatta solo perché il suo nome contiene una parola della richiesta. Deve valutare descrizione, trigger, input, output, prerequisiti, compatibilità e permessi.

## 3.5 Control Center — Governance e supervisione

- Gestione permessi per progetto, agente, skill, hook e MCP.
- Profili di sicurezza: locale, rete consentita, rete limitata, sandbox.
- Approvazione prima di installare, aggiornare, disattivare o rimuovere componenti.
- Preview delle modifiche ai file di configurazione.
- Backup e rollback delle configurazioni.
- Log dettagliati e audit trail.
- Limiti di CPU, memoria, durata, dimensione output e numero di agenti.
- Gestione segreti e credenziali senza inserirli nei prompt o nei log.
- Separazione tra permesso di leggere, scrivere, eseguire, accedere alla rete e amministrare.

## 3.6 Second Brain — Memoria ibrida

Il Second Brain deve essere un sistema indipendente, persistente e interrogabile; non una semplice raccolta di riassunti delle chat.

### I tre livelli

**A. Archivio documentale**
- File originali, README, manuali, SOP, specifiche, decisioni, note, log selezionati e output.
- Metadati, versioni, origine, hash e collegamenti al progetto.

**B. Ricerca semantica e full-text**
- Ricerca lessicale per termini, nomi, codici e frasi esatte.
- Ricerca semantica per concetti e domande formulate diversamente.
- Filtri per progetto, data, origine, affidabilità, stato e autorizzazioni.

**C. Knowledge graph**
- Nodi: progetto, componente, skill, plugin, agente, MCP, workflow, task, decisione, SOP, documento, bug, incidente, soluzione, lezione, persona/ruolo e fonte.
- Relazioni: dipende da, sostituisce, confligge con, è utilizzato da, risolve, deriva da, approvato in, verificato da, appartiene a.
- Ogni relazione deve distinguere dati estratti dalla fonte e inferenze del sistema.

### Tipi di memoria
- Fatti e preferenze stabili, quando autorizzati.
- Memoria del progetto: obiettivi, stato, requisiti, vincoli.
- Decisioni: scelta, alternative, motivazione, data e approvatore.
- Memoria procedurale: SOP e workflow verificati.
- Memoria esperienziale: errori, cause, correzioni e test di regressione.
- Ipotesi e conoscenza non verificata, sempre marcate come tali.

### Apprendimento controllato

Un errore non diventa automaticamente una regola. Flusso suggerito:
`Evento → proposta di lezione → verifica di ripetibilità → revisione → approvazione → versione pubblicata`.

Ogni memoria deve conservare provenienza, data, confidenza, ambito, stato e livello di accesso. La memoria di un progetto non deve essere visibile automaticamente a un altro progetto: la condivisione deve essere selettiva e autorizzata.

## 3.7 AI Workspace — Interfaccia desktop

Sezioni principali proposte:

1. **Dashboard:** stato sistema, progetti attivi, componenti in attesa di analisi, aggiornamenti, ultime esecuzioni e avvisi.
2. **Library:** catalogo di skill, plugin, agenti, MCP e strumenti.
3. **Import Center:** importazione e scansione di repository e directory.
4. **Plugin Builder:** composizione e generazione di pacchetti.
5. **Compatibility Lab:** duplicati, dipendenze, conflitti, licenze e sicurezza.
6. **Orchestrator:** richiesta, piano, task graph, agenti assegnati, esecuzione e risultati.
7. **Second Brain:** documenti, ricerca, grafo, decisioni e memoria.
8. **Projects:** contesti, file, regole, permessi e componenti associati.
9. **Security Center:** permessi, credenziali, sandbox, audit e approvazioni.
10. **Integrations:** Claude Code e futuri adapter.
11. **Activity & Logs:** cronologia e tracciabilità.
12. **Settings:** percorsi, storage, backup, aggiornamenti e profili.
13. **Guided Builder:** chat/wizard per descrivere in linguaggio naturale cosa si vuole ottenere e lasciare che Plutonio selezioni, crei, testi e configuri i componenti.
14. **Installation Manager:** installazioni, aggiornamenti, dipendenze, stato, rollback e cronologia delle componenti installate.

L'interfaccia dovrà privilegiare leggibilità, gerarchia e controllo. Le operazioni critiche devono essere distinguibili dalle semplici consultazioni. Il flusso predefinito deve essere orientato all'obiettivo: l'utente racconta cosa vuole ottenere e non deve conoscere in anticipo il tipo tecnico di estensione da creare.

---

# 4. Architettura logica e tecnologia da valutare

## 4.1 Architettura a livelli

1. **Desktop Shell:** finestra, navigazione, aggiornamenti, accesso al filesystem autorizzato.
2. **Presentation Layer:** dashboard, library, editor visuali, grafi e pannelli di esecuzione.
3. **Application Core:** casi d'uso e regole di business indipendenti dal runtime.
4. **Canonical Registry:** modello unico di componenti, pacchetti, capabilities, requisiti e permessi.
5. **Adapters:** traduzione verso Claude Code e futuri ambienti AI.
6. **Analyzers:** parsing, compatibilità, sicurezza, licenze, duplicati e qualità.
7. **Orchestration Engine:** pianificazione, dependency graph, routing e stato delle run.
8. **Knowledge Services:** archivio documentale, full-text, semantica e grafo.
9. **Execution/Sandbox Layer:** processi isolati, test, hook di verifica e limiti.
10. **Persistence Layer:** database, file store, indice e backup.

## 4.2 Stack tecnologico candidato

La scelta va verificata con un proof of concept prima di essere vincolante.

| Area | Candidato | Motivazione / riserva |
|---|---|---|
| Desktop shell | Tauri 2 | Rust backend e frontend web; interessante per app desktop native e permessi granulari. Verificare maturità dei plugin necessari e integrazione processi esterni. |
| UI | React + TypeScript | Ecosistema ampio, componenti e tooling; compatibile con competenze e skill frontend diffuse. |
| Backend locale | Rust tramite Tauri | Core tipizzato, accesso controllato al sistema e process management. |
| Database primario | SQLite | Local-first, semplice backup e distribuzione; valutare locking, migrazioni e concorrenza. |
| Full-text | SQLite FTS5 | Ricerca locale testuale, filtri e ranking. |
| Knowledge graph | Tabelle relazionali di nodi/archi inizialmente | Evita un database separato prematuro; valutare DB a grafo dedicato soltanto se emergono esigenze reali. |
| Ricerca vettoriale | Estensione locale compatibile con SQLite o servizio locale separato | Da scegliere dopo test su dimensione, qualità, modelli embedding e portabilità. |
| Ingestion | Parser modulari e worker isolati | Non eseguire script di repository durante l'importazione. |
| Test UI | Playwright | Test end-to-end del frontend e delle interazioni. |

**Alternativa da valutare:** Electron. Può essere preferibile qualora l'ecosistema Node.js o alcuni moduli desktop richiedano integrazioni non agevoli in Tauri. La scelta finale deve basarsi su un confronto sperimentale, non soltanto sulle stelle GitHub.

## 4.3 Modello canonico Plutonio

Ogni componente importato dovrebbe essere rappresentato da un record normalizzato con almeno:

- `id`, `name`, `slug`, `component_type`, `functional_roles`.
- `description`, `purpose`, `triggers`, `inputs`, `outputs`.
- `source_url`, `source_type`, `repository_owner`, `repository_name`.
- `version`, `commit_sha`, `checksum`, `imported_at`, `last_checked_at`.
- `license`, `license_evidence`, `maintainer`, `last_release`, `activity_metrics`.
- `supported_hosts`, `supported_os`, `runtime_requirements`.
- `dependencies`, `capabilities`, `permissions`, `network_domains`.
- `file_inventory`, `scripts`, `hooks`, `mcp_endpoints`.
- `risk_findings`, `compatibility_findings`, `semantic_relations`.
- `approval_status`, `trust_level`, `review_notes`.

I campi non disponibili devono essere `unknown`/vuoti, non indovinati. Il modello canonico deve poter rappresentare campi specifici di un host senza costringere tutti gli host ad avere le stesse funzioni.

## 4.4 Adapter Claude Code

Il primo adapter dovrà essere progettato sulla documentazione e sui formati reali disponibili, mantenendo separata la logica interna.

Elementi da rilevare e gestire, secondo supporto e versione:
- Skills e relativi `SKILL.md`.
- Plugin e `.claude-plugin/plugin.json`.
- Agenti specializzati.
- Hook e relativi eventi/configurazioni.
- Comandi e skill invocabili.
- Configurazione MCP, incluso `.mcp.json`.
- Configurazioni di progetto e utente, incluse impostazioni `.claude`.
- Marketplace e fonti di distribuzione supportate.

L'implementazione dovrà tenere conto del fatto che il sistema di plugin e distribuzione di Claude Code evolve. Non si dovrà assumere che un singolo formato di marketplace sia l'unica fonte valida per sempre. Le modifiche alle configurazioni esistenti saranno mostrate in anteprima e potranno essere ripristinate.

L'adapter dovrà esporre operazioni standardizzate al Component Installer: rilevamento installazione/versione, verifica dei percorsi, installazione e rimozione di plugin, gestione delle skill e configurazioni supportate, aggiornamento, validazione, health check e rollback. Non dovrà presumere che tutti i tipi di componente si installino nello stesso modo: ogni operazione deve rispettare il meccanismo ufficiale o documentato della versione rilevata. Se un'operazione non è supportata in modo affidabile, Plutonio deve dichiararlo e proporre un'alternativa guidata, senza simulare un successo.

## 4.5 Futuri adapter

Dopo il primo adapter Claude Code, valutare Codex, Gemini CLI, Cursor, OpenCode, Antigravity e altri host sulla base delle capacità realmente disponibili. Il catalogo comune resta indipendente; ciascun adapter dichiara quali tipi e funzioni può importare, esportare, installare, attivare o osservare.

---

# 5. Skill e progetti open source da studiare

Le stelle sono snapshot approssimative raccolte tra il 5 e il 7 dicembre 2026 tramite tracker che dichiarano di usare i dati GitHub. I numeri non sono in tempo reale, possono differire tra snapshot e non sono punteggi di affidabilità. Prima di ogni importazione Plutonio deve acquisire il conteggio corrente tramite GitHub API, salvarne timestamp e fonte e non usare mai le stelle come criterio di approvazione o sicurezza. Per i repository senza snapshot affidabile, il dato resta “da rilevare”.

## 5.1 Priorità alta per la costruzione di Plutonio

| Repository | Stelle circa | Classe | Cosa studiare / utilizzare |
|---|---:|---|---|
| [mattpocock/skills](https://github.com/mattpocock/skills) | ~340k (5 dic) | Trasversale / engineering | `grill-with-docs`, `to-spec`, `to-tickets`, task graph, implementazione da specifica, wayfinder e retrospettive. |
| [obra/superpowers](https://github.com/obra/superpowers) | ~333k (5 dic) | Meta / trasversale | Brainstorming prima del codice, piani, TDD, debugging sistematico, review, sub-agent e verifica prima di dichiarare completato. |
| [affaan-m/ECC](https://github.com/affaan-m/ECC) | ~318k (7 dic) | Meta / harness | Memoria persistente, hook, agenti, verifica, sicurezza, gestione contesto, continuous learning e AgentShield. Studiare selettivamente, non installare in blocco. |
| [DietrichGebert/ponytail](https://github.com/DietrichGebert/ponytail) | ~205k (5 dic) | Meta / principi di engineering | YAGNI, riduzione delle implementazioni superflue e approccio da senior engineer. |
| [Graphify-Labs/graphify](https://github.com/Graphify-Labs/graphify) | ~158k (6 dic) | Knowledge tooling / cross-agent | Parsing deterministico della codebase e documenti, knowledge graph, relazioni esplicite e query sul grafo. Non sostituisce tutto il Second Brain. |
| [garrytan/gstack](https://github.com/garrytan/gstack) | ~143k (5 dic) | Trasversale / coding quality | Review, QA, guardie per comandi distruttivi, pianificazione e prove di verifica. |
| [addyosmani/agent-skills](https://github.com/addyosmani/agent-skills) | ~123k (5 dic) | Trasversale / engineering | Ciclo definizione → pianificazione → build → test → review → ship; qualità, accessibilità e performance. |
| [anthropics/claude-plugins-official](https://github.com/anthropics/claude-plugins-official) | 49k | Claude-specific | Marketplace ufficiale e plugin Anthropic; riferimento per il primo adapter e i cambiamenti del sistema di distribuzione. |
| [vercel-labs/skills](https://github.com/vercel-labs/skills) | 42.6k | Tooling cross-agent | CLI per scoprire e installare skill in diversi host, mapping dei percorsi, lockfile e verifica hash. Da studiare come riferimento per import/export, senza affidargli i controlli di sicurezza di Plutonio. |
| [anthropics/claude-plugins-official — plugin-dev](https://github.com/anthropics/claude-plugins-official/tree/main/plugins/plugin-dev) | incluso nel repo | Claude-specific | Toolkit ufficiale per progettare plugin, skill, agenti, hook, comandi, MCP, manifest, test e validazione. Priorità massima per l'adapter Claude. |

## 5.2 UI/UX e design dell'app desktop

| Repository | Stelle circa | Ruolo previsto |
|---|---:|---|
| [UI UX Pro Max](https://github.com/nextlevelbuilder/ui-ux-pro-max-skill) | ~159k (5 dic) | Libreria di pattern, design intelligence e generazione di design system. |
| [Taste Skill](https://github.com/Leonxlnx/taste-skill) | 127k | Direzione artistica, riferimenti visivi, coerenza e verifica nel browser. |
| [Impeccable](https://github.com/pbakaus/impeccable) | 123k | Linguaggio di design, critica e audit della qualità visuale. |
| [Emil Kowalski Skills](https://github.com/emilkowalski/skills) | da ricontrollare | Animazioni, micro-interazioni, design e review frontend. |
| [Anthropic Canvas Design](https://github.com/anthropics/skills/tree/main/skills/canvas-design) | incluso nel repo | Da valutare per produzione di materiali visuali e diagrammi. |

Non attivare tutte le skill UI contemporaneamente. Proposta: UI UX Pro Max come base di riferimento; Taste per la direzione artistica; Impeccable come revisore visuale separato.

## 5.3 Sicurezza, QA e verifica

| Repository / risorsa | Classe | Applicazione a Plutonio |
|---|---|---|
| [Cloudflare Security Audit Skill](https://github.com/cloudflare/security-audit-skill) | Skill specialistica di sicurezza | Ispirazione per auditing multi-fase, coverage ledger e validatore indipendente. Richiede sandbox OS-enforced, rete disabilitata sul target, ambiente sanitizzato e limiti di risorse. |
| [howardhsieh/agent-security-skills](https://github.com/howardhsieh/agent-security-skills) (3 stelle al controllo) | Skill pack + hook di sicurezza | Audit supply-chain, configurazioni, permessi, MCP, threat model, guardie runtime e workflow di incident response. Poche stelle e repository recente: va valutato per utilità tecnica, non approvato sulla popolarità. |
| ECC / AgentShield | Harness + security tooling | Scanner e pattern per configurazioni, hook, MCP, permessi e segreti. |
| gstack `/review`, `/qa`, `/careful` | Skill di qualità | Review e collaudo con evidenze, protezione contro comandi pericolosi. |
| Anthropic `security-guidance` | Skill/plugin host-specific | Suggerimenti di sicurezza durante modifiche al codice. |
| Playwright | Framework di test, non skill | Test UI end-to-end e verifiche ripetibili. |

Non eseguire codice importato in una semplice directory temporanea e considerarlo isolato: la sandbox deve imporre realmente limiti di filesystem, processi, rete e risorse.

## 5.4 Documenti, database e automazione

- **[Anthropic document-skills](https://github.com/anthropics/skills):** esempi per elaborazione di PDF, DOCX, PPTX e XLSX; la raccolta contiene esempi avanzati, ma alcune versioni pubbliche sono snapshot e non vanno considerate automaticamente mantenute.
- **[Supabase Agent Skills](https://github.com/supabase/agent-skills):** skill per database, schema, query, migrazioni, sicurezza e prodotti Supabase/Postgres; utile come riferimento di dominio, non come motivo per scegliere Supabase al posto dello storage locale.
- **[n8n Skills](https://github.com/n8n-io/skills):** skill per costruire e mantenere workflow di automazione usando il relativo MCP, con guide e casi d'uso.

## 5.5 Second Brain e gestione della conoscenza

- **Graphify:** ottimo riferimento per estrarre relazioni da codice, documentazione e schemi. Il suo approccio dichiara parsing AST locale e deterministico per il codice, con passaggi semantici opzionali per altri file. Non è un Second Brain universale già pronto.
- **ECC Memory Vault:** riferimento per memoria locale, handoff e contesto persistente tra ambienti; studiare separatamente le parti host-specific.
- **Matt Pocock `grill-with-docs` e `improve-codebase-architecture`:** utili per costruire glossari, ADR, domain model e mappe delle codebase.
- **MiroFish:** da studiare solo come ispirazione per simulazioni multi-agente e scenari. La licenza AGPL-3.0 impone una verifica legale prima di incorporare o distribuire codice.

## 5.6 Skill di dominio da includere nel catalogo iniziale

| Dominio | Repository / strumento | Stelle circa | Uso previsto |
|---|---|---:|---|
| Marketing, SEO, CRO | [coreyhaines31/marketingskills](https://github.com/coreyhaines31/marketingskills) | 64.8k | Skill collegate tra loro: SEO, copywriting, analytics, funnel, CRO, ads e content. |
| Database / backend | [supabase/agent-skills](https://github.com/supabase/agent-skills) | 3.2k | Schema, query, migrazioni, sicurezza e ottimizzazione PostgreSQL. Anche se Plutonio parte con SQLite, è un riferimento per la categoria database e per eventuali integrazioni future. |
| Automazione | [n8n-io/skills](https://github.com/n8n-io/skills) | 654 | Progettazione, modifica e debug di workflow n8n tramite MCP, con esempi e riferimenti caricati su richiesta. |
| Strategia prezzi | [pm-claude-skills pricing-strategy](https://github.com/mohitagw15856/pm-claude-skills/tree/main/skills/pricing-strategy) | da ricontrollare | Skill specialistica, da verificare. |
| Video programmatico | [Remotion](https://github.com/remotion-dev/remotion) | 78k | Framework per generare video con React; non è una skill in sé. |
| Trascrizione audio | [OpenAI Whisper](https://github.com/openai/whisper) | da ricontrollare | Motore/modello di trascrizione, da catalogare come tool/modello. |
| Video editing e pipeline | FFmpeg / [ffmpeg-skill](https://github.com/kajisho5/ffmpeg-skill) | da ricontrollare | Tool e skill che lo guidano. |
| Rimozione sfondo video | [RobustVideoMatting](https://github.com/PeterL1n/RobustVideoMatting) | da ricontrollare | Modello/codice specialistico, non plugin generico. |
| Analisi video | [Video Lens](https://github.com/kar2phi/video-lens) | da ricontrollare | Skill di sintesi, timestamp e analisi. |
| Browser automation | [Browser Use](https://github.com/browser-use/browser-use) | 120.5k | Framework/agent per browser, da testare e limitare. |
| Video/animazione AI | [HyperFrames](https://github.com/heygen-com/hyperframes) | da ricontrollare | Framework per video basati su HTML/CSS/JS e rendering. |
| Voce e sintesi | [ElevenLabs](https://elevenlabs.io/) | n/a | Servizio esterno; connettore/API e credenziali da gestire. |
| Trascrizione vocale | [Wispr Flow](https://wisprflow.ai/) | n/a | Servizio/app, non skill. |
| Design isometrico | [Anatomy](https://github.com/wheresryan22/anatomy) | da ricontrollare | Skill specialistica per illustrazioni di macchine/sistemi. |

Queste categorie servono a dimostrare che la libreria deve essere ampia e composabile. Non significa che ogni componente debba essere installato nella prima versione di Plutonio. Dove non è indicato un numero di stelle, il dato non è stato verificato in questa ricognizione e andrà acquisito durante la fase 0.

## 5.7 Elementi dell'elenco iniziale dell'utente da mantenere in valutazione

- Design/UI: `emilkowalski/skills`, `pbakaus/impeccable`, `leonxlnx/taste-skill`, `nextlevelbuilder/ui-ux-pro-max-skill`, Anthropic `canvas-design`, `wheresryan22/anatomy`.
- Engineering e agenti: `mattpocock/skills`, `DietrichGebert/ponytail`, `affaan-m/ECC`, `nutlope/hallmark`, `Graphify-Labs/graphify`, `rtk-ai/rtk`, `msitarzewski/agency-agents`, `666ghj/MiroFish`.
- Sicurezza: `cloudflare/security-audit-skill`, `howardhsieh/agent-security-skills`.
- Video/audio: `openai/whisper`, `remotion-dev/remotion`, `PeterL1n/RobustVideoMatting`, `kajisho5/ffmpeg-skill`, `kar2phi/video-lens`, `browser-use/video-use`, `heygen-com/hyperframes`, ElevenLabs, Wispr Flow.
- Marketing: `coreyhaines31/marketingskills`, `mohitagw15856/pm-claude-skills`.
- Integrazioni da chiarire o verificare: SIGMA MCP (possibile Figma MCP, ma non va dato per scontato), Playwright, Hostinger, Google Antigravity.

---

# 6. Come costruire la libreria: importazione, classificazione e punteggio

## 6.1 Scheda di valutazione

Ogni repository o componente sarà valutato su assi distinti:

1. Popolarità: stelle, fork, crescita recente.
2. Manutenzione: commit, release, risposta agli issue, bus factor.
3. Qualità: test, documentazione, esempi, struttura.
4. Compatibilità: host, OS, versione e dipendenze.
5. Sicurezza: script, hook, rete, permessi e segreti.
6. Licenza: compatibilità con uso personale, commerciale e redistribuzione.
7. Utilità: rilevanza per il progetto e casi d'uso coperti.
8. Sovrapposizione: ridondanza con componenti già presenti.

Non comprimere tutto in un numero unico non spiegabile. Mostrare indicatori separati e un giudizio motivato.

## 6.2 Workflow di importazione

1. L'utente inserisce URL o seleziona un percorso.
2. Plutonio scarica o copia i file senza eseguire script.
3. Il parser costruisce l'inventario dei file.
4. Rileva manifest, skill, agenti, MCP, hook, workflow e tool.
5. Estrae metadati, licenze, dipendenze e capacità dichiarate.
6. Analizza descrizioni e istruzioni per classificazione funzionale.
7. Esegue scanner statici e controlli di provenienza.
8. Confronta con il catalogo per duplicati e sovrapposizioni.
9. Produce scheda, report rischi e compatibilità.
10. L'utente approva o rifiuta l'importazione come componente utilizzabile.

L'importazione e la scansione statica non devono lanciare `install.sh`, `postinstall`, hook o binari del repository.

## 6.3 Versioni e aggiornamenti

Ogni elemento deve essere fissato a un commit o versione precisa. Gli aggiornamenti devono mostrare:
- file aggiunti/rimossi/modificati;
- cambiamenti a skill, agenti, tool, hook e permessi;
- cambiamenti alle dipendenze;
- variazioni licenza;
- nuove chiamate di rete o esecuzioni;
- impatto sui pacchetti che dipendono da esso.

Nessun aggiornamento automatico invisibile per componenti che eseguono codice o modificano il comportamento dell'agente.

---

# 7. Modello di orchestrazione e policy

## 7.1 Capability-based routing

Le skill e i tool non devono essere selezionati esclusivamente attraverso parole chiave. Ogni componente espone un profilo:

- capacità offerte;
- capacità richieste;
- input accettati;
- output prodotti;
- trigger e condizioni d'uso;
- runtime compatibili;
- dipendenze;
- permessi;
- costi/risorse stimati quando disponibili;
- affidabilità e verifiche.

Il router cerca una composizione minima che soddisfi il compito, preferendo componenti approvati, compatibili e non ridondanti.

## 7.2 Task graph

Il piano viene rappresentato come grafo orientato aciclico quando le dipendenze lo consentono. Ogni task ha:
- obiettivo e criterio di completamento;
- input e output attesi;
- agente o tool assegnato;
- prerequisiti;
- permessi richiesti;
- stato e tentativi;
- prove di verifica.

Le attività indipendenti possono essere eseguite in parallelo, ma con limiti espliciti. Le attività che modificano lo stesso file o la stessa risorsa devono essere serializzate o coordinate tramite lock.

## 7.3 Human-in-the-loop

Richiedono approvazione esplicita almeno:
- installazione/attivazione di plugin non ancora approvati;
- esecuzione di hook o script;
- accesso alla rete da parte di codice importato;
- modifica di file esterni al workspace autorizzato;
- cancellazioni, deploy, publish o invio di dati;
- uso di credenziali e account esterni;
- scrittura di nuove regole permanenti nel Second Brain.

---

## 7.4 Autonomia orientata all'utente

Il prodotto deve nascondere la complessità tecnica senza nascondere rischi e conseguenze. L'utente comunica l'obiettivo; Plutonio si assume la responsabilità operativa di analizzare, scegliere, costruire, installare e verificare entro policy autorizzate.

Esempio di interazione prevista:
- Utente: «Mi serve una skill che analizzi un progetto software, individui problemi e prepari una lista di miglioramenti.»
- Plutonio: identifica il contesto e controlla se esistono componenti compatibili già installate.
- Plutonio: chiede soltanto le informazioni mancanti, ad esempio se deve limitarsi all'analisi o può anche modificare i file.
- Plutonio: prepara la specifica, seleziona o crea i componenti, definisce i test e mostra in modo comprensibile cosa farà.
- Plutonio: installa e verifica secondo il profilo di autonomia impostato.
- Plutonio: comunica cosa è stato creato, dove è stato installato, come si usa e quali limiti restano.

Ogni richiesta deve poter essere annullata prima dell'applicazione delle modifiche. Il risultato deve includere un riepilogo “cosa ho fatto / cosa ho installato / cosa può fare / quali permessi usa / come rimuoverlo”.

### Profili di autonomia consigliati
- **Assistito:** domande e piano prima di ogni modifica; adatto alla fase iniziale.
- **Bilanciato (predefinito consigliato):** decisioni tecniche reversibili prese da Plutonio; approvazione per installazioni esterne, permessi elevati, credenziali, costi e modifiche distruttive.
- **Autonomo controllato:** esecuzione automatica delle operazioni già autorizzate e a basso rischio, con log e possibilità di rollback.

Le impostazioni devono poter essere definite globalmente e sovrascritte per singolo progetto o runtime. La scelta di un profilo non deve mai superare le policy di sicurezza più restrittive.

# 8. Sicurezza, privacy e gestione dei rischi

## 8.1 Principio zero-trust per plugin e skill

Una skill contiene testo, ma può indurre l'agente a eseguire comandi o rivelare dati. Un plugin può inoltre includere script, hook e server esterni. Il fatto che sia popolare o provenga da un marketplace non lo rende automaticamente sicuro.

## 8.2 Staging e sandbox

- Area di staging separata dal profilo reale dell'utente.
- Niente segreti o token nell'ambiente di test.
- Rete disabilitata per impostazione predefinita durante l'esecuzione di codice importato.
- Allowlist esplicita quando la rete è necessaria.
- Filesystem limitato a directory temporanee assegnate.
- Limiti CPU, RAM, durata, dimensione file e processi.
- Separazione dei processi di analisi da quelli che eseguono il target.
- Validazione indipendente dei finding di sicurezza.

Se il sistema operativo non garantisce isolamento sufficiente, Plutonio deve evitare l'esecuzione e mantenere il componente nello stato “non verificato”.

## 8.3 Gestione delle credenziali

- Archivio sicuro del sistema operativo quando possibile.
- Nessun token in `CLAUDE.md`, `SKILL.md`, file del progetto o log.
- Mascheramento dei valori nei report.
- Permessi dedicati per ogni connector e progetto.
- Revoca e rotazione documentate.

## 8.4 Licenze e provenienza

Il catalogo deve registrare la licenza per repository e, quando necessario, per singoli file o dipendenze. Non presumere che tutto un repository abbia una licenza uniforme. Prima di incorporare codice o distribuire pacchetti, effettuare una revisione delle licenze, con particolare attenzione a licenze copyleft come AGPL.

---

# 9. BLAST e A.N.T. come metodologia di sviluppo

BLAST diventa il metodo operativo per sviluppare Plutonio; A.N.T. descrive come strutturare le procedure e le capacità.

## 9.1 BLAST

- **Blueprint:** obiettivo, integrazioni, fonte della verità, output e regole comportamentali. Chiarire un punto alla volta quando il requisito non è sufficientemente definito.
- **Link:** verificare integrazioni, API, CLI e credenziali con probe minimi. Un'integrazione opzionale non disponibile blocca soltanto quella specifica funzione.
- **Architect:** definire SOP, modello dati, componenti e flussi prima dell'implementazione.
- **Stylize:** UI/UX, accessibilità, coerenza visiva, test visuali e rifinitura.
- **Trigger:** distribuzione, aggiornamenti, scheduler, webhook o listener solo dopo approvazione.

## 9.2 A.N.T.

- **Architecture:** SOP e procedure complete, con input, output, passaggi, errori e casi limite.
- **Navigation:** routing verso procedure, skill, agenti e strumenti corretti.
- **Tools:** script piccoli, deterministici, atomici e testabili; credenziali fuori dal codice; file temporanei in `/.tmp/`.

## 9.3 Struttura documentale proposta

```text
PLUTONIO/
├── CLAUDE.md                 # Costituzione del progetto e invarianti
├── README.md
├── /memory/
│   ├── task_plan.md
│   ├── findings.md
│   ├── progress.md
│   └── decisions.md
├── /architecture/
│   ├── product-vision.md
│   ├── system-overview.md
│   ├── canonical-data-model.md
│   ├── security-model.md
│   ├── adapters/
│   └── adr/
├── /specs/
│   ├── requirements/
│   ├── user-stories/
│   └── acceptance-criteria/
├── /execution/
│   ├── procedures/
│   ├── scripts/
│   └── validation/
├── /tests/
├── /docs/
└── /.tmp/                    # File intermedi e temporanei esclusi da Git
```

Il file `CLAUDE.md` deve riportare scopo, invarianti, limiti di sicurezza, convenzioni, comandi verificati, mappa documentale e fasi approvate. Le specifiche di dettaglio devono stare in documenti dedicati.

---

# 10. Roadmap di progetto proposta

## Fase 0 — Discovery e ricerca
- Analisi approfondita dei repository candidati.
- Ricognizione della documentazione ufficiale Claude Code e dei formati plugin.
- Prova di importazione di 3–5 componenti molto diversi.
- Audit licenze e sicurezza.
- Confronto Tauri/Electron e storage.
- Approvazione delle specifiche.

**Uscita:** matrice repository, decisioni architetturali (ADR), modello canonico e requisiti MVP approvati.

## Fase 1 — Fondamenta desktop
- Shell desktop e navigazione.
- Database locale e migrazioni.
- Gestione progetti e configurazioni.
- Catalogo base e ricerca.
- Backup e log.

**Uscita:** app desktop che avvia, salva e ricerca elementi del catalogo, senza ancora eseguire plugin esterni.

## Fase 2 — Import Center e parser
- Import Git, directory e archivi.
- Parser di skill, agenti, plugin e MCP.
- Inventario dei file e metadati.
- Versioni e provenance.
- Importazione read-only.

**Uscita:** repository trasformati in componenti catalogati e consultabili.

## Fase 3 — Compatibility Auditor
- Controlli formali e dipendenze.
- Similarità semantica e duplicati.
- Licenze e security scan statico.
- Report motivati.
- Sandbox e test di esecuzione limitati.

**Uscita:** componenti con stato e motivazioni di approvazione/restrizione/rifiuto.

## Fase 4 — Conversational Builder, Plugin Factory e adapter Claude Code
- Flusso conversazionale a domande minime e adattive.
- Traduzione della richiesta in specifica strutturata.
- Selezione tra riuso, configurazione, composizione, generazione da zero e soluzione ibrida.
- Manifest canonico e generazione dei componenti.
- Test e validazione in sandbox.
- Preview leggibile del risultato, dei permessi e delle modifiche.

**Uscita:** l'utente descrive un bisogno in linguaggio naturale e Plutonio genera un componente o plugin Claude Code verificato, senza richiedere interventi tecnici manuali.

## Fase 5 — Component Installer, Orchestrator e Control Center
- Rilevamento runtime e versioni.
- Installazione/aggiornamento/disattivazione/rimozione delle componenti supportate.
- Risoluzione dipendenze, staging, backup, health check e rollback.
- Task planner e task graph.
- Capability routing.
- Avvio sessioni/operazioni supportate del runtime Claude.
- Profili di autonomia, permessi e approvazioni.
- Logging, verifica e report.

**Uscita:** un compito può essere scomposto, assegnato a componenti approvati e verificato.

## Fase 6 — Second Brain ibrido
- Archivio documentale.
- FTS e ricerca semantica.
- Knowledge graph.
- Decisioni, SOP, incidenti e lessons.
- Memoria con approvazione e isolamento dei progetti.

**Uscita:** conoscenza durevole e collegata, con provenienza e controlli d'accesso.

## Fase 7 — Ecosistema ampliato
- Nuovi adapter AI.
- Marketplace e fonti aggiuntive.
- Workflow più avanzati e agenti paralleli.
- Cataloghi specializzati per design, video, marketing, ricerca, automazione e altri domini.

**Uscita:** sistema multi-runtime, ma con qualità e controlli equivalenti a quelli dell'adapter iniziale.

---

# 11. MVP: cosa deve esserci nella prima versione utile

L'MVP non deve cercare di realizzare subito tutto il sistema ideale. Deve dimostrare il ciclo fondamentale:

**Importare → comprendere → classificare → controllare → comporre → esportare/integrare → verificare.**

Funzioni minime:
1. App desktop locale.
2. Catalogo di repository e componenti.
3. Import da GitHub e cartelle locali.
4. Parsing di skill, agenti, plugin e MCP.
5. Classificazione host-specific / cross-agent / specialistica.
6. Scheda con fonte, versione, licenza, dipendenze e permessi.
7. Duplicati e incompatibilità di base.
8. Guided Builder conversazionale: l'utente descrive il risultato, risponde alle sole domande necessarie e Plutonio prepara autonomamente il pacchetto.
9. Plugin Builder con modalità riuso / composizione / generazione da zero / ibrida.
10. Installazione automatizzata delle componenti Claude Code supportate, con rilevamento percorsi e versioni.
11. Anteprima comprensibile e approvazione per operazioni sensibili.
12. Backup, health check, storico, audit log e rollback.
13. Database locale, ricerca documentale/full-text e fondazioni dati per il Second Brain (schema di nodi/relazioni e provenienza; ricerca semantica avanzata nella fase dedicata).

Da rinviare dopo l'MVP: orchestrazione complessa multi-agente, apprendimento automatico delle skill, marketplace pubblico, multi-provider completo, automazioni remote e Second Brain con tutte le funzioni avanzate. Il modello dati del Second Brain va comunque previsto fin dall'inizio.

---

# 12. Criteri di accettazione di alto livello

Plutonio sarà considerato pronto per una prima release quando:

- Importa un repository senza eseguire il suo codice.
- Distingue correttamente skill, plugin, agenti, hook, MCP, tool e framework nei casi di test previsti.
- Registra fonte, commit/versione e licenza o dichiara esplicitamente che sono sconosciuti.
- Segnala componenti duplicati o sovrapposti con motivazioni leggibili.
- Blocca l'installazione di componenti non approvati o con rischi bloccanti.
- Genera un plugin Claude Code valido per lo schema supportato testato a partire da una richiesta formulata in linguaggio naturale.
- Pone solo domande necessarie, senza obbligare l'utente a conoscere manifest, percorsi, formati o dipendenze.
- Sa decidere quando riutilizzare componenti esistenti e quando crearne di nuove, motivando la scelta.
- Installa e configura automaticamente le componenti approvate e supportate nell'ambiente corretto.
- Mostra tutte le modifiche, i permessi e gli effetti previsti prima delle operazioni sensibili.
- Verifica l'installazione e può ripristinare la configurazione precedente.
- Mantiene la memoria di progetto separata e tracciabile.
- Ogni azione critica ha un log e un esito verificabile.
- Gli errori e le proposte di miglioramento non aggiornano automaticamente regole permanenti.

---

# 13. Registro delle decisioni aperte

| ID | Decisione | Proposta attuale | Stato |
|---|---|---|---|
| D-001 | Desktop: app autonoma o semplice pannello del runtime? | App autonoma con integrazione profonda Claude Code | Da confermare |
| D-002 | Sistema operativo iniziale | Windows come primo target plausibile; mantenere architettura portabile | Da confermare |
| D-003 | Framework desktop | Tauri 2 da confrontare con Electron mediante prototipo | Da verificare |
| D-004 | Storage del Second Brain | SQLite + FTS, graph relazionale, layer vettoriale separabile | Proposta |
| D-005 | Figma MCP | “SIGMA MCP” potrebbe indicare Figma, ma serve conferma | Aperto |
| D-006 | Hostinger | Verificare API e integrazione reale; non presumere un MCP ufficiale | Aperto |
| D-007 | Second provider dopo Claude Code | Definire in base a domanda e capacità degli adapter | Rimandato |
| D-008 | Sandbox | Identificare soluzione OS-enforced adatta a Windows e testare i limiti | Bloccante prima dell'esecuzione di codice non fidato |
| D-009 | Modalità di creazione | Guided Builder conversazionale: domande minime e creazione autonoma | Requisito confermato dall'utente |
| D-010 | Installazione automatica | Component Installer per plugin, skill, agenti, MCP e altri tipi supportati; prima integrazione Claude Code | Requisito confermato dall'utente |
| D-011 | Profilo autonomia predefinito | Bilanciato: autonomia per azioni reversibili e a basso rischio, approvazione per azioni sensibili | Proposta da confermare |

---

# 14. Fonti e riferimenti consultati

## Repository di metodo e sviluppo
- https://github.com/mattpocock/skills
- https://github.com/obra/superpowers
- https://github.com/affaan-m/ECC
- https://github.com/DietrichGebert/ponytail
- https://github.com/garrytan/gstack
- https://github.com/addyosmani/agent-skills
- https://github.com/vercel-labs/skills

## Claude Code e sviluppo plugin
- https://github.com/anthropics/skills
- https://github.com/anthropics/claude-code
- https://github.com/anthropics/claude-plugins-official
- https://github.com/anthropics/claude-plugins-official/tree/main/plugins/plugin-dev
- https://github.com/vercel-labs/skills

## Knowledge graph e memoria
- https://github.com/Graphify-Labs/graphify
- https://github.com/666ghj/MiroFish

## UI/UX
- https://github.com/nextlevelbuilder/ui-ux-pro-max-skill
- https://github.com/Leonxlnx/taste-skill
- https://github.com/pbakaus/impeccable
- https://github.com/emilkowalski/skills

## Sicurezza e test
- https://github.com/cloudflare/security-audit-skill
- https://github.com/howardhsieh/agent-security-skills
- https://github.com/microsoft/playwright
- https://github.com/browser-use/browser-use

## Domini specialistici
- https://github.com/coreyhaines31/marketingskills
- https://github.com/supabase/agent-skills
- https://github.com/n8n-io/skills
- https://github.com/remotion-dev/remotion
- https://github.com/openai/whisper
- https://github.com/heygen-com/hyperframes
- https://github.com/kajisho5/ffmpeg-skill
- https://github.com/kar2phi/video-lens

## Documentazione tecnica
- https://v2.tauri.app/
- https://code.claude.com/docs/en/plugins
- https://docs.anthropic.com/

---

# 15. Registro aggiornamenti del documento

## Versione 0.2 — 7 dicembre 2026
- Aggiunto il Guided Builder conversazionale: l'utente descrive l'obiettivo e Plutonio pone solo le domande indispensabili.
- Aggiunta la generazione autonoma di skill, agenti, workflow e plugin, con riuso preferenziale delle componenti esistenti.
- Aggiunto il Component Installer per installazione, configurazione, aggiornamento, disattivazione, rimozione e rollback.
- Aggiunti staging, backup, verifica post-installazione, profili di autonomia e approvazioni per operazioni sensibili.
- Aggiornati architettura desktop, adapter Claude Code, MVP, roadmap e criteri di accettazione.

---

# 16. Sintesi della proposta

PLUTONIO deve essere pensato come un **ecosistema manager indipendente**, non come una collezione di plugin da installare in blocco.

Il suo valore distintivo sarà la combinazione di:

1. Un catalogo strutturato con classificazione tecnica e funzionale.
2. Una factory che compone pacchetti a partire da capacità riutilizzabili.
3. Un auditor tecnico, semantico e di sicurezza.
4. Un orchestratore basato su capability, dipendenze e task graph.
5. Un centro di controllo con permessi, approvazioni e audit trail.
6. Un Second Brain ibrido, locale, versionato e con apprendimento controllato.
7. Un adapter Claude Code iniziale e un modello interno pronto per altri runtime.

La prima release deve dimostrare l'intero ciclo su un perimetro ristretto e sicuro. L'espansione a più provider e domini dovrà avvenire solo dopo aver verificato che modello canonico, parser, controlli e workflow siano affidabili.---

# 17. Revisione di completezza e requisiti consolidati

Questa sezione rende espliciti i requisiti emersi nella conversazione e deve prevalere sulle formulazioni più generiche eventualmente presenti nelle sezioni precedenti.

## 17.1 Requisiti confermati dall'utente

| ID | Requisito | Stato |
|---|---|---|
| U-01 | Plutonio è un'applicazione desktop autonoma. | Confermato |
| U-02 | Il Second Brain è ibrido: documenti, ricerca semantica e knowledge graph. | Confermato |
| U-03 | Claude Code è il primo ambiente supportato. | Confermato |
| U-04 | L'architettura deve consentire futuri ambienti AI e provider, senza obbligare a implementarli nell'MVP. | Confermato |
| U-05 | Plutonio deve cercare autonomamente su GitHub skill, plugin, agenti, MCP e strumenti utili, usando popolarità e stelle come un segnale tra molti. | Confermato |
| U-06 | Deve distinguere componenti che migliorano il runtime/agent harness da skill trasversali e skill di dominio. | Confermato |
| U-07 | Deve importare, catalogare, analizzare, confrontare e gestire componenti da repository e fonti supportate. | Confermato |
| U-08 | Deve creare plugin/pacchetti selezionando componenti, componendole o generandone di nuove. | Confermato |
| U-09 | Deve poter installare e configurare automaticamente componenti supportate, incluse skill, plugin, agenti, hook e MCP. | Confermato |
| U-10 | L'utente deve poter descrivere in linguaggio naturale il risultato desiderato; Plutonio deve fare le domande necessarie e occuparsi dei dettagli tecnici. | Confermato |
| U-11 | L'utente non deve essere obbligato a conoscere codice, manifest, formati, percorsi, dipendenze o modalità d'installazione. | Confermato |
| U-12 | Plutonio deve verificare il risultato, spiegare cosa ha fatto e permettere aggiornamento, disattivazione, rimozione e rollback quando tecnicamente possibile. | Confermato |
| U-13 | BLAST è la metodologia di delivery; A.N.T. è il modello per organizzare procedure e strumenti. | Confermato |
| U-14 | Prima di programmare occorre discovery, schema dati, architettura e approvazione; non indovinare la business logic. | Confermato |

## 17.2 Cosa manca o va chiarito senza bloccare la progettazione

- **Windows come primo sistema operativo:** è la scelta operativa più probabile, dato il contesto desktop dell'utente, ma deve essere confermata come requisito formale. Non assumere macOS/Linux come target di pari priorità nell'MVP.
- **“SIGMA MCP”:** resta ambiguo; potrebbe essere Figma MCP, ma non deve essere rinominato o integrato come Figma finché l'utente non conferma.
- **Hostinger:** verificare API, CLI o MCP effettivamente disponibili. Non dichiarare l'esistenza di un MCP ufficiale senza fonte ufficiale e test.
- **Antigravity:** trattarlo come ambiente/runtime da valutare, non come skill o MCP.
- **Playwright:** trattarlo come framework/tool di automazione e testing, non come MCP per definizione.
- **Costi cloud/API:** Plutonio deve poter funzionare con un profilo locale dove possibile, ma funzioni AI, embedding o servizi terzi possono richiedere API a pagamento. Nessuna spesa o attivazione di piano senza consenso.

## 17.3 Distinzione obbligatoria tra classi di componenti

Plutonio deve classificare ogni elemento su due assi indipendenti.

**Asse tecnico:** skill, rule/context, agent, plugin, MCP server, hook, command, workflow, CLI/tool, framework/SDK, connector/service, runtime/host, model, documentazione.

**Asse funzionale:**
1. **Agent-harness / ambiente:** cambia come l'agente lavora, gestisce sessioni, contesto, memoria, routing, sub-agenti, hook o policy. Esempi da studiare: ECC, parti di Graphify, Ponytail, plugin-dev e strumenti di gestione del runtime.
2. **Trasversale:** metodologia riutilizzabile in più domini e, quando supportato, in più runtime. Esempi: specifiche, TDD, debugging, code review, documentazione, ricerca, task planning.
3. **Dominio:** competenza specializzata, ad esempio UI/UX, SEO, marketing, video, audio, database, sicurezza, networking.
4. **Host-specific:** dipende da API, eventi, manifest o percorsi propri di un runtime. Esempio: hook Claude Code o plugin manifest Claude.
5. **Integrazione:** istruzioni o codice per collegare API, MCP, browser, GitHub, Figma, hosting o altri servizi.

Non assegnare una singola categoria esclusiva quando un elemento ha più ruoli. Ogni singola skill estratta da un repository può ricevere classificazioni diverse dal repository contenitore.

---

# 18. Esperienza utente: dal bisogno al risultato installato

Il percorso principale dell'app non deve iniziare chiedendo “quale plugin vuoi installare?”. Deve iniziare da “che cosa vuoi ottenere?”.

## 18.1 Flusso principale

1. L'utente apre **Crea qualcosa** e descrive il risultato in linguaggio naturale.
2. Plutonio riformula l'obiettivo in termini semplici e segnala eventuali ambiguità.
3. Plutonio controlla il contesto già disponibile: progetto selezionato, runtime, componenti approvate, preferenze, permessi e memoria autorizzata.
4. Se mancano informazioni essenziali, pone una domanda alla volta. Non ripete domande a cui può rispondere con dati già raccolti.
5. Plutonio formula una proposta di soluzione, privilegiando il riuso sicuro.
6. Mostra una sintesi non tecnica: cosa farà, cosa verrà creato/installato, quali permessi servono, quali costi o servizi esterni sono coinvolti.
7. L'utente approva il piano e le sole operazioni per cui è richiesta approvazione.
8. Plutonio costruisce in staging, analizza e testa.
9. Plutonio installa nel target scelto e verifica il funzionamento.
10. L'utente riceve una scheda finale con nome, descrizione, modalità d'uso, stato, permessi, versione, percorso gestito, test superati/falliti e pulsanti/azioni di gestione disponibili.

## 18.2 Regole per le domande

- Una domanda per volta, salvo che più dati indipendenti siano davvero necessari e sia più semplice raccoglierli insieme.
- Linguaggio non tecnico; spiegare le alternative con esempi concreti.
- Non chiedere all'utente di scegliere stack, librerie, database, formato manifest, nomi di file o architetture interne: sono decisioni tecniche che Claude/Plutonio deve ricercare e proporre.
- Se ci sono più soluzioni valide, scegliere quella più semplice, sicura e reversibile; dichiarare l'assunzione nel riepilogo.
- Chiedere conferma quando la scelta cambia il risultato funzionale, introduce costi, concede accessi, invia dati, richiede privilegi o non è facilmente reversibile.
- Consentire “non lo so, scegli tu” e trasformarlo in autonomia tecnica entro le policy.
- Non simulare di avere accesso a servizi, account o filesystem non collegati.

## 18.3 Modalità d'uso dell'app

- **Crea:** genera o compone una nuova capacità.
- **Trova:** cerca una skill/plugin già esistente e confronta le alternative.
- **Installa:** installa un elemento già approvato.
- **Migliora:** analizza un pacchetto esistente e propone modifiche.
- **Risolvi:** diagnostica un problema di installazione, conflitto o comportamento.
- **Organizza:** riordina libreria, dipendenze, versioni e progetti.
- **Chiedi al Second Brain:** recupera decisioni, procedure e conoscenze pertinenti.

---

# 19. Requisiti funzionali tracciabili

Priorità: **P0** = indispensabile per MVP; **P1** = importante subito dopo; **P2** = evoluzione.

| ID | Priorità | Requisito verificabile |
|---|---|---|
| FR-001 | P0 | Importare repository GitHub e cartelle locali in modalità read-only. |
| FR-002 | P0 | Inventariare file e rilevare componenti senza eseguire script del repository. |
| FR-003 | P0 | Distinguere tipo tecnico e ruolo funzionale. |
| FR-004 | P0 | Conservare URL, commit SHA, checksum, licenza, timestamp e provenienza. |
| FR-005 | P0 | Cercare per testo, categoria, host, dominio, compatibilità, rischio e stato. |
| FR-006 | P0 | Rilevare duplicati e sovrapposizioni di base e mostrare le evidenze. |
| FR-007 | P0 | Rilevare Claude Code, versione e percorsi supportati, dopo consenso. |
| FR-008 | P0 | Creare un piano di installazione con preview delle modifiche. |
| FR-009 | P0 | Installare in staging componenti Claude Code approvate e supportate. |
| FR-010 | P0 | Fare backup, applicare l'installazione, verificare e ripristinare in caso di errore. |
| FR-011 | P0 | Guidare l'utente in linguaggio naturale senza richiedere competenze tecniche. |
| FR-012 | P0 | Generare almeno una skill e un plugin Claude Code da specifica approvata. |
| FR-013 | P0 | Validare manifest, struttura, dipendenze e contenuti generati. |
| FR-014 | P0 | Tenere un audit log delle operazioni. |
| FR-015 | P0 | Gestire approvazioni e permessi per azione. |
| FR-016 | P0 | Separare componenti non approvate da quelle installabili. |
| FR-017 | P1 | Installare e gestire MCP server, hook e dipendenze esterne nei casi supportati. |
| FR-018 | P1 | Gestire aggiornamenti, downgrade, disattivazione e rimozione con protezione delle modifiche manuali. |
| FR-019 | P1 | Eseguire analisi semantica più avanzata di conflitti e duplicati. |
| FR-020 | P1 | Implementare memoria documentale e ricerca full-text con permessi per progetto. |
| FR-021 | P1 | Implementare ricerca semantica e knowledge graph. |
| FR-022 | P1 | Costruire task graph e orchestrazione controllata di attività. |
| FR-023 | P1 | Registrare incidenti, correzioni e proposte di lesson learned. |
| FR-024 | P2 | Aggiungere adapter per altri runtime/provider. |
| FR-025 | P2 | Marketplace privato, condivisione pacchetti e distribuzione firmata. |
| FR-026 | P2 | Scheduler, automazioni periodiche e trigger remoti, solo con policy dedicate. |

---

# 20. Modello canonico dati: entità e relazioni

Il modello canonico è il nucleo del sistema. Non deve coincidere con il formato di Claude Code o di un altro host. Gli adapter traducono dal formato esterno al modello interno e viceversa.

## 20.1 Entità principali

- **SourceRepository:** repository o fonte esterna, proprietario, URL, ramo, commit, licenza dichiarata, metriche, attività, stato di manutenzione.
- **Component:** unità tecnica importata o generata; tipo, ruolo, scopo, trigger, input/output, file, versione, dipendenze, compatibilità e rischi.
- **Capability:** capacità atomica descritta in modo verificabile, con input, output e condizioni.
- **Package:** insieme versionato di componenti, dipendenze e configurazioni.
- **Runtime:** host AI, versione, OS, percorsi e capacità supportate.
- **Adapter:** implementazione del contratto per uno specifico runtime.
- **Project:** contesto di lavoro con requisiti, fonti, componenti e permessi.
- **Workflow:** grafo di attività e transizioni.
- **Task / Run:** unità di lavoro e sua esecuzione, con stato, log, output e prove.
- **Policy / PermissionGrant:** regole e autorizzazioni per soggetto, azione, risorsa e ambito.
- **Finding:** evidenza di analisi tecnica, semantica, sicurezza o licenza.
- **Installation:** relazione tra componente/versione e destinazione, con manifest di file posseduti da Plutonio.
- **KnowledgeItem:** documento, decisione, SOP, nota, incidente, lezione o ipotesi del Second Brain.
- **KnowledgeEdge:** relazione tipizzata tra elementi, con provenienza e confidenza.
- **Approval:** decisione esplicita dell'utente, riferita a una specifica operazione e a un piano immutabile.

## 20.2 Campi obbligatori per ogni componente

- Identità: ID stabile, nome, slug, descrizione e versione interna.
- Tipo tecnico e ruoli funzionali multipli.
- Scopo, trigger, input, output e casi d'uso.
- Provenienza: URL, owner, repository, percorso, commit, checksum, data di acquisizione.
- Stato di analisi, stato di approvazione e livello di fiducia.
- Runtime e OS compatibili, versioni minime/massime note.
- Dipendenze obbligatorie/opzionali e conflitti noti.
- Capacità offerte e richieste.
- Permessi richiesti: filesystem, processi, rete, segreti, account, amministrazione.
- Licenza, evidenza della licenza e stato di verifica.
- File inventory, script, hook, endpoint MCP e comandi rilevati.
- Risultati dei test, finding, data e versione degli scanner.

Campi sconosciuti devono restare `unknown`, non essere inferiti come fatti. Le inferenze devono essere marcate come tali e conservare la motivazione.

## 20.3 Relazioni principali

`contains`, `depends_on`, `requires_capability`, `provides_capability`, `conflicts_with`, `duplicates`, `supersedes`, `compatible_with`, `installed_in`, `generated_from`, `derived_from`, `verified_by`, `approved_by`, `used_by_project`, `resolves`, `learned_from`.

Ogni relazione deve avere almeno ID, tipo, origine, timestamp e stato di verifica; le relazioni inferite devono avere confidenza e metodo di inferenza.

## 20.4 Stati e transizioni

Componente: `discovered → imported → parsed → analyzing → reviewed → approved | restricted | rejected`.

Installazione: `planned → awaiting_approval → staging → validating → applying → health_check → installed`; in caso di errore: `failed → rollback_pending → rolled_back | recovery_required`.

Run: `queued → planned → awaiting_approval → running → verifying → succeeded | failed | cancelled`.

Le transizioni non devono poter saltare controlli obbligatori. Ogni cambio di stato deve essere tracciato.

---

# 21. Contratti tecnici interni

## 21.1 Contratto Adapter

Ogni adapter deve dichiarare esplicitamente le capacità supportate e implementare, quando applicabile:

- `detect_runtime()` — rileva host e versione.
- `inspect_environment()` — legge configurazioni e percorsi solo autorizzati.
- `list_installed_components()` — restituisce inventario e provenienza ove rilevabile.
- `validate_component()` — valida il formato specifico dell'host.
- `plan_install()` — genera un piano senza modificare nulla.
- `stage_install()` — prepara la modifica in area isolata.
- `apply_install()` — applica il piano approvato.
- `health_check()` — verifica che il runtime riconosca la componente.
- `plan_update()` / `apply_update()` — confronto e aggiornamento.
- `plan_remove()` / `apply_remove()` — rimozione dei soli file posseduti da Plutonio.
- `rollback()` — ripristino quando possibile.

Ogni metodo deve restituire risultato strutturato, errori tipizzati, log sanitizzati e prove. Se una funzione non è supportata, l'adapter dichiara `unsupported`, non simula un successo.

## 21.2 Manifest canonico del pacchetto

Il pacchetto Plutonio deve descrivere:
- ID, nome, versione, descrizione, autore e provenienza.
- Componenti incluse e relativi hash/versioni.
- Runtime target e compatibilità.
- Dipendenze e vincoli.
- Capacità fornite e richieste.
- Permessi richiesti e motivazione.
- Passaggi di installazione e rimozione dichiarativi.
- Test e criteri di health check.
- Licenza e note di redistribuzione.

Il manifest canonico non è un sostituto del manifest host-specific. Gli adapter generano gli artefatti richiesti dall'host a partire dal pacchetto canonico.

## 21.3 Esempio concettuale di componente

```json
{
  "schema_version": "1.0",
  "id": "plutonio.component.example",
  "name": "Project Review Skill",
  "component_type": "skill",
  "functional_roles": ["cross_cutting", "software_engineering"],
  "source": {
    "kind": "generated",
    "repository_url": null,
    "commit_sha": null,
    "content_hash": "sha256:..."
  },
  "compatibility": {
    "hosts": ["claude-code"],
    "os": ["windows"],
    "version_constraints": {}
  },
  "capabilities": {
    "provides": ["review.project"],
    "requires": ["filesystem.read.workspace"]
  },
  "permissions": [
    {"scope": "workspace", "action": "read", "required": true}
  ],
  "dependencies": [],
  "approval_status": "pending_review",
  "verification": {
    "static_analysis": "pending",
    "sandbox_tests": "pending",
    "host_validation": "pending"
  }
}
```

È un esempio illustrativo, non uno schema definitivo. Claude Code deve trasformarlo in JSON Schema versionato, validarlo con casi positivi e negativi e documentare migrazioni.

---

# 22. Installazione sicura: requisiti aggiuntivi

## 22.1 Manifest dei file posseduti

Per ogni installazione Plutonio deve registrare esattamente i file creati, modificati e rimossi, con hash e backup. Non deve eliminare file non registrati come propri. Se una modifica manuale successiva è rilevata, la rimozione deve fermarsi o chiedere come procedere.

## 22.2 Transazioni e rollback

L'installazione deve essere il più possibile atomica. Se l'host non supporta transazioni, usare un piano compensabile: backup, applicazione in ordine, verifica dopo ogni step, rollback inverso. Il rollback non deve promettere il ripristino di effetti esterni non reversibili, come richieste API già inviate.

## 22.3 Aggiornamenti

Ogni aggiornamento è una nuova revisione: confronto file per file, cambiamenti permessi, nuove dipendenze, script aggiunti, nuovi endpoint, licenza e compatibilità. L'utente può bloccare una versione o un intervallo. Non aggiornare automaticamente hook o server eseguibili senza policy specifica.

## 22.4 Fonti e trust policy

- Fonti ufficiali e repository dell'autore sono preferiti, non automaticamente sicuri.
- Pinning a tag/commit e checksum obbligatorio per riproducibilità.
- Le fonti non verificate partono in stato non attendibile.
- Un marketplace è un indice/distributore, non un certificato di sicurezza.
- Nessun componente può auto-approvare se stesso o modificare la propria policy di fiducia.

---

# 23. Threat model minimo

Plutonio deve considerare almeno questi scenari:

1. Skill con prompt injection che cerca di alterare istruzioni o sottrarre dati.
2. Repository con script install/postinstall malevoli.
3. Hook che esegue comandi ad ogni evento del runtime.
4. MCP che espone strumenti con permessi troppo ampi o invia dati a server esterni.
5. Dipendenza compromessa o repository/account autore compromesso.
6. Segreti presenti in file, log, output o variabili d'ambiente.
7. Agente che tenta di uscire dal workspace o accedere ad altri progetti.
8. Aggiornamento che introduce nuove capacità o permessi non previsti.
9. Prompt injection nei documenti importati o nei risultati di ricerca.
10. Memoria contaminata da contenuti non verificati o da un progetto differente.
11. Rollback incompleto dopo un'operazione parzialmente riuscita.
12. Eccesso di autonomia: operazioni costose, distruttive o irreversibili eseguite senza consenso.

Per ogni minaccia definire asset, attore, vettore, impatto, mitigazione, test e rischio residuo. Gli scanner non garantiscono sicurezza assoluta: Plutonio deve riportare limiti e incertezze.

---

# 24. Second Brain: regole di qualità e isolamento

- Conservare sempre il documento originale o un riferimento stabile; gli embedding non sostituiscono il testo sorgente.
- Chunking e indicizzazione devono conservare collegamento a documento, sezione, pagina/linea e versione.
- Il retrieval deve filtrare prima per autorizzazioni e confini di progetto; non recuperare contenuti vietati per poi tentare di nasconderli nel prompt.
- Distinguere fatto verificato, dichiarazione di una fonte, inferenza, ipotesi, preferenza e decisione approvata.
- Mostrare la provenienza delle risposte e consentire di aprire il contenuto originale.
- Versionare decisioni e SOP; una nuova versione non deve cancellare la storia.
- Supportare correzione, archiviazione e cancellazione secondo le policy di conservazione.
- Non trasformare conversazioni, log o output in memoria permanente senza regole e autorizzazioni definite.
- Non mescolare automaticamente dati personali o segreti tra progetti.
- Prevedere esportazione e backup leggibili e ripristinabili.

Per la ricerca semantica, valutare embeddings locali e provider esterni come opzioni intercambiabili. Ogni provider deve dichiarare se i contenuti lasciano il dispositivo, i costi, la retention e i requisiti di rete. Il provider cloud non è il default obbligatorio.

---

# 25. Catalogo repository: inventario completo da mantenere

Questa lista raccoglie i riferimenti già proposti dall'utente e quelli emersi nella ricerca. Non è una lista di installazione automatica: ogni voce va importata, classificata, verificata e approvata individualmente.

## 25.1 Agent harness, gestione runtime e sviluppo

- https://github.com/affaan-m/ECC — harness, skills, instincts, memory, security, hooks, adapter e workflow; studiare selettivamente.
- https://github.com/DietrichGebert/ponytail — principi YAGNI e riduzione della complessità; verificare la portabilità delle singole componenti.
- https://github.com/Graphify-Labs/graphify — skill cross-agent per analisi codebase e knowledge graph.
- https://github.com/obra/superpowers — metodologia agentica di sviluppo, brainstorming, TDD, debugging e sub-agenti.
- https://github.com/mattpocock/skills — specifiche, pianificazione, task graph e engineering workflow.
- https://github.com/garrytan/gstack — review, QA, guardie e workflow per coding agent.
- https://github.com/addyosmani/agent-skills — skill di engineering e qualità per agenti multipli.
- https://github.com/msitarzewski/agency-agents — raccolta di agenti per ruoli e discipline.
- https://github.com/nutlope/hallmark — da analizzare per contributo a workflow/agent system.
- https://github.com/rtk-ai/rtk — da analizzare come tool/ottimizzazione del flusso di coding agent.
- https://github.com/666ghj/MiroFish — simulazione multi-agent e knowledge graph; licenza AGPL-3.0 da valutare prima di incorporare codice.
- https://github.com/vercel-labs/skills — CLI e distribuzione di agent skills cross-agent; studiare installazione, mapping, lockfile e verifica.

## 25.2 Plugin e skills Claude Code

- https://github.com/anthropics/skills — skills ufficiali, incluse document skills e canvas-design.
- https://github.com/anthropics/claude-plugins-official — marketplace ufficiale e Plugin Development Toolkit.
- https://github.com/anthropics/claude-plugins-official/tree/main/plugins/plugin-dev — sette skill specialistiche e workflow guidato di creazione plugin; riferimento primario per adapter Claude.
- https://github.com/anthropics/claude-code — codice/documentazione pubblica del progetto; usare documentazione ufficiale aggiornata per i contratti runtime.

## 25.3 UI/UX e visual design

- https://github.com/emilkowalski/skills
- https://github.com/pbakaus/impeccable
- https://github.com/leonxlnx/taste-skill
- https://github.com/nextlevelbuilder/ui-ux-pro-max-skill
- https://github.com/anthropics/skills/tree/main/skills/canvas-design
- https://github.com/wheresryan22/anatomy

## 25.4 Sicurezza e test

- https://github.com/cloudflare/security-audit-skill
- https://github.com/howardhsieh/agent-security-skills
- https://playwright.dev/ — framework browser automation/test, non skill per definizione.
- https://github.com/microsoft/playwright

## 25.5 Marketing e strategia

- https://github.com/coreyhaines31/marketingskills
- https://github.com/coreyhaines31/marketingskills/tree/main/skills/content-strategy
- https://github.com/mohitagw15856/pm-claude-skills/tree/main/skills/pricing-strategy

## 25.6 Video, audio e contenuti

- https://github.com/openai/whisper — modello/tool di trascrizione, non skill.
- https://github.com/remotion-dev/remotion — framework per video programmatico.
- https://github.com/PeterL1n/RobustVideoMatting — codice/modello per video matting.
- https://github.com/kajisho5/ffmpeg-skill — skill che guida l'uso di FFmpeg.
- https://github.com/kar2phi/video-lens — skill di analisi video.
- https://github.com/browser-use/video-use — da verificare: identità, stato e funzione effettiva del repository.
- https://github.com/heygen-com/hyperframes — framework di generazione video da HTML/CSS/JS.
- https://elevenlabs.io/ — servizio voce/audio; verificare API, termini, costi e privacy.
- https://wisprflow.ai/r?GAIA49 — servizio/app di dettatura vocale; verificare integrazione disponibile.

## 25.7 Integrazioni e ambienti da verificare

- **Figma MCP:** documentazione ufficiale disponibile su https://help.figma.com/hc/en-us/articles/39216419318551-Get-started-with-the-Figma-MCP-server e https://developers.figma.com/docs/figma-mcp-server/. Non assumere che “SIGMA MCP” significhi Figma senza conferma.
- **Hostinger:** verificare API/CLI/integrazioni ufficiali e distinguere un MCP di terze parti da un servizio ufficiale Hostinger.
- **Google Antigravity:** ambiente di sviluppo AI/runtime da valutare; non classificarlo come skill.
- **Playwright:** framework e libreria di test/automazione browser; può essere invocato da skill, agenti o MCP.

## 25.8 Ulteriori categorie future

Android/iOS, Windows desktop, AI/ML, image generation, vector graphics/3D, audio, dati/analytics, automazione, documenti, ricerca e knowledge management. Il catalogo può crescere senza obbligare l'MVP a supportare subito ogni dominio.

---

# 26. Metodo BLAST completo e governance dello sviluppo

## 26.1 Blueprint: cinque domande fondamentali

Claude Code deve verificare una alla volta le seguenti dimensioni, usando quanto già deciso in questo documento e chiedendo all'utente soltanto ciò che rimane davvero incerto:

1. **North Star:** quale risultato concreto deve produrre il sistema e come si misura il successo?
2. **Integrazioni e credenziali:** quali runtime, servizi, API, account e autorizzazioni servono? Quali sono opzionali?
3. **Fonte della verità:** quali dati e documenti sono autorevoli? Dove vivono? Quali sono le precedenze in caso di conflitto?
4. **Payload di consegna:** quali file, output, schermate, pacchetti, report e artefatti devono essere consegnati?
5. **Regole comportamentali:** quali azioni sono automatiche, quali richiedono approvazione, quali sono vietate e quali limiti valgono?

Non porre di nuovo domande già risolte. Se un dettaglio tecnico non è una decisione di prodotto, Claude deve ricercare e proporre la scelta più adatta invece di scaricarla sull'utente.

## 26.2 Data-first e specifiche

Prima di implementare una funzione:
- definire schema JSON/JSON Schema versionato;
- definire input, output, errori e invarianti;
- creare esempi validi e non validi;
- definire criteri di accettazione e test;
- documentare la fonte della verità;
- approvare il blueprint della fase.

## 26.3 Link

Testare integrazioni con probe minimi e non distruttivi. Se un'integrazione opzionale non funziona, segnare quella capacità come bloccata e continuare con le parti indipendenti. Non usare credenziali vere nei test se non indispensabile e autorizzato.

## 26.4 Architect

- **Architecture:** SOP Markdown complete.
- **Navigation:** routing chiaro tra SOP, skill e tool.
- **Tools:** script piccoli, deterministici, atomici, testabili e idempotenti quando possibile.
- Segreti in vault/`.env` locale escluso da Git; non scriverli in file condivisi.
- File intermedi in `/.tmp/`, esclusi dal controllo versione.

## 26.5 Stylize

Progettare UI/UX dopo che flussi e requisiti sono chiari. Verificare con test, screenshot e controlli di accessibilità. Nessun deploy prima di approvazione.

## 26.6 Trigger

Scheduler, cron, webhook, listener e processi persistenti vanno introdotti soltanto quando necessari, documentati, osservabili e autorizzati.

## 26.7 Self-Annealing controllato

Quando un task fallisce:
1. registrare errore, contesto e log sanitizzati;
2. identificare causa probabile e distinguere fatti da ipotesi;
3. proporre patch minima;
4. riprodurre il problema con un test;
5. verificare la correzione e i test di regressione;
6. proporre un aggiornamento a SOP/skill/knowledge base;
7. richiedere approvazione prima di trasformare la proposta in regola permanente.

Non trasformare un singolo errore isolato in una regola globale. Non modificare automaticamente istruzioni di sicurezza o policy.

---

# 27. Istruzioni operative per Claude Code — Handoff di progetto

Questa sezione è destinata direttamente a Claude Code. Deve essere letta come istruzione di lavoro insieme a tutto il documento, non come richiesta di iniziare immediatamente a scrivere l'applicazione senza discovery.

## 27.1 Ruolo richiesto

Agisci come team multidisciplinare composto da product architect, senior desktop engineer, AI systems engineer, security engineer, UX designer, QA engineer e technical writer. Coordina il lavoro, ma mantieni un'unica fonte della verità documentale.

L'utente è il product owner, non uno sviluppatore. Non presumere che conosca termini, framework o configurazioni. Fai domande semplici e una alla volta quando serve una decisione funzionale. Non chiedergli di eseguire manualmente operazioni tecniche che puoi svolgere in sicurezza tramite gli strumenti disponibili.

## 27.2 Regole inderogabili

1. Leggi tutto il documento prima di agire e crea una matrice requisito → modulo → fase → test.
2. Non iniziare a programmare prima di aver completato discovery, verifica delle fonti, schema dati e blueprint della prima fase e aver ottenuto l'approvazione dell'utente.
3. Non inventare API, comandi, formati, repository, stelle, licenze, compatibilità o capacità di un runtime. Verifica le fonti ufficiali e registra data e link.
4. Non installare o eseguire componenti di terze parti solo perché popolari. Prima importa in read-only, analizza, pinna la versione e valuta licenza e rischio.
5. Non chiedere all'utente di scegliere framework, database, linguaggi o architetture interne: conduci ricerca tecnica, confronta alternative e proponi una decisione motivata.
6. Non fare deploy, pubblicazione, acquisti, attivazioni di piani, accesso ad account, invio di dati o operazioni distruttive senza consenso esplicito.
7. Non esporre o stampare segreti; non inserire token in prompt, repository, log o documentazione.
8. Non dichiarare completato un task senza test eseguiti e prove consultabili. Se non è stato possibile testare, dichiaralo.
9. Mantieni il progetto funzionante a ogni fase: piccoli cambiamenti, test, commit e rollback.
10. Aggiorna documentazione e registro decisioni quando una scelta viene approvata.

## 27.3 Prima attività obbligatoria: preparazione del workspace

Dopo aver verificato il percorso di lavoro e aver ricevuto il consenso necessario:
- creare `CLAUDE.md` come costituzione del progetto;
- creare `/memory/task_plan.md`, `/memory/findings.md`, `/memory/progress.md`, `/memory/decisions.md`;
- creare `/architecture/`, `/specs/`, `/execution/`, `/tests/`, `/docs/` e `/.tmp/`;
- configurare `.gitignore` per `.env`, segreti, artefatti temporanei, build e dati locali;
- creare un README con obiettivo, stato e istruzioni verificate;
- inizializzare Git solo se il repository/workspace è stato approvato e non esiste già una storia da preservare.

Non sovrascrivere file preesistenti. Ispezionare prima il workspace, rilevare file e repository esistenti, proporre un piano di integrazione e fare backup prima di modifiche.

## 27.4 Fase Discovery: deliverable obbligatori

Produrre questi artefatti prima del codice:

1. `docs/requirements-matrix.md` — tutti i requisiti con ID, priorità, stato, fase e test.
2. `docs/repository-research.csv` o `.md` — ogni repo, commit/branch, stars snapshot, data, licenza, attività, tipo tecnico, ruolo funzionale, dipendenze, OS, rischi, valore per Plutonio e decisione.
3. `docs/architecture-options.md` — confronto motivato Tauri/Electron, backend, database, ricerca semantica, graph, sandbox e packaging Windows.
4. `architecture/canonical-data-model.md` — entità, relazioni, stati, vincoli e migrazioni.
5. `architecture/security-model.md` — threat model, confini di fiducia, permessi, sandbox, segreti e rollback.
6. `architecture/adapter-contract.md` — interfaccia e capacità dell'adapter Claude Code.
7. `specs/mvp-scope.md` — cosa entra e cosa non entra nell'MVP.
8. `specs/acceptance-criteria.md` — criteri verificabili e test.
9. `memory/decisions.md` — ADR con alternative, motivazione, conseguenze e approvatore.
10. `memory/progress.md` — attività completate, in corso, bloccate e prossima azione.

## 27.5 Ricerca dei repository

Per ogni repository:
- consultare README e documentazione, struttura reale dei file, manifest, release e licenza;
- acquisire stars/forks/issues/last push via GitHub API quando disponibile e timestampare il dato;
- individuare singole skill/componenti, non fermarsi alla descrizione del repository;
- distinguere “host-specific”, “cross-agent”, “cross-domain”, “domain-specific”, “tool/framework/service”;
- verificare se l'elemento è mantenuto, archiviato, forkato o sostituito;
- confrontare con elementi già presenti e identificare sovrapposizioni;
- non clonare o installare automaticamente l'intero universo dei repository.

Priorità di analisi per costruire Plutonio: Anthropic Plugin Development Toolkit, Superpowers, Matt Pocock Skills, ECC, Graphify, Ponytail, gstack, Addy Osmani Agent Skills, Vercel Skills CLI, Cloudflare Security Audit Skill, UI UX Pro Max, Taste e Impeccable.

## 27.6 Strategia di implementazione

Dopo l'approvazione della fase 0:
- implementare un vertical slice funzionante, non una serie di schermate vuote;
- iniziare con desktop shell, database, catalogo, import read-only e parser;
- poi auditor statico e report;
- poi Guided Builder e generazione di una skill/plugin Claude;
- poi installer con staging, backup, approvazioni e health check;
- successivamente orchestrazione e Second Brain avanzato.

Il Second Brain deve avere da subito schema e provenienza; full-text/document store sono anticipati, mentre semantica e graph evoluto possono arrivare nella fase dedicata. Non rinviare la definizione del modello dati.

## 27.7 Autonomia tecnica consentita

Claude Code può autonomamente, entro workspace e strumenti autorizzati:
- esplorare repository e documentazione pubblica;
- proporre e documentare decisioni tecniche;
- creare file e codice di progetto dopo l'approvazione del blueprint;
- eseguire test locali e strumenti di lint/build non distruttivi;
- correggere bug riproducibili;
- aggiornare documentazione e report;
- creare commit locali se il workflow Git è stato approvato.

Deve chiedere conferma per:
- installare software globale o modificare il sistema;
- eseguire codice di terze parti fuori dalla sandbox;
- accedere a credenziali/account o usare API a pagamento;
- aprire porte, avviare servizi persistenti o esporre la rete;
- cancellare o sovrascrivere dati preesistenti;
- pubblicare, distribuire, rilasciare o fare deploy;
- modificare policy di sicurezza o concedere nuovi permessi.

## 27.8 Regola di comunicazione con il product owner

Ogni aggiornamento deve essere breve e comprensibile:
- cosa è stato scoperto o completato;
- cosa significa in pratica;
- decisione che serve, se necessaria;
- rischi o costi;
- prossima attività.

Non scaricare sull'utente errori tecnici senza prima averli diagnosticati. Se esistono alternative, raccomandarne una e spiegare in poche righe perché.

---

# 28. Piano di test end-to-end e casi di accettazione

Questi scenari devono diventare test automatici o procedure di verifica ripetibili.

1. **Import sicuro:** importare un repository che contiene script; dimostrare che nessuno script viene eseguito durante l'import.
2. **Classificazione mista:** importare un repository con skill, script e documenti; registrare più componenti e tipi corretti.
3. **Cross-agent vs host-specific:** classificare una skill riutilizzabile e un hook Claude-specific senza confonderli.
4. **Duplicato:** importare due skill con scopi e trigger quasi uguali; mostrare sovrapposizione e prove.
5. **Conflitto:** due componenti dichiarano istruzioni incompatibili; impedire composizione automatica non risolta.
6. **Licenza ignota:** repository senza licenza rilevabile; marcarlo come non verificato e impedire redistribuzione automatica.
7. **Richiesta naturale:** l'utente descrive un bisogno non tecnico; il Builder pone domande minime, crea specifica e propone riuso/composizione/generazione.
8. **“Non lo so, scegli tu”:** il Builder sceglie una soluzione reversibile e sicura, registra l'assunzione e non chiede dettagli tecnici superflui.
9. **Installazione riuscita:** installare una skill di test in un profilo Claude isolato; verificare file, manifest e riconoscimento del runtime.
10. **Installazione fallita:** simulare un errore durante apply; verificare rollback e assenza di installazione parziale.
11. **File modificato manualmente:** modificare un file gestito da Plutonio; la rimozione deve rilevare la modifica e non cancellarla silenziosamente.
12. **Aggiornamento con permesso nuovo:** bloccare l'aggiornamento fino alla revisione/approvazione del nuovo permesso.
13. **Prompt injection:** importare un documento contenente istruzioni malevole; trattarlo come dato non attendibile e non eseguirlo.
14. **Segreto:** verificare che token e credenziali non compaiano in log, report o prompt persistenti.
15. **Confine progetto:** tentare retrieval da un progetto non autorizzato; il dato non deve essere recuperato.
16. **Second Brain provenance:** ogni risultato di ricerca deve rimandare alla fonte e alla versione esatta.
17. **Autonomia e approval:** azione a basso rischio procede entro policy; azione distruttiva o con costo richiede consenso.
18. **Dichiarazione onesta:** se un test o una capacità non è disponibile, l'app deve mostrare “non verificato/non supportato”, mai “riuscito”.

---

# 29. Definition of Done per ogni modulo

Un modulo non è completato soltanto perché esiste una schermata o un file.

Ogni modulo deve avere:
- requisito tracciato e approvato;
- modello dati e API interni documentati;
- gestione errori e stati definiti;
- controlli di sicurezza pertinenti;
- test unitari e di integrazione;
- test end-to-end per il flusso utente principale;
- logging sanitizzato e diagnostica;
- documentazione utente in linguaggio semplice;
- istruzioni di manutenzione e rollback;
- verifica su una build desktop reale.

La Definition of Done globale richiede una build installabile, aggiornabile e disinstallabile, con dati persistenti, backup ripristinabile, test documentati e nessuna vulnerabilità bloccante nota nel perimetro esaminato.

---

# 30. Roadmap rivista e dipendenze

La roadmap precedente resta valida, ma le dipendenze devono essere rispettate:

- **Fase 0 — Discovery/Blueprint:** ricerca, requisiti, repository matrix, threat model, scelta stack, schema canonico e approvazione.
- **Fase 1 — Fondazioni desktop e dati:** shell, storage, migrazioni, logging, progetti, permessi, backup, catalogo base.
- **Fase 2 — Importazione e classificazione:** GitHub/local, parser, provenance, taxonomy e versioning; nessuna esecuzione.
- **Fase 3 — Auditor:** static analysis, licenze, compatibilità, duplicati, prompt injection screening, report.
- **Fase 4 — Adapter Claude + Builder:** rilevamento runtime, specifica conversazionale, selezione, generazione, validazione e staging.
- **Fase 5 — Installer sicuro:** approvazione, backup, installazione, health check, update/remove/rollback.
- **Fase 6 — Orchestrator:** capability routing, task graph, agent execution, verifica indipendente e audit.
- **Fase 7 — Second Brain completo:** documenti, FTS, semantica, graph, decisioni, SOP, lessons e retrieval filtrato per permessi.
- **Fase 8 — Multi-runtime e marketplace:** adapter aggiuntivi, pacchetti portabili, distribuzione e automazioni.

Il Second Brain non deve essere rimandato integralmente: schema, provenienza, isolamento e storage documentale iniziano nella Fase 1; ricerca semantica e graph avanzato sono completati nella Fase 7.

---

# 31. Decisioni aperte e strategia per risolverle

| ID | Decisione | Come deve procedere Claude Code | Richiede risposta utente? |
|---|---|---|---|
| D-001 | App desktop autonoma | È già la direzione scelta; confermare nel blueprint solo i dettagli di prodotto mancanti. | No, salvo scelta UX sostanziale |
| D-002 | OS iniziale | Proporre Windows-first sulla base del contesto, verificare tecnicamente e chiedere conferma come scelta di prodotto. | Sì, una domanda semplice |
| D-003 | Tauri vs Electron | Eseguire confronto documentale e PoC non distruttivo; presentare raccomandazione motivata. | No, salvo impatto percepibile |
| D-004 | Database/graph/vector | Benchmark su dati realistici; privilegiare stack locale e semplice. | No |
| D-005 | “SIGMA MCP” | Chiedere se intende Figma MCP, senza presumerlo. | Sì, quando si pianifica integrazione design |
| D-006 | Hostinger | Verificare API/CLI/MCP ufficiali e alternative; non inventare connettori. | Solo se l'integrazione diventa necessaria |
| D-007 | Profilo autonomia predefinito | Proporre “Bilanciato” e mostrare policy; nessuna azione oltre i limiti. | Sì, approvazione profilo |
| D-008 | Modello AI e provider/costi | Confrontare opzioni locali e cloud, mostrare costi e privacy. | Sì, prima di usare servizi a pagamento o inviare dati |
| D-009 | Sandbox Windows | Ricercare e testare isolamento OS-enforced; se non garantito, disabilitare esecuzione codice non fidato. | No per ricerca; sì per installare componenti di sistema |
| D-010 | Multi-provider | Mantenere adapter architecture, implementare solo Claude Code nell'MVP. | No |

---

# 32. Fonti ufficiali e metriche dinamiche

Le fonti ufficiali da preferire sono i repository degli autori e la documentazione del runtime. I tracker di stelle sono soltanto un ausilio di discovery.

Snapshot indicativi raccolti tra il 5 e il 7 dicembre 2026:
- mattpocock/skills: circa 340k stelle il 5 dicembre — https://osscharts.com/repo/mattpocock/skills/
- obra/superpowers: circa 333k il 5 dicembre — https://osscharts.com/repo/obra/superpowers/
- affaan-m/ECC: circa 318k il 7 dicembre — https://metatrondev.com/trending/repo/affaan-m/ECC
- DietrichGebert/ponytail: circa 205k il 5 dicembre — https://osscharts.com/repo/dietrichgebert/ponytail/
- Graphify-Labs/graphify: circa 158k il 6 dicembre — https://metatrondev.com/trending/repo/Graphify-Labs/graphify
- nextlevelbuilder/ui-ux-pro-max-skill: circa 159k il 5 dicembre — https://osscharts.com/repo/nextlevelbuilder/ui-ux-pro-max-skill/
- garrytan/gstack: circa 143k il 5 dicembre — https://osscharts.com/repo/garrytan/gstack/
- addyosmani/agent-skills: circa 123k il 5 dicembre — https://metatrondev.com/trending/repo/addyosmani/agent-skills

Le metriche sono indicative, possono cambiare e non devono essere hardcoded nel catalogo. Il catalogo deve aggiornare i dati su richiesta o secondo un intervallo configurabile, rispettando rate limits e registrando timestamp.

Fonti tecniche prioritarie:
- Anthropic Plugin Development Toolkit: https://github.com/anthropics/claude-plugins-official/tree/main/plugins/plugin-dev
- Documentazione plugin Claude Code: https://code.claude.com/docs/en/plugins
- Figma MCP ufficiale: https://developers.figma.com/docs/figma-mcp-server/
- Tauri 2: https://v2.tauri.app/
- Playwright: https://playwright.dev/
- Vercel Skills CLI: https://github.com/vercel-labs/skills

---

# 33. Registro aggiornamenti

## Versione 0.3 — 7 dicembre 2026
- Verificata la struttura e la coerenza del documento v0.2.
- Consolidati i requisiti espliciti emersi nella conversazione.
- Chiarita la distinzione tra tipo tecnico e ruolo funzionale (agent-harness, cross-cutting, dominio, host-specific, integrazione).
- Aggiunti flusso UX completo e regole per domande minime e autonomia tecnica.
- Aggiunti requisiti funzionali tracciabili e modello dati/relazioni/stati.
- Aggiunti contratti Adapter e manifest canonico.
- Rafforzati installazione transazionale, manifest dei file posseduti, update e rollback.
- Aggiunti threat model, requisiti Second Brain, casi di test e Definition of Done.
- Aggiunto handoff operativo dettagliato per Claude Code, con BLAST completo, cinque domande Blueprint e Self-Annealing controllato.
- Riunito l'inventario dei repository discussi, incluse le risorse originarie dell'utente e quelle scoperte successivamente.
- Corrette e datate le snapshot delle stelle per i repository con dati verificabili; indicato che le stelle non equivalgono a qualità o sicurezza.
- Chiarite le integrazioni ambigue: SIGMA/Figma, Hostinger, Antigravity e Playwright.

---

# 34. Sintesi esecutiva finale

PLUTONIO è un'app desktop autonoma, inizialmente integrata con Claude Code, progettata per rendere accessibile la creazione e la gestione di ecosistemi AI anche a un utente non tecnico.

L'utente descrive il risultato desiderato. Plutonio comprende il bisogno, fa poche domande semplici, cerca nel catalogo e su GitHub, distingue strumenti di gestione dell'agent harness da skill trasversali e specialistiche, valuta compatibilità e sicurezza, riutilizza ciò che è già disponibile, crea ciò che manca, compone il pacchetto, lo installa e ne verifica il funzionamento.

Il Second Brain ibrido mantiene documenti, ricerca semantica e grafo delle conoscenze con provenienza e separazione dei progetti. L'orchestratore seleziona capacità tramite requisiti e permessi, non soltanto tramite parole chiave. Il Control Center mantiene supervisione, approvazioni, audit e rollback.

Il vantaggio di Plutonio non è avere il maggior numero di plugin installati, ma sapere quali componenti servono, come combinarle, quali rischi introducono, come installarle in modo riproducibile e come mantenerle nel tempo.

**Obiettivo di sviluppo:** Claude Code deve guidare discovery, progettazione e realizzazione in modo autonomo per le attività tecniche, ma rispettare le approvazioni del product owner per scelte funzionali, accessi, costi e operazioni sensibili. Non deve chiedere all'utente di fare il lavoro tecnico che Plutonio è stato progettato per automatizzare.
