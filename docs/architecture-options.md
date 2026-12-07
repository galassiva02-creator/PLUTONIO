# Opzioni architetturali — PLUTONIO

**Versione:** 0.1 · **Data:** 7 dicembre 2026 · **Stato:** confronto documentale di discovery. Nessun prototipo è stato ancora eseguito: le raccomandazioni sono proposte da confermare con una prova pratica (vedi §8).

**Come leggere le fonti.** "Verificato oggi" = letto il 7 dicembre 2026 da fonte ufficiale o da GitHub API. "Conoscenza generale" = caratteristica nota e stabile della tecnologia, non riletta oggi alla fonte; va riconfermata nel prototipo prima di diventare vincolante.

## 1. Sintesi delle raccomandazioni

| Area | Raccomandazione | Alternativa di riserva | Decisione |
|---|---|---|---|
| Shell desktop | **Tauri 2** | Electron | ADR-003, da confermare con prototipo |
| Interfaccia | **React + TypeScript** | — | ADR-003 |
| Core applicativo | **Rust** (dentro Tauri), parser e analizzatori come moduli separati | Processo Node affiancato per parti che lo richiedono | ADR-003 |
| Database | **SQLite** (un file per installazione, modalità WAL) | — | ADR-004 |
| Full-text | **SQLite FTS5** | — | ADR-004 |
| Grafo | **Tabelle relazionali nodi/archi** in SQLite | Database a grafo dedicato solo se le misure lo richiedono | ADR-004 |
| Vettoriale | **Rinviato alla Fase 7**; interfaccia astratta fin da subito; candidato estensione SQLite locale | Servizio locale separato | ADR-004 |
| Sandbox Windows | **MVP senza esecuzione di codice importato**; poi Windows Sandbox dove disponibile, WSL2 come ripiego | AppContainer | ADR-006, bloccante prima di eseguire codice non fidato |
| Installazione in Claude Code | **Marketplace locale di Plutonio + comandi ufficiali `claude plugin`** | Scrittura diretta in `~/.claude/skills/` per skill singole | ADR-005 |
| Pacchetto Windows | Installer per utente (senza diritti di amministratore), con aggiornamento firmato | MSI per installazioni aziendali | Da definire in Fase 1 |

## 2. Shell desktop: Tauri 2 o Electron

Metriche GitHub (verificate oggi via GitHub API, 09:42 UTC): `tauri-apps/tauri` 113.662 stelle, ultimo push 6 dicembre 2026, Apache-2.0 (come rilevata dall'API); `electron/electron` 124.350 stelle, ultimo push 7 dicembre 2026, MIT. Entrambi attivi; le stelle non orientano la scelta.

| Criterio | Tauri 2 | Electron | Peso per Plutonio |
|---|---|---|---|
| Modello di sicurezza | Permessi dichiarativi per finestra e per comando ("capabilities"); il frontend non ha accesso diretto a filesystem e processi (conoscenza generale) | Il processo principale ha accesso completo a Node; l'isolamento va costruito a mano con `contextIsolation`, preload e IPC (conoscenza generale) | **Alto**: Plutonio maneggia contenuti non fidati e scrive nella configurazione di un altro programma |
| Linguaggio del core | Rust: tipi forti, nessun runtime da distribuire | JavaScript/TypeScript: stesso linguaggio dell'interfaccia e di gran parte dell'ecosistema delle skill | Medio |
| Peso dell'installer e memoria | Usa il motore web già presente in Windows (WebView2): installer di pochi MB (conoscenza generale) | Include Chromium e Node: installer di oltre 100 MB (conoscenza generale) | Basso-medio |
| Uniformità di resa | Dipende dalla versione di WebView2 installata sul computer | Identica ovunque, perché Chromium è incluso | Medio |
| Avvio di processi esterni (git, `claude`) | Supportato, con elenco esplicito dei programmi ammessi | Supportato senza limiti predefiniti | Alto: è una funzione centrale |
| Ecosistema e maturità | Più giovane; meno librerie pronte | Molto maturo; moltissimi esempi | Medio |
| Aggiornamento automatico | Plugin ufficiale con firma degli aggiornamenti | `electron-updater`, molto collaudato | Medio |
| Riuso di codice esistente | Il CLI `vercel-labs/skills` (TypeScript) e molti parser sono in JavaScript: in Tauri andrebbero riscritti o eseguiti come processo affiancato | Riusabili direttamente | Medio |

**Raccomandazione: Tauri 2.** Il motivo determinante è il modello di permessi: Plutonio importa testo e codice non fidati e modifica la configurazione di Claude Code, quindi conviene che l'interfaccia non possa, per costruzione, toccare filesystem e processi se non attraverso comandi dichiarati e verificabili. Il costo è un core in Rust e un ecosistema più piccolo.

**Quando ripiegare su Electron:** se il prototipo mostra che (a) l'avvio e il controllo di `git` e `claude` da Tauri su Windows è inaffidabile, oppure (b) servono parti in Node non sostituibili e il processo affiancato complica troppo installazione e aggiornamento.

**Che cosa cambia per Valerio:** nulla di visibile nell'uso. Con Tauri l'app è più leggera da scaricare; con Electron pesa di più ma è identica su tutti i computer. Per questo la scelta resta tecnica (D-03 non richiede una sua risposta, come indicato dal §31 del master).

## 3. Core e struttura del codice

Proposta coerente con i dieci livelli del §4.1 del master:

- **Core in Rust**, organizzato in moduli indipendenti dall'interfaccia: `registry` (modello canonico), `ingest` (import e parser), `audit` (analizzatori), `adapters/claude_code`, `installer`, `knowledge`, `policy` (permessi e approvazioni), `audit_log`.
- **Parser e analizzatori senza effetti collaterali:** ricevono una cartella in sola lettura e restituiscono dati strutturati. Non avviano mai processi del repository analizzato.
- **Adapter dietro un'interfaccia unica** (vedi `architecture/adapter-contract.md`): il core non conosce i percorsi o i formati di Claude Code.
- **Interfaccia React + TypeScript**, che parla con il core solo tramite comandi tipizzati.
- **Schemi JSON versionati** come fonte unica per i tipi (generazione dei tipi Rust e TypeScript dallo stesso schema).

## 4. Dati: database, full-text, grafo, vettori

| Opzione | Pro | Contro | Giudizio |
|---|---|---|---|
| **SQLite + FTS5 + tabelle nodi/archi** | Un solo file, backup per copia, nessun servizio da installare, transazioni, funziona offline | Un solo scrittore per volta; le interrogazioni a grafo profonde richiedono query ricorsive | **Raccomandato** per MVP e oltre |
| Database a grafo incorporato | Interrogazioni a grafo naturali | Seconda tecnologia da mantenere, sincronizzare e salvare; prematuro | Rivalutare solo con misure reali |
| Postgres locale | Molto potente | Servizio da installare e gestire: contrario a "local-first semplice" | Scartato per l'MVP |
| Estensione vettoriale per SQLite | Resta tutto in un file; ricerca ibrida con FTS5 | Maturità e prestazioni su Windows da misurare; lo stato aggiornato non è stato verificato oggi alla fonte | Candidato per la Fase 7 |
| Servizio vettoriale locale separato | Prestazioni migliori su grandi volumi | Un processo in più; due archivi da tenere allineati | Riserva |

Scelte proposte:

1. **Un database SQLite per installazione**, in modalità WAL, con migrazioni numerate e irreversibili solo dopo backup automatico.
2. **File originali fuori dal database**, in un archivio indirizzato per contenuto (nome = hash SHA-256): il database conserva metadati e riferimenti. Questo soddisfa "conservare sempre l'originale" (§24).
3. **Isolamento per progetto nello schema:** ogni riga di conoscenza ha `project_id`, e ogni interrogazione filtra per progetto *prima* della ricerca (NFR-09).
4. **Vettori dietro un'interfaccia** (`EmbeddingProvider`, `VectorIndex`), senza implementazione nell'MVP. Ogni provider dovrà dichiarare se i contenuti lasciano il computer, costi e conservazione dei dati (§24). Il provider cloud non è il predefinito.
5. **Benchmark richiesto dal §31 (D-004):** da eseguire nel prototipo su dati realistici. I 14 repository già ispezionati forniscono un corpus adatto (circa 1.400 `SKILL.md`, di cui 1.089 nel solo ECC).

## 5. Sandbox su Windows

**Fatto verificato oggi (documentazione Microsoft Learn):** Windows Sandbox è disponibile su Windows Pro, Enterprise ed Education; **non è supportata su Windows Home**. È temporanea (alla chiusura tutto viene cancellato), la rete è attiva per impostazione predefinita ma si può disattivare dal file di configurazione, e le cartelle si possono montare in sola lettura.

| Opzione | Isolamento | Disponibilità | Limiti | Giudizio |
|---|---|---|---|---|
| **Nessuna esecuzione** (solo analisi statica) | Massimo: il codice non gira | Sempre | I componenti con codice restano "non verificati" | **Scelta per l'MVP** |
| **Windows Sandbox** con file di configurazione (rete disattivata, cartella in sola lettura) | Macchina virtuale leggera con kernel separato | Solo Pro, Enterprise, Education; va abilitata dalle funzionalità di Windows (richiede diritti di amministratore, una volta) | Un'istanza per volta; avvio di alcuni secondi; difficile da pilotare in automatico | **Prima scelta** dove disponibile |
| **WSL2** con contenitore Linux senza rete | Macchina virtuale; disponibile anche su Home (conoscenza generale) | Va installato; richiede virtualizzazione attiva | Prova il codice su Linux, non su Windows: adatto a script multipiattaforma, non a tutto | **Ripiego** |
| AppContainer / token ristretti | Processo isolato dal sistema | Tutte le edizioni | Complesso da configurare correttamente; molti programmi non funzionano al suo interno | Da studiare, non per l'MVP |
| Job Objects | Solo limiti di CPU, memoria e processi | Tutte le edizioni | **Non è un confine di sicurezza** | Utile solo insieme agli altri |
| Cartella temporanea | Nessuno | — | Vietato dal master (§5.3) | Escluso |

**Regola proposta (ADR-006):** se non è disponibile un isolamento imposto dal sistema operativo, Plutonio non esegue codice importato e lo dichiara. Per scegliere tra Windows Sandbox e WSL2 serve conoscere l'edizione di Windows del computer di Valerio: si può rilevare in automatico, con il suo consenso, al momento opportuno. Abilitare una di queste funzioni modifica il sistema e richiede la sua approvazione (§27.7).

## 6. Integrazione con Claude Code

Dettaglio in `architecture/adapter-contract.md`. Punti che orientano l'architettura (verificati oggi sulla documentazione ufficiale `code.claude.com/docs`):

- Esistono comandi da terminale non interattivi: `claude plugin install | uninstall | enable | disable | update | list | details | validate | prune | configure` e `claude plugin marketplace add | list | update | remove`, con `--scope user | project | local`.
- Un **marketplace può essere una cartella locale** che contiene `.claude-plugin/marketplace.json`. I plugin elencati con percorso relativo in un marketplace locale vengono caricati sul posto.
- Claude Code tiene i propri registri in `~/.claude/plugins/` (`installed_plugins.json`, `known_marketplaces.json`, `cache/`). Sono file interni: Plutonio deve leggerli al più per diagnosi, **mai scriverli**.
- Hook, monitor, server MCP e LSP di un plugin girano **con i privilegi dell'utente e fuori dalla sandbox** di Claude Code.

**Conseguenza:** Plutonio non copia file dentro le cartelle interne di Claude Code. Mantiene un proprio marketplace locale, vi pubblica i pacchetti approvati e chiede a Claude Code di installarli con i comandi ufficiali. Così installazione, disattivazione, aggiornamento e rimozione usano il meccanismo documentato, e la rimozione non rischia di toccare file altrui.

## 7. Modello AI per il Guided Builder (D-08)

Il Builder conversazionale e la classificazione semantica richiedono un modello linguistico. Opzioni:

| Opzione | Costo | Privacy | Nota |
|---|---|---|---|
| Usare Claude Code già installato come motore (Plutonio gli passa la richiesta in modalità non interattiva) | Rientra nell'abbonamento o nel consumo già attivo di Claude Code | I contenuti passano dal servizio che l'utente usa già | Nessuna nuova chiave da gestire; dipende dalla presenza di Claude Code |
| API Anthropic con chiave propria | A consumo | I contenuti inviati lasciano il computer | Maggiore controllo; richiede gestione sicura della chiave |
| Modello locale | Nessun costo a consumo | Tutto resta sul computer | Qualità inferiore e richiede hardware adeguato |

Nessuna di queste viene attivata senza consenso (§17.2, §31). La proposta è progettare un'interfaccia `ModelProvider` e decidere con Valerio prima della Fase 4, con costi alla mano. Le parti deterministiche (parser, validazione, licenze, hash) non usano alcun modello.

## 8. Prototipo proposto (primo passo dopo l'approvazione)

Obiettivo: trasformare le raccomandazioni in fatti misurati. Durata contenuta, nessun codice destinato a restare.

1. Stessa mini-app in Tauri 2 e in Electron: una finestra, un database SQLite con FTS5, import in sola lettura di un repository già analizzato, avvio di `git` e di `claude --version`.
2. Misure: dimensione dell'installer, tempo di avvio, memoria, affidabilità dell'avvio di processi su Windows, facilità di firma e aggiornamento.
3. Benchmark dati: indicizzazione e ricerca su circa 1.400 skill reali; tempi di query ricorsive su nodi/archi.
4. Esito: aggiornamento di ADR-003 e ADR-004 con i numeri.

Il prototipo richiede strumenti di sviluppo (Rust, Node). Si può eseguire in ambiente cloud senza toccare il computer di Valerio, tranne la prova su Windows reale, che richiede il suo consenso.

## 9. Fonti

- Documentazione plugin Claude Code — https://code.claude.com/docs/en/plugins (e pagine `plugins/install`, `plugins/loading`, `plugins/components`, `plugins/security`), lette il 7 dicembre 2026.
- Windows Sandbox — https://learn.microsoft.com/en-us/windows/security/application-security/application-isolation/windows-sandbox/ , letta il 7 dicembre 2026.
- Tauri 2 — https://v2.tauri.app/ (indicata dal master; non riletta oggi in dettaglio).
- GitHub Search API per le metriche di `tauri-apps/tauri` ed `electron/electron`, 7 dicembre 2026 09:42 UTC.
