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

Il Builder conversazionale e la classificazione semantica richiedono un modello linguistico. Le parti deterministiche (parser, validazione, licenze, hash, verifica) non usano alcun modello.

### 7.1 Opzioni

| Opzione | Costo | Privacy | Nota |
|---|---|---|---|
| (a) Claude Code già installato come motore (`claude -p`, modalità non interattiva) | Rientra nei limiti dell'abbonamento Claude di Valerio, condivisi con Claude e Claude Code | I contenuti passano dal servizio che l'utente usa già | Nessuna chiave da custodire; dipende da Claude Code installato e connesso |
| (b) API Anthropic con chiave propria | A consumo, prezzi in §7.2 | I contenuti inviati lasciano il computer | Controllo pieno dei costi per chiamata; serve custodire la chiave in modo sicuro |
| (c) Modello locale | Nessun costo a consumo | Tutto resta sul computer | Qualità inferiore; serve hardware e un'installazione in più |

### 7.2 Fatti verificati alla fonte (2026-12-07)

Prezzi API in dollari per milione di token (https://platform.claude.com/docs/en/about-claude/pricing):

| Modello | Ingresso | Uscita | Lettura da cache | Batch (ingresso / uscita) |
|---|---|---|---|---|
| Claude Opus 5.5 | 4 | 20 | 0,20 | 2 / 10 |
| Claude Sonnet 5.5 | 2 | 10 | 0,10 | 1 / 5 |
| Claude Haiku 5.5 | 0,10 (oltre 100.000 token di richiesta: 0,50) | 0,50 (oltre: 2,50) | 0,01 (oltre: 0,05) | 0,05 / 0,25 |

Claude Code in modalità non interattiva (https://code.claude.com/docs/en/headless):
- `claude -p` accetta `--output-format json` e `--json-schema`; la risposta strutturata arriva nel campo `structured_output`, che può mancare (va controllato). Il JSON riporta anche `total_cost_usd`, una stima lato client.
- Senza `--bare`, `claude -p` carica hook e server MCP della cartella in cui gira, anche se mai approvata. Con `--bare` non li carica, ma non usa l'accesso dell'abbonamento: serve `ANTHROPIC_API_KEY`.
- Senza modalità di permesso impostata, dalla v2.1.302 `claude -p` parte in modalità manuale e nega ciò che richiederebbe approvazione; `--permission-mode dontAsk` nega tutto ciò che chiederebbe conferma.

Abbonamento (https://support.claude.com/en/articles/15036540-use-the-claude-agent-sdk-with-your-claude-plan e https://support.claude.com/en/articles/11145838-use-claude-code-with-your-pro-or-max-plan):
- Con l'accesso dell'abbonamento, `claude -p` e l'Agent SDK consumano i limiti dell'abbonamento; i limiti sono condivisi fra Claude e Claude Code (finestra di 5 ore e limite settimanale per Pro e Max).
- Se è impostata `ANTHROPIC_API_KEY`, Claude Code usa la chiave al posto dell'abbonamento e si paga a consumo.
- Prezzo dei piani: non letto alla fonte (rimanda a claude.ai/upgrade) → `unknown`. Piano di Valerio: `unknown`.

### 7.3 Stima di costo per l'opzione (b) (inferenza, non misurata)

Ipotesi: una sessione di costruzione di un plugin = 10 scambi, circa 20.000 token in ingresso e 2.000 in uscita per scambio, senza cache.
- Sonnet 5.5: 200.000 × 2 $ + 20.000 × 10 $ per milione ≈ 0,60 $ a sessione.
- Haiku 5.5: ≈ 0,03 $ a sessione. Opus 5.5: ≈ 1,20 $ a sessione.
Con la cache della parte ripetuta (catalogo, istruzioni) il costo dell'ingresso scende. Le cifre vanno misurate nella Fase 4 prima di essere promesse.

### 7.4 Proposta di Claude

Opzione (a) come motore predefinito, dietro un'interfaccia `ModelProvider` che permette di aggiungere (b) più tardi senza rifare il Builder. Motivi: nessuna spesa nuova, nessuna chiave da custodire (invariante 5), Valerio usa già Claude Code. Condizioni da scrivere nel blueprint: `claude -p` si avvia in una cartella di lavoro vuota creata da Plutonio (così nessun hook o MCP di un progetto parte), con modalità di permesso `dontAsk` e strumenti ristretti, risposta in JSON validata contro uno schema; Plutonio non legge né salva credenziali. Questo richiede di togliere il limite «nessun processo esterno» per il solo comando `claude`, e va approvato con il blueprint. Nessuna di queste opzioni viene attivata senza consenso (§17.2, §31).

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
