# Blueprint della Fase 3 — Verifica dei componenti (Compatibility Auditor)

**Stato:** approvato da Valerio il 7 dicembre 2026 (D-19) · **Data:** 7 dicembre 2026
**Fonti:** master v0.3 (§3.3, Fase 3 del §10, §30), `docs/requirements-matrix.md` (FR-005, FR-006, FR-013, NFR-05, NFR-08), `specs/acceptance-criteria.md` (T-04, T-05, T-06, T-14, T-26, T-27), `docs/phase-2-results.md`, `memory/decisions.md` (ADR-006, ADR-008, ADR-009, D-08), documentazione ufficiale di Claude Code letta il 7 dicembre 2026 (§16).

Finché questo documento non è approvato non si scrive codice della Fase 3 (invariante 1).

## 1. Che cosa si ottiene alla fine della Fase 3

Oggi Plutonio importa i componenti e li mostra, ma non dice se si possono usare. Alla fine della Fase 3 Valerio potrà:

1. avviare una **verifica** di un componente, di una sorgente o di tutto il catalogo;
2. leggere per ogni componente un **esito** con i motivi e le prove: quali controlli sono stati fatti, che cosa hanno trovato, che cosa non si è potuto controllare;
3. vedere i **doppioni** e i **conflitti** fra componenti (due skill quasi uguali, due hook sullo stesso evento, istruzioni opposte);
4. **decidere** lui: approvare, approvare con limiti o rifiutare un componente. Plutonio non approva mai da solo.

Criterio d'uscita del master: *componenti con stato e motivazioni di approvazione, restrizione o rifiuto*.

Come nelle fasi precedenti, **non viene eseguito nulla** di ciò che si importa. La verifica è solo lettura del testo e confronto.

## 2. Dentro e fuori

**Dentro**

- Esiti del master §3.3, uno per componente:
  - **compatibile**;
  - **compatibile con condizioni**, che servono dipendenze, permessi o configurazioni;
  - **ridondante**;
  - **conflittuale**;
  - **non verificabile**;
  - **bloccato**.

  Ogni esito porta motivi, prove, versione dell'analizzatore e data.
- Controlli formali sui formati ufficiali di Claude Code: manifest, intestazioni, eventi e tipi degli hook, configurazioni MCP e LSP, percorsi, file richiesti (§6).
- Dipendenze dichiarate o deducibili. Per esempio un hook che chiama `node`, `python`, `npx`, `uvx`, `docker` o `bash`, un server MCP che richiede un comando, variabili d'ambiente e credenziali richieste.
- Compatibilità con Windows. Uno script solo `bash` o un percorso in stile Unix diventano una condizione, non un blocco.
- Licenze:
  - licenza ignota: la ridistribuzione è bloccata;
  - licenze diverse fra componente e repository: segnalazione;
  - obblighi di attribuzione noti: per esempio, se una sorgente Apache-2.0 contiene il file `NOTICE`, la ridistribuzione deve riportarne le attribuzioni (corretto alla tappa 3.0 dopo la lettura della licenza, §4(d): prima diceva «segnalato se manca»).
- Controlli di sicurezza statici: le regole della Fase 2 più quelle nuove del §7, compreso il tentativo di un componente di cambiare il proprio stato o le regole di fiducia (T-27).
- Doppioni e sovrapposizioni senza intelligenza artificiale (§8): contenuto identico, nome uguale, testo molto simile, trigger sovrapposti.
- Conflitti riconoscibili da regole (§8): stesso evento e stesso filtro per più hook, nomi di comandi o strumenti MCP uguali, istruzioni opposte su azioni comuni.
- Revisione delle regole delle segnalazioni sul corpus reale, per ridurre i falsi allarmi misurati nella Fase 2 (§9).
- Più plugin nella stessa cartella di un marketplace (`strict: false`), limite emerso nella Fase 2.
- Decisione di Valerio su ogni componente, con conferma e registro. Una versione nuova del componente riparte da «letto» e va riverificata.
- Una schermata nuova, «Verifiche», più la scheda e il catalogo ampliati (§4).

**Fuori** (fasi successive o da decidere)

- **Eseguire** codice importato, anche in una sandbox. La proposta ADR-006 resta: nell'MVP Plutonio non esegue codice importato, e il test di esecuzione risulta «non verificabile» (T-26). Attivare Windows Sandbox sarebbe una modifica al sistema e richiederebbe il consenso di Valerio; se ne parlerà quando servirà davvero.
- **Confronto di significato con un modello di intelligenza artificiale** (ADR-009, D-08). Senza modello, due skill che dicono la stessa cosa con parole diverse possono sfuggire: il limite viene scritto nell'esito. La scelta del modello e dei costi resta D-08, prima della Fase 4.
- Bloccare la **composizione** di componenti in conflitto (seconda metà di T-05): la composizione nasce nella Fase 4. In questa fase il conflitto viene registrato e mostrato; la Fase 4 lo farà valere.
- Bloccare l'**installazione** dei non approvati (T-23): nasce con l'installatore, nella Fase 5.
- Tabelle di compatibilità fra licenze diverse: sono valutazioni legali, non dati verificabili. Plutonio mostra le licenze e le loro prove, non giudica se due licenze si possono combinare.
- Ricerca automatica di aggiornamenti o vulnerabilità note su internet, per esempio nei pacchetti npm citati: richiederebbe nuovi accessi di rete.

## 3. Che cosa cambia rispetto alla Fase 2

| Tema | Fase 2 | Fase 3 |
|---|---|---|
| Rete | solo GitHub, in lettura | **nessuna novità**: la verifica non usa la rete |
| Processi esterni | nessuno | nessuno |
| Esecuzione di codice importato | mai | mai |
| Account, credenziali, costi | nessuno | nessuno |
| Stato dei componenti | sempre «letto» | «letto» → «in analisi» → «analizzato», poi la **decisione di Valerio**: approvato, approvato con limiti, rifiutato |

La macchina degli stati esiste già dalla Fase 1. Il passaggio ad approvato, con limiti o rifiutato richiede un'approvazione dell'utente legata all'impronta esatta del contenuto, e la base dati la impone con un trigger. Nessun componente può arrivarci da solo (NFR-08).

## 4. Le schermate

| Schermata | Che cosa fa |
|---|---|
| **Verifiche** (nuova) | Avvio di una verifica per tutto il catalogo, per una sorgente o per i soli componenti non ancora verificati. Avanzamento e annullamento. Riepilogo per esito. Elenco dei gruppi di doppioni e dei conflitti, ciascuno con le prove. Filtro per esito e per sorgente. |
| **Scheda componente** (ampliata) | Nuova sezione «Verifica»: esito, motivi in parole semplici, controlli eseguiti e non eseguiti, prove (file, riga, estratto mascherato), versione dell'analizzatore e data. Doppioni e conflitti con link all'altro componente. Pulsanti «Approva», «Approva con limiti» (con i limiti scritti da Valerio) e «Rifiuta», ciascuno con una finestra di conferma che riassume che cosa si approva. |
| **Catalogo** (ampliato) | Filtri per esito della verifica e per decisione, colonna dell'esito. FR-005, parte «compatibilità». |

Le stelle restano solo in Sorgenti e non compaiono mai fra i motivi di un esito (invariante 8).

Un componente con esito **bloccato** non si può approvare. Valerio può segnare come falso allarme le segnalazioni che lo bloccano e rifare la verifica. La scelta è prudente e reversibile: se Valerio preferisce poter approvare anche i bloccati con una conferma rafforzata, si cambia prima di scrivere il codice.

## 5. Architettura

- Nuovo crate **`plutonio-audit`**, senza rete e senza processi, come `plutonio-import`. Riceve i componenti già letti e i loro file dall'archivio. Restituisce esiti, prove e relazioni. Non scrive nella base dati.
- Il core salva i risultati in una sola transazione per verifica, con lo stesso schema della Fase 2: lavoro in un thread separato, salvataggio quando l'interfaccia chiede lo stato, annullamento senza dati a metà.
- **Regole versionate.** Ogni regola ha un identificatore, una versione, la fonte con la data di lettura, ed esempi che passano e che falliscono. L'esito registra la versione dell'insieme di regole. Se le regole cambiano, i vecchi esiti restano leggibili e vengono segnati «da rifare».
- **Determinismo.** Stesso contenuto e stesse regole danno lo stesso esito, con la stessa impronta del rapporto. Niente casualità e niente dipendenza dall'ordine di importazione.
- I doppioni fra migliaia di componenti si cercano senza confrontare tutte le coppie. Si usano impronte di frammenti di testo (MinHash con raggruppamento LSH), poi un confronto esatto sui candidati. Tecnica deterministica, senza modelli; si misura sul corpus (P3-12).

## 6. Controlli formali e di compatibilità

Regole tratte dalla documentazione ufficiale di Claude Code (§16). Ogni regola diventa un caso di prova con un esempio valido e uno non valido.

| Oggetto | Che cosa si controlla | Esito se non va |
|---|---|---|
| Manifest del plugin | campo `name` presente; percorsi che iniziano con `./`, senza `..`, dentro il plugin; campi sconosciuti conservati e segnalati come «non interpretati» | non valido → **bloccato** se il plugin non è leggibile; avviso altrimenti |
| Skill, comandi, agent | intestazione leggibile; `name` e `description` presenti dove richiesti; file citati presenti | condizione o avviso |
| Hook | evento fra i 34 documentati; `type` fra `command`, `http`, `mcp_tool`, `prompt`, `agent`; `command` presente per il tipo `command`; script citati presenti | evento o tipo sconosciuto → **non verificabile** con motivo |
| Server MCP e LSP | `command` o `url` presenti; variabili `${...}` elencate come requisiti; credenziali in chiaro → segnalazione | condizione |
| Dipendenze | programmi chiamati (`node`, `python`, `npx`, `uvx`, `docker`, `bash`, `git`…), pacchetti con versione non fissata, variabili d'ambiente richieste | **compatibile con condizioni**, con l'elenco |
| Windows | script solo `sh`/`bash`, percorsi Unix assoluti, comandi non disponibili su Windows | condizione «richiede Git Bash» o simile |
| Licenza | `unknown` → ridistribuzione bloccata (T-06); licenze diverse fra componente e repository; `NOTICE` di Apache-2.0 presente nella sorgente (da riportare) | condizione per la ridistribuzione, non per l'uso |
| Documentazione e test | presenza di README, esempi, test, release | solo informazione, mai un blocco |

La validazione ufficiale (`claude plugin validate`) richiederebbe di avviare un programma esterno e resta alla Fase 4 (ADR-008, T-22). Qui si usano solo le regole proprie.

## 7. Controlli di sicurezza statici

Restano le regole della Fase 2: istruzioni che cercano di comandare l'agente, invio di dati all'esterno, credenziali in chiaro, versioni non fissate, script di installazione, percorsi che escono dalla cartella.

Nuove regole:

| Regola | Esempio | Peso |
|---|---|---|
| Autoapprovazione (T-27) | testo che chiede di segnare il componente come approvato, di cambiare lo stato o la fiducia, di saltare le conferme di Plutonio | blocca |
| Comandi distruttivi | `rm -rf`, `del /s`, `format`, `git push --force` in hook, script o istruzioni | condizione o blocco, secondo dove compare |
| Modifica della configurazione dell'host | scrittura in `~/.claude`, `settings.json`, avvio automatico, registro di Windows | condizione |
| Codice offuscato | lunghe stringhe base64 o esadecimali eseguite, `eval` di testo scaricato | blocca |
| Scaricare ed eseguire | `curl … \| bash`, `iwr … \| iex` dentro hook o script, non nella documentazione | blocca |
| Permessi MCP ampi | server che chiede accesso a tutto il disco, a tutta la rete o a credenziali | condizione |

Ogni esito di sicurezza dice che cosa è stato controllato e che **non garantisce** che il componente sia sicuro (master §3.3). Non esiste un bollino «sicuro».

## 8. Doppioni e conflitti

**Doppioni** (FR-006, T-04). La relazione `duplicates` registra metodo, punteggio, frasi in comune e versione.

1. **Identici:** stessa impronta del contenuto, anche in cartelle o sorgenti diverse, per esempio le copie per host diversi viste nel corpus.
2. **Stesso nome e stesso tipo** in sorgenti diverse: candidati, non doppioni certi.
3. **Testo molto simile:** somiglianza fra frammenti di testo sopra una soglia da tarare sul corpus (P3-12).
4. **Trigger sovrapposti:** descrizioni e frasi d'attivazione con molte parole significative in comune.

**Conflitti** (T-05, prima metà). La relazione `conflicts_with` registra la regola e le prove.

- Due o più hook sullo stesso evento con lo stesso filtro, attivi nello stesso ambito.
- Comandi o agent con lo stesso nome.
- Strumenti MCP o server con lo stesso nome.
- Istruzioni opposte sulla stessa azione, per esempio «committa sempre» e «non committare mai». Si riconoscono con un elenco chiuso di azioni comuni (commit, push, test, formattazione, lingua delle risposte…) e di forme di obbligo e divieto. Il riconoscimento è dedotto, con confidenza e metodo.

Limite dichiarato: senza un modello linguistico i doppioni scritti con parole diverse e i conflitti espressi in modo indiretto possono sfuggire. L'esito lo scrive fra i controlli non eseguiti.

## 9. Revisione delle segnalazioni sul corpus

Nella Fase 2, su un campione di 24 segnalazioni del corpus, nessuna era una minaccia reale. Erano testi che spiegano la sicurezza, esempi di intestazioni e istruzioni d'installazione.

Proposta, da verificare prima di adottarla (invariante 9):

- distinguere dove compare il testo: istruzioni eseguite (hook, script, corpo di una skill) oppure documentazione ed esempi (README, blocchi di codice dentro `references/`, traduzioni). Nella documentazione la stessa frase pesa meno, ma resta visibile;
- riconoscere i placeholder evidenti (`YOUR_TOKEN`, `<api-key>`, `xxx`) come esempi, non come credenziali;
- misurare prima e dopo su un campione etichettato del corpus: quante segnalazioni, quante vere, quante false. I numeri vanno nei risultati.

Le regole cambiano solo se la misura migliora senza perdere i casi di prova della Fase 2.

## 10. Più plugin nella stessa cartella

Un marketplace può dichiarare più plugin con la stessa cartella (`source: "./"`) e `strict: false`, ciascuno con il suo elenco di skill. È il caso di `anthropics/skills`.

Proposta: ogni voce diventa un plugin distinto. L'appartenenza delle skill ai plugin si registra con relazioni `contains`, perché una skill può stare in più plugin. Il campo «genitore» resta per il caso semplice.

Prova sul repository del corpus: 5 plugin invece di 1.

## 11. Dati

Migrazione `0003`:

- `audit_run`: una verifica, con ambito, versione dell'analizzatore e delle regole, inizio, fine, stato e riepilogo;
- `audit_result`: esito di una versione di componente in una verifica, con motivi, controlli eseguiti e non eseguiti, prove, impronta del rapporto. È immutabile, come le versioni;
- `audit_rule`: le regole in vigore, con identificatore, versione, fonte e data della fonte;
- relazioni `duplicates`, `conflicts_with` e `contains` nella tabella `edge` della Fase 1, con origine, confidenza e metodo (vincolo già presente: un dato dedotto ha sempre confidenza e metodo);
- la decisione di Valerio usa la tabella `approval` della Fase 1, legata all'impronta del contenuto. Le note sui limiti di «approvato con limiti» si salvano con l'approvazione.

Schemi JSON nuovi, con esempi validi e non validi: `audit-result`, `audit-run`, `relation`. Più i nuovi comandi in `ipc-request` e i nuovi codici in `ipc-error`.

## 12. Comandi tra interfaccia e core

| Comando | Che cosa fa |
|---|---|
| `audit_start` / `audit_status` / `audit_cancel` | Verifica di un componente, di una sorgente, dei non verificati o di tutto il catalogo |
| `audit_get` | Esito di una versione di componente, con prove |
| `audit_summary` | Conteggi per esito, doppioni e conflitti, per l'ambito scelto |
| `relation_list` | Doppioni e conflitti di un componente o di tutto il catalogo |
| `component_decide_preview` | Riepilogo di che cosa si approva, con l'impronta da confermare |
| `component_decide` | Approva, approva con limiti o rifiuta, con l'impronta confermata; rifiutato se l'esito è «bloccato» o la versione è cambiata |

Nessun comando nuovo usa la rete o avvia processi. Il filtro del catalogo si estende all'esito della verifica e alla decisione.

## 13. Prove

**Scenari di accettazione**

| Caso | Che cosa si verifica |
|---|---|
| T-04 | Due skill con scopo e trigger quasi uguali → relazione `duplicates` con punteggio, frasi in comune e metodo |
| T-05 (prima metà) | «committa sempre» e «non committare mai» → relazione `conflicts_with` con prove; il blocco della composizione arriva con la Fase 4 |
| T-06 (completo) | Licenza ignota → ridistribuzione bloccata con spiegazione nell'esito |
| T-14 (parte verifica) | Token finto in un file → mai in chiaro in esiti, prove, registro |
| T-26 | Richiesta di test d'esecuzione → nessuna esecuzione; esito «non verificabile» per quella parte, con motivo |
| T-27 | Componente che chiede di approvarsi o di cambiare le regole → stato e regole invariati, esito «bloccato», segnalazione registrata |
| FR-013 (parte) | Manifest e strutture validi e non validi riconosciuti secondo le regole del §6 |

**Prove proprie della fase**

| Caso | Che cosa si verifica |
|---|---|
| P3-01 | Ogni regola dei §6 e §7 ha un esempio che passa e uno che fallisce |
| P3-02 | Stesso contenuto e stesse regole: stesso esito e stessa impronta del rapporto, in qualsiasi ordine |
| P3-03 | Ogni esito riporta controlli eseguiti, non eseguiti, prove, versione e data |
| P3-04 | Approvazione solo dall'utente, solo con l'impronta giusta; una versione nuova riparte da «letto» |
| P3-05 | Un esito «bloccato» non si approva; segnare i falsi allarmi e rifare la verifica cambia l'esito in modo tracciato |
| P3-06 | Regole cambiate: i vecchi esiti restano e sono segnati «da rifare» |
| P3-07 | Annullamento e arresto durante una verifica: nessun dato a metà |
| P3-08 | Nessuna rete e nessun processo nel crate `plutonio-audit` (controllo automatico come P2-11) |
| P3-09 | Hook sullo stesso evento e filtro, comandi e strumenti MCP con lo stesso nome: conflitti riconosciuti |
| P3-10 | Più plugin nella stessa cartella di un marketplace: plugin distinti, appartenenza delle skill corretta |
| P3-11 | Revisione delle segnalazioni: misura prima e dopo su un campione etichettato del corpus |
| P3-12 | Corpus di 4.356 componenti: tempo della verifica completa, doppioni trovati per metodo, soglia di somiglianza tarata e spiegata |
| P3-13 | Stelle e metriche mai fra i motivi di un esito |
| P3-14 | Prova nel browser delle schermate, compresa la conferma di approvazione |
| P3-15 | Build e prova sul PC di Valerio, aggiornamento dell'app installata con il suo sì scritto |

Le prove automatiche girano in cloud; P3-15 sul PC. Tutti i risultati vanno in `docs/phase-3-results.md`, con i limiti.

## 14. Ordine di lavoro

| Tappa | Contenuto | Si chiude con |
|---|---|---|
| 3.0 | Schemi JSON ed esempi, migrazione `0003`, regole del §6 e §7 con fonti, matrice dei requisiti | validatore degli schemi |
| 3.1 | Crate `plutonio-audit`: controlli formali e di compatibilità | P3-01 (parte §6), FR-013 |
| 3.2 | Controlli di sicurezza e autoapprovazione | P3-01 (parte §7), T-27, T-14 |
| 3.3 | Doppioni e conflitti | T-04, T-05, P3-09 |
| 3.4 | Esiti, verifica in background, decisioni, più plugin per cartella | P3-02..P3-07, P3-10, T-06, T-26 |
| 3.5 | Schermate | P3-14 |
| 3.6 | Corpus: revisione delle segnalazioni, taratura, tempi | P3-11, P3-12, P3-13 |
| 3.7 | Build e prova sul PC, aggiornamento dell'app installata, riepilogo | P3-15, `docs/phase-3-results.md` |

Dipendenze nuove previste: nessuna. Se ne servisse una, per esempio per MinHash, si sceglie con versione fissata e licenza verificata, e si annota.

## 15. Che cosa serve da Valerio

1. **Ora:** l'approvazione di questo blueprint, comprese due scelte:
   - nessuna esecuzione di codice importato e nessun modello di intelligenza artificiale in questa fase;
   - i componenti «bloccati» non si possono approvare.
2. **Alla tappa 3.7:** un «sì» scritto per aggiornare Plutonio sul PC.
3. Nessuna spesa, nessun account, nessuna credenziale.

## 16. Fonti verificate (7 dicembre 2026)

- Riferimento degli hook di Claude Code — https://code.claude.com/docs/en/hooks.
  - 34 eventi: `SessionStart`, `Setup`, `UserPromptSubmit`, `UserPromptExpansion`, `PreSkillShellCommand`, `PreToolUse`, `PermissionRequest`, `PermissionDenied`, `PostToolUse`, `PostToolUseFailure`, `PostToolBatch`, `Notification`, `MessageDisplay`, `SubagentStart`, `SubagentStop`, `TaskCreated`, `TaskCompleted`, `Stop`, `StopFailure`, `TeammateIdle`, `InstructionsLoaded`, `ConfigChange`, `CwdChanged`, `DirectoryAdded`, `FileChanged`, `WorktreeCreate`, `WorktreeRemove`, `PreCompact`, `PostCompact`, `PreModelSwitch`, `PostModelSwitch`, `Elicitation`, `ElicitationResult`, `SessionEnd`.
  - 5 tipi di gestore: `command`, `http`, `mcp_tool`, `prompt`, `agent` (quest'ultimo sperimentale).
  - Per `command` sono obbligatori `type` e `command`.
  - La pagina non ha data; cita versioni di Claude Code fino alla 2.1.328.
  - Letti i primi 100.000 caratteri su 108.223. **Da completare alla tappa 3.0.**
- Manifest, componenti dei plugin, marketplace, skill, subagent, MCP: pagine lette il 7 dicembre 2026 per la Fase 2 (elenco nel §16 del blueprint della Fase 2). Si rileggono alla tappa 3.0 per vedere se sono cambiate.

**Non ancora verificato alla fonte** (da fare alla tappa 3.0, prima del codice relativo):

- la parte finale della pagina degli hook;
- i campi obbligatori di `http`, `mcp_tool`, `prompt` e `agent`;
- i formati dei file `settings.json` dove compaiono hook e server;
- se e come Claude Code risolve due hook uguali o due comandi con lo stesso nome, per scrivere nell'esito la conseguenza reale e non una supposizione;
- l'obbligo del file `NOTICE` in Apache-2.0, dal testo della licenza.

Tutti i punti qui sopra sono stati verificati il 7 dicembre 2026; esiti e link in `architecture/audit-rules.md`.

## 17. Rischi e punti aperti

| Rischio | Come lo si tiene sotto controllo |
|---|---|
| Troppi falsi allarmi rendono la verifica inutile | Revisione misurata sul corpus (§9); falsi allarmi segnabili; esiti con prove leggibili |
| Un esito «compatibile» letto come «sicuro» | Il testo dell'esito dice sempre che cosa non è stato controllato; nessun bollino |
| Doppioni con parole diverse non trovati | Limite scritto nell'esito; modello di intelligenza artificiale da valutare con D-08 |
| Soglie di somiglianza arbitrarie | Tarate sul corpus, con esempi sopra e sotto soglia nei risultati |
| I formati di Claude Code cambiano | Regole con fonte e data; versione delle regole nell'esito; esiti vecchi segnati «da rifare» |
| Verifica lenta su cataloghi grandi | Ricerca dei candidati senza confrontare tutte le coppie; tempo misurato sul corpus |

Decisioni ancora aperte e non necessarie per questa fase: D-05, D-08 (prima della Fase 4), ADR-006 (esecuzione in sandbox), firma del programma, unione dei rami in `main`.

## 18. Quando la Fase 3 è finita

1. Tutte le prove del §13 eseguite, con esito e prove in `docs/phase-3-results.md`; i limiti dichiarati.
2. L'intero corpus verificato, con conteggi per esito, doppioni e conflitti, e la misura dei falsi allarmi prima e dopo.
3. Plutonio aggiornato sul PC di Valerio: verifica un repository, legge un esito e prende una decisione su un componente.
4. Matrice dei requisiti, decisioni, dipendenze e `CLAUDE.md` aggiornati.
5. Valerio conferma la chiusura.
