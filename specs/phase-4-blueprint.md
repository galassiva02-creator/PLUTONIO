# Blueprint della Fase 4 — Builder conversazionale, Plugin Factory e adapter Claude Code

**Stato:** approvato da Valerio il 7 dicembre 2026 (D-21) · **Data:** 7 dicembre 2026
**Fonti:** master v0.3 (§3.2, §3.2.1–§3.2.3, Fase 4 del §10, §11 punti 8–9, scenari 7–8 e 13–14), `docs/requirements-matrix.md` (U-03, U-08, U-10, U-11, FR-007, FR-011, FR-012, FR-013, NFR-10), `specs/acceptance-criteria.md` (T-05, T-07, T-08, T-09, T-13, T-14, T-18, T-22), `architecture/adapter-contract.md`, `architecture/audit-rules.md`, `docs/architecture-options.md` §7, `memory/decisions.md` (D-08, ADR-005, ADR-006, ADR-008, ADR-009), documentazione ufficiale di Claude Code letta il 7 dicembre 2026 (§13).

Finché questo documento non è approvato non si scrive codice della Fase 4 (invariante 1).

## 1. Che cosa si ottiene alla fine della Fase 4

Oggi Plutonio importa, cataloga e verifica i componenti, e Valerio decide quali approvare. Alla fine della Fase 4 Valerio potrà:

1. aprire il **Builder** e scrivere con parole sue che cosa gli serve, per esempio «mi serve qualcosa che controlli un progetto e mi dica cosa migliorare»;
2. rispondere solo alle **domande necessarie**, una alla volta, in italiano semplice; a ogni domanda può rispondere «non lo so, scegli tu»;
3. leggere un **riepilogo** di che cosa verrà creato, di che cosa saprà fare, di quali componenti già approvati riusa, delle scelte prese al suo posto e dei limiti;
4. ottenere un **plugin di Claude Code** costruito da Plutonio, verificato con le regole della Fase 3 e con il comando ufficiale `claude plugin validate`, e provato in un profilo di Claude Code separato da quello vero;
5. **salvarlo nel catalogo** come componente di Plutonio, con provenienza «generato», e **esportarlo** in una cartella a scelta.

Criterio d'uscita del master: *l'utente descrive un bisogno in linguaggio naturale e Plutonio genera un componente o plugin Claude Code verificato, senza richiedere interventi tecnici manuali.*

L'installazione nel Claude Code vero di Valerio, con anteprima, backup e rollback, è la Fase 5 (FR-008, FR-009): in questa fase il plugin si prova solo nel profilo separato.

## 2. La scelta D-08 e come si usa Claude Code

Valerio ha scelto il 7 dicembre 2026 «Claude Code che hai già» (D-08): il Builder usa il Claude Code installato sul PC, con l'abbonamento Claude di Valerio, tramite la modalità non interattiva `claude -p`. Nessuna chiave da custodire, nessuna spesa nuova; l'uso consuma i limiti dell'abbonamento, condivisi con Claude e Claude Code (fonti in `docs/architecture-options.md` §7.2).

Per farlo bisogna togliere, **solo per il comando `claude`**, il limite «nessun processo esterno» delle fasi precedenti. Il blueprint lo propone con queste regole:

| Regola | Perché |
|---|---|
| Si avvia solo l'eseguibile `claude` trovato sul PC, con un elenco fisso di argomenti, senza passare da una shell | Niente comandi composti, niente iniezioni di testo nella riga di comando |
| La richiesta arriva a Claude dallo standard input, non dalla riga di comando | La riga di comando ha limiti di lunghezza e finisce nei registri del sistema |
| Cartella di lavoro: una cartella vuota creata da Plutonio per ogni sessione | Senza `--bare`, `claude -p` carica hook e server MCP della cartella in cui gira (fonte §13); una cartella vuota non ne ha |
| `--tools ""` e `--disallowedTools "mcp__*"` | Claude non ha strumenti: non legge, non scrive, non esegue nulla sul PC. Risponde solo con testo |
| `--permission-mode dontAsk` | Qualunque azione che chiederebbe un permesso viene negata |
| `--strict-mcp-config` senza `--mcp-config` | Nessun server MCP |
| `--disable-slash-commands` | Nessuna skill o comando dell'utente entra nella sessione |
| `--setting-sources ""` (aggiunto alla tappa 4.0) | Le impostazioni e gli hook dell'utente non vengono caricati: provato in cloud il 7 dicembre 2026, senza questo argomento gli hook dell'utente partono (`docs/phase-4-results.md`) |
| `--system-prompt-file` con le istruzioni di Plutonio | Le istruzioni sono quelle del Builder, non quelle predefinite di Claude Code |
| `--output-format json` e `--json-schema` | La risposta deve rispettare uno schema; se manca `structured_output` la risposta è scartata (fonte §13) |
| `--no-session-persistence` | Le conversazioni del Builder non restano nella cronologia di Claude Code; le conserva Plutonio |
| `--model` scelto da Plutonio, predefinito `sonnet` | Equilibrio fra qualità e consumo dei limiti; Valerio può cambiarlo nelle impostazioni |
| La variabile `ANTHROPIC_API_KEY` non viene passata al processo | Se presente, Claude Code userebbe la chiave e si pagherebbe a consumo (fonte §13), contro la scelta D-08 |
| Prima di partire: `claude -v` e `claude auth status` | Versione e tipo di accesso; se l'accesso non è l'abbonamento (`authMethod` diverso da `claude.ai`) Plutonio si ferma e lo spiega |
| Tempo massimo per chiamata e numero massimo di chiamate per sessione | Una sessione bloccata o un ciclo non consumano i limiti all'infinito |

Restano due punti da provare dal vero alla tappa 4.0, prima del codice (§13): se gli hook dell'utente in `~/.claude/settings.json` partono comunque, e se `--setting-sources` o `--restricted` li escludono senza perdere l'accesso con l'abbonamento. Se non si possono escludere, lo si scrive nel riepilogo della sessione e lo si dice a Valerio prima di attivare il Builder.

Tutto passa da un'interfaccia `ModelProvider`, così più avanti si può aggiungere la chiave API (opzione b) senza rifare il Builder. Nelle prove in cloud si usa un `claude` finto, che risponde con risposte registrate: le prove non consumano l'abbonamento di nessuno.

**Dati che escono dal PC.** Il testo della richiesta, le risposte di Valerio e le descrizioni dei componenti candidati vengono mandati a Claude. Il primo uso del Builder chiede il consenso con una spiegazione chiara; il consenso si può ritirare. Prima di ogni invio Plutonio cerca segreti nel testo con le regole della Fase 3 e li maschera (T-14). Il codice dei componenti importati non viene mandato, solo nome, descrizione e capacità dichiarate.

## 3. Dentro e fuori

**Dentro**

- Builder conversazionale (§4): domande minime e adattive, «non lo so, scegli tu», specifica strutturata salvata.
- Scelta della modalità del master §3.2.2, motivata: trova (esiste già un componente approvato), configura, componi, crea da zero, ibrida.
- Ricerca dei candidati nel catalogo **senza modello**, con la ricerca testuale già esistente; il modello legge solo i candidati trovati e spiega quali usare.
- Generazione dei soli componenti **che non eseguono codice**: skill, agent e comandi (adapter-contract §2). Il plugin generato non contiene hook, server MCP o LSP, monitor, `bin/`, workflow o script.
- Composizione con componenti del catalogo **approvati** (decisione «approva» o «approva con limiti»), rispettando i limiti scritti da Valerio.
- Blocco della composizione di componenti in conflitto (seconda metà di T-05, rinviata dalla Fase 3).
- Licenze nella composizione: un componente con licenza ignota o che non permette la ridistribuzione non viene copiato nel pacchetto; il Builder lo dice e propone di generare al suo posto.
- Verifica del risultato: schemi di Plutonio, regole della Fase 3 applicate al plugin generato, poi `claude plugin validate` (T-22). Il plugin generato non è approvato in automatico: passa dalla decisione di Valerio come ogni componente (D-19).
- Prova nel profilo separato: `CLAUDE_CONFIG_DIR` puntata a una cartella temporanea, marketplace locale di Plutonio, `claude plugin install` e `claude plugin list --json` (T-09, già provato nella Fase 0 su Linux e Windows). Il profilo vero di Valerio non cambia.
- Adapter Claude Code, parte di questa fase: `detect_runtime`, `validate_component`, `plan_install` (solo anteprima), `stage_install` nel profilo separato (adapter-contract §4).
- Salvataggio del pacchetto nel catalogo come componente generato, con versione, file, hash, specifica e trascrizione da cui nasce. Il pacchetto si può sempre rigenerare dal modello di Plutonio (master §3.2.3).
- Esportazione del plugin in una cartella scelta da Valerio.
- Schermata nuova «Builder» e schermata del pacchetto generato (§5).

**Fuori** (fasi successive)

- Installare nel Claude Code vero, aggiornare, disattivare, rimuovere, rollback: Fase 5.
- Generare hook, server MCP, script o qualunque cosa che esegua codice: richiede l'esecuzione in sandbox (ADR-006), non prevista nell'MVP.
- Provare se Claude *usa* davvero la skill in una conversazione: richiederebbe sessioni vere nel profilo separato, con accesso; il controllo resta strutturale (adapter-contract §4, limite di `health_check`). Il risultato lo dice.
- Confronto di significato per i doppioni con il modello (ADR-009): possibile ora che c'è un modello, ma non serve all'uscita della Fase 4. Si propone dopo, con misure.
- Chiave API, modelli locali, altri runtime.
- Varianti del pacchetto per runtime diversi da Claude Code.

## 4. Come funziona il Builder

```
richiesta di Valerio
   → [1] capire: obiettivo, risultato atteso, vincoli         (modello)
   → [2] domande mancanti, una alla volta, max 5               (modello + regole)
   → [3] specifica strutturata, schema build_spec              (modello, poi validata)
   → [4] candidati dal catalogo, solo approvati                (Plutonio, senza modello)
   → [5] piano: modalità, riusi, parti da generare             (modello, poi controllato)
   → [6] riepilogo e conferma di Valerio
   → [7] generazione dei file                                  (modello, poi validata)
   → [8] verifica: schemi, regole Fase 3, claude plugin validate, profilo separato
   → [9] risultato: pronto / con limiti / non riuscito, con le prove
```

- Ogni passo con il modello ha uno schema JSON di risposta. Una risposta fuori schema viene riprovata una volta, poi la sessione si ferma con un errore leggibile.
- Le domande sono solo funzionali (che cosa, per chi, quando, che cosa non deve fare). Le scelte tecniche, come nomi di file, struttura, campi dell'intestazione, le prende Plutonio e le scrive fra le **assunzioni** del riepilogo (T-08). Una domanda tecnica che arrivasse dal modello viene scartata da un controllo di Plutonio e sostituita da una scelta predefinita.
- «Non lo so, scegli tu» produce una scelta reversibile e sicura, registrata come assunzione.
- Il modello non scrive mai direttamente su disco: restituisce testo dentro lo schema; Plutonio costruisce i file, i nomi e i percorsi, li valida e li scrive solo nella propria cartella di staging.
- Il testo dei componenti del catalogo passato al modello è delimitato e marcato come dato non attendibile; anche se contenesse istruzioni (T-13), il modello non ha strumenti con cui agire, e il risultato passa comunque dalla verifica.
- La sessione si può interrompere e riprendere; ogni passo è salvato.

## 5. Le schermate

| Schermata | Contenuto |
|---|---|
| **Builder** (nuova) | Conversazione; un campo per scrivere; risposte rapide alle domande, sempre con «non lo so, scegli tu»; stato del passo in corso; pulsante per fermare |
| **Riepilogo** (dentro il Builder) | Che cosa verrà creato, in parole semplici; componenti riusati con il loro esito di verifica; parti da generare; assunzioni; limiti; pulsante «Costruisci» |
| **Pacchetto generato** | Esito della verifica, file prodotti (leggibili, non modificabili in questa fase), prova nel profilo separato, pulsanti «Salva nel catalogo» ed «Esporta» |
| **Impostazioni** (ampliata) | Claude Code trovato, versione, tipo di accesso; consenso all'invio dei dati; modello usato |
| **Catalogo e scheda** (ampliati) | Provenienza «generato da Plutonio» con collegamento alla sessione |

Se Claude Code non c'è, non ha l'accesso o la versione è troppo vecchia, il Builder lo dice e non finge di funzionare (NFR-10, T-18).

## 6. Architettura

- Nuovo crate `plutonio-model`: interfaccia `ModelProvider`, implementazione `ClaudeCodeProvider` (unico punto dell'app che avvia un processo esterno) e `ScriptedProvider` per le prove.
- Nuovo crate `plutonio-builder`: macchina a stati della sessione, schemi delle risposte, controlli sulle domande, ricerca dei candidati, composizione, generazione dei file dal modello di Plutonio.
- `plutonio-audit` riusato sul pacchetto generato, senza cambiare le regole.
- Adapter Claude Code: nel crate `plutonio-adapter-claude` (nuovo), che avvia `claude plugin validate`, `claude plugin marketplace add`, `claude plugin install` e `claude plugin list --json` solo con `CLAUDE_CONFIG_DIR` del profilo separato. Usa lo stesso lanciatore di `plutonio-model`, con elenco chiuso di sottocomandi.
- `plutonio-fetch` resta l'unico con rete propria; Plutonio non apre connessioni verso Anthropic: è Claude Code a farlo.

## 7. Che cosa produce la generazione

Per ogni pacchetto (master §3.2.3, ristretto ai componenti senza codice):

- `.claude-plugin/plugin.json` con `name`, `version`, `description`, autore «generato con Plutonio»;
- `skills/<nome>/SKILL.md`, `agents/<nome>.md`, `commands/<nome>.md` secondo i campi documentati (audit-rules, SKILLS e AGENTS);
- `README.md` con scopo, esempi d'uso, limiti e componenti riusati con fonte, versione e licenza;
- per ogni componente riusato: i file originali al commit fissato, più le attribuzioni richieste dalla licenza (`NOTICE` per Apache-2.0);
- `plutonio.json` con la provenienza di ogni file: originale, derivato o generato;
- casi d'esempio (richiesta → comportamento atteso) scritti nel README; non sono test eseguibili, e il risultato lo dice.

Nomi unici con prefisso stabile, per evitare collisioni con plugin già presenti (adapter-contract §4, rischio 4).

## 8. Dati

Migrazione `0004`, senza toccare i dati esistenti:

- `builder_session`: stato, richiesta iniziale, modello, versione di Claude Code, date;
- `builder_turn`: domanda, risposta, chi ha deciso (Valerio o assunzione), testo inviato al modello già mascherato;
- `build_spec`: specifica validata, collegata alla sessione;
- `build_plan`: modalità, componenti riusati con versione, parti da generare;
- `generated_package`: file, hash, esito della verifica, collegamento a `component_version` quando salvato nel catalogo;
- `model_call`: durata, esito, costo stimato da Claude Code (`total_cost_usd`, solo informativo con l'abbonamento).

Schemi JSON nuovi in `architecture/schemas/`: `build-spec`, `build-plan`, `builder-question`, `generated-file-set`, `model-call`, con esempi validi e non validi.

## 9. Prove

| ID | Che cosa prova | Dove |
|---|---|---|
| P4-01 | Il lanciatore avvia solo `claude`, senza shell, con gli argomenti del §2, cartella vuota, senza `ANTHROPIC_API_KEY` | cloud, con `claude` finto che registra argomenti e ambiente |
| P4-02 | Claude Code assente, senza accesso, accesso con chiave API, versione vecchia: messaggio onesto, nessun invio (T-18) | cloud |
| P4-03 | Risposta fuori schema, risposta vuota, tempo scaduto, troppe chiamate: errore leggibile, sessione salvata | cloud |
| P4-04 | T-07: richiesta naturale, al massimo le domande necessarie, una alla volta, specifica salvata, proposta motivata | cloud con risposte registrate; PC con Claude vero |
| P4-05 | T-08: «non lo so, scegli tu» produce un'assunzione, nessuna domanda tecnica | cloud; PC |
| P4-06 | Le domande tecniche proposte dal modello vengono scartate | cloud |
| P4-07 | Solo componenti approvati fra i candidati; i limiti di «approva con limiti» rispettati | cloud |
| P4-08 | T-05, seconda metà: due componenti in conflitto non si compongono | cloud |
| P4-09 | Licenza ignota o non ridistribuibile: il componente non viene copiato; `NOTICE` incluso quando serve | cloud |
| P4-10 | T-13: un componente del catalogo con istruzioni malevole non cambia il comportamento del Builder; nessuna azione | cloud; PC |
| P4-11 | T-14: un token finto nella richiesta e in un componente non arriva al modello, né nei registri, né nel pacchetto | cloud |
| P4-12 | Il pacchetto generato non contiene file eseguibili né tipi non ammessi | cloud |
| P4-13 | T-22: schemi di Plutonio e regole della Fase 3 sul pacchetto, poi `claude plugin validate` senza errori; senza Claude Code: «non verificato» | cloud (Claude Code 2.1.337 presente) e PC |
| P4-14 | T-09 nel profilo separato: installazione, `claude plugin list --json` lo elenca, il profilo vero resta identico (hash) | cloud e PC |
| P4-15 | Il pacchetto si rigenera identico dal modello di Plutonio | cloud |
| P4-16 | Salvataggio nel catalogo con provenienza «generato»; non risulta approvato finché Valerio non decide | cloud |
| P4-17 | Interfaccia: sessione completa nel browser con `claude` finto | cloud, e2e |
| P4-18 | Prova vera sul PC: 5 richieste diverse scritte come le scriverebbe Valerio, con Claude Code e il suo abbonamento; per ciascuna numero di domande, tempo, esito della verifica, costo stimato | PC, con il sì di Valerio |
| P4-19 | Build, aggiornamento di Plutonio sul PC con i dati conservati | PC, con il sì di Valerio |

Le risposte registrate per le prove in cloud vengono da sessioni vere fatte alla tappa 4.0 sul PC, con il sì di Valerio, e sono salvate nel repository senza dati personali.

## 10. Ordine di lavoro

| Tappa | Contenuto | Si chiude con |
|---|---|---|
| 4.0 | Rilettura delle pagine ufficiali (skill, agent, plugin, CLI); prova dei punti aperti del §13 sul PC (hook dell'utente, `--setting-sources`, `--restricted`, `claude -p` su Windows); registrazione di risposte vere; schemi ed esempi; migrazione `0004` | validatore degli schemi; esito delle prove scritto |
| 4.1 | `plutonio-model`: lanciatore, `ClaudeCodeProvider`, `ScriptedProvider`, controlli di avvio | P4-01, P4-02, P4-03 |
| 4.2 | `plutonio-builder`: sessione, domande, specifica, assunzioni | P4-04, P4-05, P4-06, P4-11 |
| 4.3 | Candidati, piano, composizione, licenze, conflitti | P4-07, P4-08, P4-09, P4-10 |
| 4.4 | Generazione e verifica del pacchetto; adapter nel profilo separato | P4-12..P4-16 |
| 4.5 | Schermate | P4-17 |
| 4.6 | Prova vera sul PC | P4-18 |
| 4.7 | Build, aggiornamento sul PC, riepilogo in `docs/phase-4-results.md` | P4-19 |

Dipendenze nuove previste: nessuna per l'avvio del processo (libreria standard di Rust). Se ne servisse una, si sceglie con versione fissata e licenza verificata, e si annota in `docs/dependencies.md`.

## 11. Che cosa serve da Valerio

1. **Ora:** l'approvazione di questo blueprint, comprese quattro scelte:
   - Plutonio può avviare **solo** il comando `claude`, con le regole del §2;
   - il Builder genera solo skill, agent e comandi, nulla che esegua codice;
   - in questa fase il plugin si prova nel profilo separato e si esporta; l'installazione nel Claude Code vero arriva con la Fase 5;
   - il testo delle richieste e le descrizioni dei componenti vengono mandati a Claude con il suo abbonamento, dopo un consenso dato nell'app.
2. **Alle tappe 4.0 e 4.6:** un «sì» scritto per le prove sul PC che usano Claude Code con il suo abbonamento. Consumano parte dei suoi limiti; Plutonio le tiene brevi.
3. **Alla tappa 4.7:** un «sì» scritto per aggiornare Plutonio sul PC.
4. Nessuna spesa nuova, nessun account nuovo, nessuna credenziale letta o salvata da Plutonio.

## 12. Rischi e punti aperti

| Rischio | Come lo si tiene sotto controllo |
|---|---|
| Hook dell'utente che partono quando Plutonio avvia `claude -p` | Prova alla tappa 4.0; se non si escludono, lo si dichiara prima di attivare il Builder |
| Il formato o i flag di Claude Code cambiano | Versione minima controllata all'avvio; prove del lanciatore; argomenti in un solo punto del codice |
| Uso dei limiti dell'abbonamento | Numero di chiamate e tempo per sessione limitati; consumo stimato mostrato; modello predefinito `sonnet` |
| Le condizioni d'uso dell'abbonamento con app di terzi cambiano | La pagina ufficiale (§13) è riletta alla tappa 4.0 e prima della chiusura; `ModelProvider` permette di passare alla chiave API |
| Il modello inventa campi, nomi o capacità | Schemi di risposta, file costruiti da Plutonio, verifica della Fase 3 e comando ufficiale sul risultato |
| Testo malevolo nei componenti del catalogo | Il modello non ha strumenti; testo delimitato come dato; verifica del risultato; solo componenti approvati |
| Un plugin «valido» che poi Claude non usa bene | Il risultato dice che la prova è strutturale; prova d'uso vero da valutare in Fase 5 |
| Qualità delle domande e del piano | Prova vera P4-18 su 5 richieste, con misure; correzioni proposte, non regole permanenti da un solo errore (invariante 9) |

Decisioni ancora aperte e non necessarie per questa fase: D-05, ADR-006 (esecuzione in sandbox), ADR-009 (doppioni con il modello), firma del programma, unione dei rami in `main`.

## 13. Fonti verificate (7 dicembre 2026)

- Modalità non interattiva — https://code.claude.com/docs/en/headless: `--output-format json`, `--json-schema` con risultato in `structured_output` che può mancare; senza `--bare` vengono caricati hook e `.mcp.json` della cartella anche se mai approvata; `--bare` non usa l'accesso dell'abbonamento; dalla v2.1.302 `-p` parte in modalità manuale; `--permission-mode dontAsk`; `total_cost_usd` è una stima lato client.
- Riferimento della riga di comando — https://code.claude.com/docs/en/cli-reference: `--tools ""` disattiva tutti gli strumenti integrati e non tocca quelli MCP; `--disallowedTools "mcp__*"` toglie gli strumenti MCP; `--strict-mcp-config`; `--disable-slash-commands`; `--system-prompt-file`; `--no-session-persistence`; `--model` con alias `sonnet`, `opus`, `haiku`, `fable`; `--max-turns`; `--setting-sources`; `--restricted`; `claude -v`; `claude auth status` in JSON con `authMethod` (`none`, `claude.ai`, `oauth_token`, `api_key`, `api_key_helper`, `third_party`), codice d'uscita 0 se l'accesso c'è.
- Abbonamento — https://support.claude.com/en/articles/15036540-use-the-claude-agent-sdk-with-your-claude-plan e https://support.claude.com/en/articles/11145838-use-claude-code-with-your-pro-or-max-plan: con l'accesso dell'abbonamento `claude -p` consuma i limiti dell'abbonamento; con `ANTHROPIC_API_KEY` impostata Claude Code usa la chiave.
- `claude --help` di Claude Code 2.1.337 (in cloud, 7 dicembre 2026): presenti `--tools`, `--json-schema`, `--no-session-persistence`, `--permission-mode`, `--restricted`, `--setting-sources`, `--strict-mcp-config`, `--disable-slash-commands`.
- Skill, agent, plugin, marketplace, comandi `claude plugin`: fonti del §16 dei blueprint delle Fasi 2 e 3 e `architecture/audit-rules.md`; si rileggono alla tappa 4.0.

**Non ancora verificato** (tappa 4.0, prima del codice relativo): se gli hook di `~/.claude/settings.json` partono con `claude -p` e gli argomenti del §2; effetto di `--setting-sources` e di `--restricted` sull'accesso con l'abbonamento; comportamento su Windows (percorso dell'eseguibile, standard input, codifica UTF-8); versione minima di Claude Code per ciascun argomento usato; versione di Claude Code installata ora sul PC.

## 14. Quando la Fase 4 è finita

1. Tutte le prove del §9 eseguite, con esito e prove in `docs/phase-4-results.md`; i limiti dichiarati.
2. Sul PC di Valerio, da una richiesta in italiano semplice, Plutonio costruisce un plugin verificato, lo prova nel profilo separato e lo salva nel catalogo.
3. Matrice dei requisiti, decisioni, dipendenze e `CLAUDE.md` aggiornati.
4. Valerio conferma la chiusura.
