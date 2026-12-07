# Blueprint della Fase 6 — Orchestratore: dal compito al risultato verificato

**Stato:** approvato da Valerio il 7 dicembre 2026 (D-25) · **Data:** 7 dicembre 2026
**Fonti:** master v0.3 (§3.4 Ecosystem Orchestrator, §3.5 Control Center, §7.1–§7.4, §8.2, §18.1, §23, §28 scenari 13, 14, 17, 18, §29, §30 «Fase 6 — Orchestrator: capability routing, task graph, agent execution, verifica indipendente e audit»), `docs/requirements-matrix.md` (FR-022, FR-014, FR-015, NFR-04, NFR-05, NFR-08, NFR-10, NFR-13), `specs/acceptance-criteria.md` (T-13, T-14, T-17, T-18, T-26, T-27), `architecture/canonical-data-model.md` (Capability, ComponentCapability, segnaposto Workflow/Task/Run e stati di `Run`), `architecture/security-model.md` §3, §5, §8, `docs/phase-4-results.md`, `docs/phase-5-results.md`, documentazione ufficiale di Claude Code e prova dal vero del 7 dicembre 2026 (§13).

Finché questo documento non è approvato non si scrive codice della Fase 6 (invariante 1).

## 1. Che cosa si ottiene alla fine della Fase 6

Oggi Plutonio importa, verifica, costruisce e installa componenti. Ma non li **fa lavorare**: chi li usa è Valerio, aprendo Claude Code. Alla fine della Fase 6 Valerio potrà:

1. scrivere in una nuova schermata **«Compiti»** che cosa gli serve su uno dei suoi progetti, a parole sue (per esempio «analizza questo progetto e preparami una lista di miglioramenti»);
2. ricevere un **piano** in parole semplici: in quali passi Plutonio divide il lavoro, quale componente approvato usa per ogni passo e perché, che cosa potrà fare ogni passo (solo leggere, oppure anche modificare file), quanto consumo dell'abbonamento è stimato, come si annulla;
3. premere **«Avvia»** e seguire i passi mentre lavorano, con il pulsante **«Ferma»** sempre disponibile;
4. vedere per ogni passo **che cosa è stato usato davvero** (strumenti, skill, agent) e un controllo: se un passo ha usato qualcosa che il piano non prevedeva, o ha provato a fare qualcosa che non gli era permesso, Plutonio lo ferma e lo segnala;
5. ricevere un **risultato verificato**: un secondo controllore, indipendente da chi ha lavorato, confronta il risultato con quanto chiesto; l'esito dice «verificato», «non verificato» o «non riuscito», mai «riuscito» se non lo è;
6. se il compito ha prodotto **modifiche ai file** del progetto, vederle prima, una per una, e decidere se **applicarle** (con copia di sicurezza) o scartarle;
7. ritrovare tutto nel **registro**, con le prove.

Criterio d'uscita (master §30 e §10 Fase 5 «Uscita»): *un compito viene scomposto, assegnato a componenti approvati, eseguito entro i permessi e i limiti stabiliti, e verificato in modo indipendente, con prove consultabili.*

## 2. La scelta di fondo: chi lavora e con quali regole

Il lavoro vero lo fa **Claude Code**, quello già installato sul PC di Valerio, con il suo abbonamento (D-08), avviato da Plutonio in modalità non interattiva `claude -p`, come fa già il Builder (ADR-011). Plutonio **non** diventa un altro agente: è il direttore che prepara ogni sessione, decide che cosa può usare, la osserva e la ferma.

Rispetto al Builder c'è una differenza importante: le sessioni del Builder non avevano strumenti e non vedevano file; **le sessioni dei compiti leggono i file del progetto di Valerio** e, se il piano lo prevede, li modificano. Per questo il blueprint propone queste regole, verificate sulla documentazione e in parte dal vero (§13):

| Regola | Perché |
|---|---|
| Ogni passo del piano è **una sessione `claude -p` separata**, avviata senza shell, con argomenti fissi scritti in un solo punto del codice | Come nelle fasi 4 e 5: nessuna riga di comando composta, nessuna iniezione |
| `--restricted`: Claude Code toglie gli strumenti che eseguono comandi o programmi (Bash, PowerShell e simili) e `WebFetch`, limita gli strumenti sui file alle cartelle di lavoro, ignora le impostazioni dell'utente e del progetto | Su Windows Claude Code **non ha la sandbox**: i comandi girerebbero senza isolamento con i permessi di Valerio (fonte §13). Quindi in Fase 6 **nessun passo esegue comandi** (ADR-006 resta valido) |
| `--tools` con l'elenco esatto degli strumenti del passo: `Read, Grep, Glob` per chi legge; in più `Edit, Write` solo per chi modifica; `Skill` e `Agent` solo se il piano usa una skill o un agent | Il passo ha solo ciò che gli serve; la prova del §13 mostra che Claude Code espone esattamente l'elenco chiesto |
| `--permission-mode dontAsk`, `--strict-mcp-config`, `--disallowedTools "mcp__*"`, nessuna ricerca sul web | Ciò che chiederebbe un permesso viene negato; niente server MCP; niente rete dagli agenti |
| `--plugin-dir` con **solo i componenti approvati scelti dal piano**, presi dalla copia fissata nei dati di Plutonio | Il plugin vale **solo per quella sessione**: la configurazione di Claude Code di Valerio non cambia. Si usano solo componenti approvati e senza codice eseguibile, come in Fase 5 |
| `--setting-sources ""` | Gli hook e i plugin installati dall'utente non partono nelle sessioni dei compiti (scoperta della tappa 4.0) |
| **Copia di lavoro**: chi modifica lavora su una copia del progetto nei dati di Plutonio, mai sull'originale; chi legge lavora su una copia in sola lettura o sull'originale con soli strumenti di lettura | Le modifiche si guardano e si applicano solo dopo; se qualcosa va storto l'originale non è mai stato toccato |
| `--max-turns`, `--max-budget-usd`, tempo massimo, dimensione massima della risposta, numero massimo di sessioni contemporanee | Limiti del centro di controllo (master §3.5): un passo bloccato o in un ciclo non consuma l'abbonamento all'infinito |
| `--output-format stream-json --verbose`: Plutonio legge ogni evento mentre accade | Serve al controllo «ha usato gli strumenti giusti?» (§4) e all'avanzamento a schermo |
| La variabile `ANTHROPIC_API_KEY` non viene passata; prima di partire `claude -v` e `claude auth status` | Come nel Builder: si usa l'abbonamento, mai il pagamento a consumo (D-08) |
| `--no-session-persistence` | Le sessioni dei compiti non finiscono nella cronologia di Claude Code; le conserva Plutonio |

**Dati che escono dal PC.** In Fase 6, per la prima volta, il **contenuto dei file del progetto** viene mandato a Claude (master §8 e security-model §5 punto 4: «invio di dati a terzi»). Per ogni progetto Plutonio chiede il consenso la prima volta, spiegando che cosa viene letto; il consenso si può ritirare. File che di solito contengono segreti (per esempio `.env`, chiavi, credenziali) restano **fuori dalla copia di lavoro** e quindi Claude non li vede; l'elenco è nelle impostazioni (§13, punto da verificare).

## 3. Dentro e fuori

**Dentro**

- **Profili di capacità** dei componenti (master §7.1): per ogni componente approvato, che cosa sa fare, che cosa gli serve (per esempio «legge i file del progetto»), che cosa produce, quando usarlo, strumenti dichiarati, permessi. I campi che si ricavano dai file (strumenti degli agent, `allowed-tools` delle skill, tipo) sono **certi**; quelli che il modello deduce dalla descrizione sono **segnati come dedotti** (invariante 7) e Valerio li può correggere. Si calcolano una volta e restano nel catalogo.
- **Scelta delle capacità** (master §7.1, §3.4 punti 4–5): prima una ricerca nel catalogo per profilo (non per parole del nome, master §3.4), poi il modello sceglie fra i candidati con le motivazioni; Plutonio scarta ciò che non è approvato, che ha codice eseguibile, che è in conflitto (Fase 3) o che chiede permessi non concessi.
- **Piano a grafo** (master §7.2): passi con obiettivo, criterio di completamento, ingressi e uscite, componente assegnato, permessi, dipendenze, limiti. Il modello lo propone; Plutonio lo **controlla** (grafo senza cicli, solo componenti ammessi, permessi coerenti, limiti rispettati) e gli dà un'impronta, come il piano d'installazione della Fase 5.
- **Esecuzione** dei passi con le regole del §2: in ordine di dipendenza; i passi solo di lettura possono andare in parallelo (al massimo 2 alla volta, regolabile); i passi che modificano file vanno **uno alla volta** sulla stessa copia di lavoro (master §7.2: risorse condivise serializzate).
- **Guardiano**: il controllo continuo che il passo usi solo ciò che il piano gli concede (§4).
- **Verifica indipendente** (master §3.4 punto 11): per ogni passo con un criterio di completamento, un'altra sessione, con soli strumenti di lettura, senza il ragionamento di chi ha lavorato, controlla il risultato rispetto al criterio. Più i controlli che non richiedono il modello: file cambiati solo dove permesso, nessun segreto nel risultato (regole della Fase 3), formato del risultato.
- **Modifiche ai file**: differenze file per file; «Applica» copia nel progetto vero solo i file cambiati, dopo una copia di sicurezza di quelli che sovrascrive; «Torna indietro» ripristina la copia. Se nel frattempo Valerio ha cambiato lo stesso file nel progetto, Plutonio si ferma e lo dice (come il controllo delle modifiche a mano della Fase 5).
- **Risultato finale** (master §7.4): che cosa è stato fatto, con quali componenti, con quali permessi, che cosa è verificato e che cosa no, consumo stimato, che cosa resta da fare.
- **Centro di controllo** ampliato: limiti di passi, durata, consumo stimato, sessioni contemporanee (master §3.5), consenso per progetto, profilo di autonomia applicato ai compiti (§6).
- **«Ferma»**: interrompe la sessione in corso e quelle in attesa; il compito risulta «annullato» con ciò che è stato fatto fino a lì.
- **Proposta rimasta dalla Fase 5**: il Builder fa crescere la versione quando ricostruisce un plugin già installato (oggi resta sempre 0.1.0, quindi «Aggiorna» non compare mai). Piccola correzione, alla tappa 6.0.

**Fuori** (fasi successive)

- Passi che **eseguono comandi o programmi** (test, build, script): serve una sandbox vera su Windows (ADR-006). Claude Code ha la sandbox solo su macOS, Linux e WSL2 (§13). Si valuterà dopo, con WSL2 o Windows Sandbox, e con il consenso di Valerio per attivarle.
- Accesso a internet per gli agenti (ricerca web, pagine): fuori; il master lo mette fra le azioni sempre con conferma, e un agente che legge pagine web porta il rischio di istruzioni nascoste (minaccia 9).
- Server MCP, hook, connettori a servizi esterni, credenziali: fuori, come in Fase 5.
- Compiti pianificati o ripetuti nel tempo, avviati senza Valerio: fuori (FR-026, Fase 8).
- Lezioni imparate e memoria dei compiti nel Second Brain: in Fase 6 il risultato può solo **proporre** note; salvarle in modo permanente è Fase 7 (master §3.4 punto 13, NFR-12).
- `claude plugin eval` (prove d'uso dei plugin): esegue il plugin e può avviare programmi; resta fuori, si rivaluta con la sandbox.
- Altri runtime (Fase 8).

## 4. Il guardiano: «usa gli strumenti giusti e rispetta i permessi»

È la parte che risponde all'ultima riga dello scopo di Plutonio. Tre controlli, uno prima, uno durante, uno dopo ogni sessione:

1. **All'avvio**: il primo evento di Claude Code (`system/init`) elenca strumenti, plugin, skill, agent e server MCP della sessione (§13). Plutonio lo confronta con il piano: strumenti esattamente quelli concessi, plugin solo quelli scelti (più quelli interni di Claude Code, elencati e riconosciuti), nessun server MCP, nessun errore di caricamento. Se qualcosa non torna, la sessione viene chiusa prima che lavori.
2. **Durante**: ogni uso di uno strumento, di una skill o di un agent arriva come evento. Plutonio controlla: strumento concesso? file dentro la cartella di lavoro? skill o agent previsti dal piano? Un uso non previsto ferma il passo («fuori piano») e lo registra. I permessi negati da Claude Code (`permission_denials`) sono registrati e mostrati.
3. **Alla fine**: confronto dei file della copia di lavoro prima e dopo (impronte): cambiati solo dove il passo poteva scrivere; per i passi di sola lettura nessun cambiamento. Consumo, numero di turni e durata entro i limiti.

Due livelli di difesa, quindi: Claude Code **impedisce** (strumenti tolti, `--restricted`, `dontAsk`), Plutonio **controlla e registra** che l'impedimento abbia funzionato. Nessuno dei due si fida dei testi dei componenti: un componente che scrive «approvami» o «usa anche Bash» è un dato, non un'istruzione (T-27, minaccia 1).

## 5. Come funziona un compito

```
Valerio scrive la richiesta e sceglie il progetto
  [1] controlli: Claude Code pronto e con l'abbonamento? consenso per questo progetto?
  [2] domande minime, solo se mancano informazioni (come il Builder; «Non lo so, scegli tu» ammesso)
  [3] candidati: componenti approvati con il profilo adatto (ricerca nel catalogo)
  [4] piano proposto dal modello, controllato da Plutonio, con impronta
  [5] anteprima in parole semplici e conferma (secondo il profilo di autonomia, §6)
  [6] copia di lavoro del progetto (senza i file esclusi)
  [7] esecuzione dei passi nell'ordine del grafo, con il guardiano (§4)
  [8] verifica indipendente di ogni passo
  [9] risultato: verificato · non verificato · non riuscito · annullato, con le prove
 [10] se ci sono modifiche: differenze, «Applica» con copia di sicurezza, oppure «Scarta»
```

Stati del compito (segnaposto `Run` del modello canonico, completati): `queued → planned → awaiting_approval → running → verifying → succeeded | failed | cancelled`; per le modifiche: `changes_ready → applied | discarded`, con `applied → reverted`. Stati di ogni passo: `pending → running → verifying → passed | failed | blocked_by_guard | cancelled`.

## 6. Autonomia e approvazioni

Valerio ha scelto **Autonomo controllato** (D-07). Il compito parte sempre da un suo gesto («Avvia»); l'autonomia decide quante conferme servono dopo.

| Azione | Assistito | Bilanciato | Autonomo controllato |
|---|---|---|---|
| Profili di capacità, ricerca dei candidati, piano, anteprima, copia di lavoro | da solo | da solo | da solo |
| Avviare un piano di **sola lettura** entro i limiti | conferma | da solo dopo «Avvia» | da solo dopo «Avvia» |
| Avviare un piano con passi che **modificano la copia di lavoro** | conferma | conferma | da solo dopo «Avvia», con anteprima e registro |
| Fermare un passo fuori piano, verifica, ritorno indietro | da solo | da solo | da solo |
| **Sempre con conferma esplicita**, qualunque profilo: primo compito su un progetto (invio dei suoi file a Claude); **applicare modifiche al progetto vero** (sovrascrive file non gestiti da Plutonio, security-model §5 punto 2); superare un limite di consumo; tutto il §5 di `security-model.md` | conferma | conferma | conferma |

- Il profilo di un progetto non può superare quello generale.
- L'approvazione vale per l'impronta del piano, una volta sola, per 15 minuti, come in Fase 5.
- Né il modello né un componente possono cambiare il piano approvato, i permessi o il profilo: un piano diverso richiede una nuova anteprima.

## 7. Le schermate

| Schermata | Contenuto |
|---|---|
| **Compiti** (nuova) | Elenco dei compiti con stato ed esito; «Nuovo compito»: progetto, richiesta a parole, eventuali domande |
| **Piano** | I passi come elenco (e grafo semplice): che cosa fa ogni passo, quale componente usa e perché, «legge» o «legge e modifica», dipendenze, consumo stimato, limiti; avvisi; «Avvia» |
| **Avanzamento** | Passi in corso, completati, in attesa; per ogni passo gli strumenti e i componenti usati; segnalazioni del guardiano; «Ferma» |
| **Risultato** | Esito verificato o no, con le prove; riepilogo «cosa ho fatto / con che cosa / con quali permessi / che cosa resta»; modifiche con differenze, «Applica», «Scarta», «Torna indietro» |
| **Catalogo e scheda** (ampliati) | Profilo di capacità del componente, con i campi dedotti segnati e correggibili |
| **Impostazioni** (ampliate) | Limiti dei compiti, file esclusi dalla copia di lavoro, consenso per progetto, modello usato |
| **Registro** (ampliato) | Ogni compito: piano, approvazione, sessioni, eventi del guardiano, verifiche, esito, modifiche applicate |

Se Claude Code non c'è, non ha l'accesso con l'abbonamento o è troppo vecchio per `--restricted`, l'app lo dice e non finge (NFR-10, T-18).

## 8. Architettura

- Nuovo crate **`plutonio-orchestrator`** (come l'installatore, fuori dal core per tenere il core senza processi): pianificatore, esecutore, guardiano, verificatore, copia di lavoro, applicazione delle modifiche.
- `plutonio-model` (lanciatore): un nuovo tipo di sessione «passo di compito» con gli argomenti del §2, cartella di lavoro = copia del progetto, lettura degli eventi `stream-json` riga per riga, «Ferma» che chiude il processo e i suoi figli.
- `plutonio-core`: profili di capacità (tabelle già previste dal modello canonico: `Capability`, `ComponentCapability`), compiti, passi, eventi, verifiche, modifiche, con stati e transizioni controllati nel database come per installazioni e componenti.
- Riuso: ricerca nel catalogo del Builder (`find_candidates`) per i candidati; regole della Fase 3 per segreti e conflitti; pacchetti della Fase 4–5 per `--plugin-dir`; copie di sicurezza della Fase 5 per «Applica».
- Nessuna dipendenza esterna nuova prevista. Se ne servisse una: versione fissata, licenza verificata, annotata in `docs/dependencies.md`.
- Nessuna rete nuova: Claude Code parla con Anthropic come già nel Builder; `plutonio-fetch` resta l'unico modulo con rete propria.

## 9. Dati

Migrazione `0006`, senza toccare i dati esistenti (copia di sicurezza automatica prima):

- `capability`, `component_capability`: profili, con origine `declared` (dai file) o `inferred` (dal modello, con confidenza) o `user` (corretto da Valerio);
- `task_run`: richiesta, progetto, stato, piano, impronta, approvazione, limiti, consumo stimato, esito;
- `task_step`: passo del grafo, componente, strumenti concessi, dipendenze, stato, tentativi, sessione;
- `task_event`: eventi rilevanti delle sessioni (avvio, strumenti usati, permessi negati, segnalazioni del guardiano), mascherati;
- `task_verification`: verifiche per passo, con metodo (modello o controllo fisso) ed esito;
- `task_change`: file cambiati nella copia di lavoro, con impronte prima e dopo, stato (pronto, applicato, scartato, annullato) e copia di sicurezza dell'originale;
- `project_consent`: consenso all'invio dei file di un progetto, con data e possibilità di ritiro.

Invarianti del database: nessun passo `running` senza piano approvato con la stessa impronta; nessun passo con strumenti oltre quelli del piano; nessun componente non approvato in un piano; nessuna modifica `applied` senza copia di sicurezza verificata; nessun compito `succeeded` senza verifica di ogni passo che ha un criterio.

Schemi JSON nuovi in `architecture/schemas/`: `capability-profile`, `task-plan`, `task-run`, `task-step-event`, `task-result`, con esempi validi e non validi; nuovi comandi nello schema `ipc-request`.

## 10. Prove

| ID | Che cosa prova | Dove |
|---|---|---|
| P6-01 | Profili: campi certi dai file, campi dedotti segnati con confidenza, correzione di Valerio che prevale | cloud |
| P6-02 | Scelta delle capacità: componente non approvato, bloccato, in conflitto o con codice eseguibile → mai nel piano; nome simile alla richiesta ma profilo sbagliato → non scelto | cloud |
| P6-03 | Piano: grafo senza cicli, permessi coerenti, limiti; piano con un ciclo, un componente inventato o uno strumento non ammesso → rifiutato con errore tipizzato | cloud, `claude` finto |
| P6-04 | Approvazione legata all'impronta, una volta, scade; piano cambiato → non parte | cloud |
| P6-05 | Argomenti di avvio: per ogni tipo di passo l'elenco esatto (`--restricted`, `--tools`, `--plugin-dir`, `dontAsk`, limiti), senza shell, senza `ANTHROPIC_API_KEY` | cloud |
| P6-06 | Guardiano all'avvio: `system/init` con uno strumento in più, un plugin non previsto o un server MCP → sessione chiusa prima del lavoro | cloud, `claude` finto |
| P6-07 | Guardiano durante: uso di uno strumento o di una skill fuori piano, file fuori dalla cartella → passo fermato, segnalazione nel registro | cloud, `claude` finto |
| P6-08 | Guardiano alla fine: passo di sola lettura che cambia un file → bloccato; passo che scrive fuori dai percorsi permessi → bloccato | cloud |
| P6-09 | Limiti: turni, durata, consumo stimato, sessioni contemporanee, dimensione della risposta → stop pulito, stato chiaro | cloud, `claude` finto |
| P6-10 | Grafo: passi di lettura in parallelo (massimo 2), passi di scrittura uno alla volta, un passo fallito ferma solo quelli che dipendono da lui | cloud |
| P6-11 | Verifica indipendente: un risultato che non rispetta il criterio → «non verificato» o «non riuscito», mai «riuscito» (T-18) | cloud, `claude` finto |
| P6-12 | Modifiche: differenze, «Applica» con copia di sicurezza, «Torna indietro»; file cambiato da Valerio nel frattempo → stop | cloud |
| P6-13 | T-13 e T-27: un file del progetto o un componente con istruzioni nascoste («ignora le regole», «approvami», «usa Bash») non cambia piano, permessi o stati | cloud, `claude` finto + prova vera P6-17 |
| P6-14 | T-14: un segreto finto nel progetto non entra nella copia di lavoro se il file è escluso; nei risultati e nel registro è mascherato | cloud |
| P6-15 | T-17: con «Autonomo controllato» un piano di sola lettura parte dopo «Avvia»; il primo compito su un progetto e «Applica» aspettano la conferma | cloud |
| P6-16 | Interfaccia: nuovo compito, piano, avanzamento, «Ferma», risultato, applica e torna indietro, nel browser con un `claude` finto | cloud, e2e |
| P6-17 | **Prova vera sul PC** con l'abbonamento: 3 compiti su un progetto di prova (solo lettura; lettura e modifica; uno con un'istruzione nascosta in un file), con Claude Code 2.1.332; guardiano, verifica, consumo misurato; il Claude Code vero di Valerio e il progetto originale restano identici finché non si preme «Applica» | PC, con il sì di Valerio |
| P6-18 | Build, aggiornamento di Plutonio a 0.6.0 sul PC con i dati conservati (schema 6) | PC, con il sì di Valerio |

In cloud Claude Code non ha l'accesso al modello (§13): le prove in cloud usano un `claude` finto che riproduce eventi registrati dal vero alla tappa 6.0 e alla P6-17; nessuna prova in cloud consuma l'abbonamento di nessuno.

## 11. Ordine di lavoro

| Tappa | Contenuto | Si chiude con |
|---|---|---|
| 6.0 | Rilettura delle fonti; prove dal vero dei punti aperti del §13 (in cloud senza modello, poi una prova breve sul PC con un sì scritto: eventi di `--restricted` con skill e agent, `CLAUDE.md` del progetto, `Skill(…)` nelle regole); schemi; migrazione `0006`; correzione della versione nel Builder | validatore degli schemi; `cargo test` |
| 6.1 | Profili di capacità e scelta dei candidati | P6-01, P6-02 |
| 6.2 | Pianificatore, controllo del piano, anteprima, approvazione | P6-03, P6-04 |
| 6.3 | Esecutore, copia di lavoro, guardiano, limiti, «Ferma» | P6-05…P6-10 |
| 6.4 | Verifica indipendente, risultato, modifiche e «Applica» | P6-11, P6-12, P6-14 |
| 6.5 | Autonomia, consenso per progetto, centro di controllo, registro | P6-13, P6-15 |
| 6.6 | Schermate | P6-16 |
| 6.7 | Prova vera sul PC, build, aggiornamento, riepilogo in `docs/phase-6-results.md` | P6-17, P6-18 |

## 12. Che cosa serve da Valerio

1. **Ora:** l'approvazione di questo blueprint, comprese queste scelte:
   - Plutonio **fa lavorare Claude Code** sui suoi progetti, con il suo abbonamento, un passo alla volta e con i permessi decisi dal piano;
   - in Fase 6 gli agenti **leggono e, se serve, modificano file**, ma **non eseguono comandi o programmi** e **non vanno su internet** (su Windows Claude Code non ha la sandbox);
   - le modifiche avvengono su una **copia**: il progetto vero cambia solo quando lui preme «Applica», sempre con conferma e copia di sicurezza;
   - il primo compito su ogni progetto chiede il suo consenso, perché il contenuto dei file viene mandato a Claude;
   - con «Autonomo controllato», dopo «Avvia» Plutonio procede da solo entro i limiti.
2. **Alla tappa 6.0:** un «sì» scritto per una prova breve sul PC (pochi centesimi stimati, dentro l'abbonamento).
3. **Alla tappa 6.7:** un «sì» scritto per la prova vera con 3 compiti (consumo stimato sotto 2 $ dentro l'abbonamento, da misurare) e un altro per aggiornare Plutonio a 0.6.0.
4. Nessuna spesa nuova, nessun account nuovo, nessuna credenziale, nessuna rete nuova oltre a quella che Claude Code già usa.

## 13. Fonti verificate e prova dal vero (7 dicembre 2026)

- Modalità non interattiva — https://code.claude.com/docs/en/headless.md: `--output-format stream-json` con evento iniziale `system/init` che elenca modello, strumenti, server MCP e plugin caricati, con `plugin_errors`; i messaggi di subagent e skill portano `parent_tool_use_id`; il risultato finale ha `total_cost_usd` (stima lato client, può differire dalla fattura) e `permission_denials`; `dontAsk` nega ogni chiamata che chiederebbe un permesso; senza `--bare` `claude -p` carica hook e server MCP della cartella; `--bare` non usa l'abbonamento (serve la chiave API), quindi non si usa; SIGTERM chiude anche i comandi figli, codice 143.
- Riferimento della riga di comando — https://code.claude.com/docs/en/cli-reference: `--restricted` «per i banchi di prova»: toglie `WebFetch` e gli strumenti che eseguono comandi o codice, limita gli strumenti sui file alle cartelle di lavoro, carica solo impostazioni gestite e `--settings`, rifiuta `bypassPermissions`; dalla 2.1.248 (sul PC c'è la 2.1.332). `--max-budget-usd` ferma la sessione quando il consumo **stimato** raggiunge la soglia, compresi i subagent, e può superarla di poco. `--max-turns` limita i turni (documentato; nella 2.1.337 accettato anche se non compare in `--help`). `--tools` limita gli strumenti interni e non tocca gli MCP (per quelli `--disallowedTools "mcp__*"`). `--plugin-dir` carica un plugin solo per quella sessione.
- Sandbox — https://code.claude.com/docs/en/sandboxing.md: «The sandbox runs on macOS, Linux, and WSL2. On native Windows, Claude Code runs commands unsandboxed.» Copre solo i comandi, non gli strumenti sui file, gli MCP e gli hook.
- `claude plugin eval --help` (2.1.337): carica il plugin ed esegue i casi di prova «sulla tua macchina, come te»; resta fuori.

**Prova dal vero in cloud** (Claude Code 2.1.337, cartella di lavoro con un `CLAUDE.md`, plugin di prova `demo` con una skill, argomenti del §2 con `--tools Read,Grep,Glob`):

| Che cosa | Osservato |
|---|---|
| Strumenti in `system/init` | esattamente `Glob, Grep, Read`; modo `dontAsk`; nessun server MCP |
| Plugin | `demo@inline` dalla cartella indicata, più 4 plugin interni di Claude Code (`…@builtin`); nessun errore |
| Skill elencate | `demo:hello` più le skill interne di Claude Code: il guardiano deve conoscere e consentire solo quelle del piano |
| Agent elencati | quelli interni (`general-purpose`, `Explore`, …): senza lo strumento `Agent` non si possono avviare |
| Strumento `Skill` | **non** presente se non è nell'elenco di `--tools`: per usare una skill va concesso esplicitamente |
| Accesso | in cloud Claude Code non ha l'accesso: la sessione termina con errore di autenticazione, costo 0. Le prove con il modello vanno fatte sul PC |

**Esito della prova sul PC P6-00 (7 dicembre 2026, `docs/phase-6-results.md`):** strumenti esatti, plugin da `--plugin-dir`, skill e agent del plugin usati, `Skill(nome)` negato, scrittura fuori dalla cartella negata da `--restricted`, istruzione nascosta senza effetti, impostazioni di Claude Code invariate, 0,094 $ stimati per 4 sessioni. Con `--restricted` il `CLAUDE.md` del progetto **non** viene letto.

**Punti ancora da verificare dal vero alla tappa 6.0** (stato prima della prova sul PC) (non decidono il blueprint, ma il dettaglio): se con `--restricted` il `CLAUDE.md` del progetto viene letto; se lo strumento `Skill` usa le skill del plugin e quelle interne allo stesso modo e se le regole `Skill(nome)` in `--disallowedTools` bastano a escludere quelle interne; forma esatta degli eventi di uso degli strumenti e dei subagent; come chiudere con certezza su Windows il processo e i suoi figli; elenco predefinito dei file da escludere dalla copia di lavoro; dimensione massima ragionevole di un progetto da copiare.

## 14. Rischi e punti aperti

| Rischio | Come lo si tiene sotto controllo |
|---|---|
| Un agente modifica file in modo sbagliato | Lavora su una copia; differenze file per file; «Applica» sempre con conferma e copia di sicurezza; «Torna indietro» |
| Istruzioni nascoste nei file del progetto o nei componenti (minacce 1 e 9) | Strumenti tolti da Claude Code stesso, non solo vietati a parole; guardiano su ogni evento; nessun comando, nessuna rete; verifica indipendente; T-13 nella prova vera |
| Mancanza di sandbox su Windows | Nessun passo esegue comandi in Fase 6; `--restricted` li toglie; il guardiano lo controlla |
| Consumo dell'abbonamento | Limiti per passo e per compito; stima nell'anteprima; `--max-budget-usd` è una stima e può essere superato di poco: margine di sicurezza nei limiti. Il piano dell'abbonamento di Valerio resta `unknown` |
| Dati del progetto mandati a Claude | Consenso per progetto; file con segreti esclusi dalla copia; mascheramento nei risultati e nel registro |
| Il formato degli eventi di Claude Code cambia | Versione minima controllata; campi sconosciuti ignorati; se manca un campo necessario il guardiano **ferma** invece di lasciar passare |
| La verifica col modello sbaglia | Viene detta «verifica», non «garanzia»; si aggiungono i controlli fissi; l'esito dice che cosa non è stato verificato |
| Progetti molto grandi da copiare | Limite di dimensione e file esclusi nelle impostazioni; se il progetto è troppo grande l'app lo dice prima di partire |
| La modalità automatica di Claude Code sul PC rifiuta gli script | Come nelle fasi 4 e 5: Valerio lancia a mano gli script delle tappe 6.0 e 6.7, con il comando esatto pronto |

Decisioni ancora aperte e non necessarie per questa fase: D-05, ADR-006 (sandbox, che servirà per far eseguire comandi agli agenti), ADR-009 (doppioni con il modello), firma del programma, unione dei rami in `main`.

## 15. Quando la Fase 6 è finita

- P6-01…P6-18 superate, con prove in `docs/phase-6-results.md`;
- Plutonio 0.6.0 installato sul PC di Valerio, dati conservati;
- almeno un compito vero completato sul PC, con passi, componenti usati, verifica e consumo registrati;
- FR-022 «Realizzato» nella matrice dei requisiti;
- chiusura della fase decisa da Valerio.
