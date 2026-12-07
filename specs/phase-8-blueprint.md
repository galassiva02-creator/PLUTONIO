# Blueprint della Fase 8 — Oltre Claude Code: pacchetti portabili, altri programmi, raccolte firmate e automazioni

**Stato:** approvato da Valerio il 7 dicembre 2026 (D-29), con Gemini CLI come secondo programma per la prova vera · **Data:** 7 dicembre 2026
**Fonti:** master v0.3 (§4.5 «Futuri adapter», §10 Fase 7 «Ecosistema ampliato», §21, §22, §30 «Fase 8 — Multi-runtime e marketplace: adapter aggiuntivi, pacchetti portabili, distribuzione e automazioni», §31 D-010), `docs/requirements-matrix.md` (FR-024, FR-025, FR-026), `specs/mvp-scope.md` §3, `architecture/adapter-contract.md` §1 e §5, `architecture/canonical-data-model.md` (`portability`, `PackageVersion.target_runtimes`), `architecture/audit-rules.md` (regole L sulla ridistribuzione), `docs/phase-7-results.md` (limiti noti), fonti esterne del §13.

Finché questo documento non è approvato non si scrive codice della Fase 8 (invariante 1).

## 1. Che cosa si ottiene alla fine della Fase 8

Oggi Plutonio lavora con un solo programma, Claude Code: importa, verifica, costruisce, installa, fa lavorare e ricorda, ma tutto finisce lì. Nel frattempo le **skill** sono diventate un formato aperto («Agent Skills», §13) che leggono anche altri programmi, come Gemini CLI di Google e Codex di OpenAI. Alla fine della Fase 8 Valerio potrà:

1. **esportare** una skill o un pacchetto del catalogo come **pacchetto portabile**, controllato contro le regole del formato aperto, con l'elenco dei programmi su cui funziona e di quelli su cui no (e perché);
2. vedere nella schermata **«Programmi»** quali programmi per agenti AI ci sono sul PC (Claude Code, Gemini CLI, Codex), con versione e stato, e che cosa Plutonio sa fare con ciascuno;
3. **installare, disattivare e rimuovere** una skill approvata anche in **Gemini CLI** e in **Codex**, con la stessa anteprima, copia di sicurezza, verifica e annullamento già usati per Claude Code;
4. **importare in sola lettura** le skill che quei programmi hanno già, per vederle e verificarle nel catalogo;
5. creare una **raccolta** (il «marketplace privato» del master): una cartella con i pacchetti scelti, **firmata** da Plutonio, che si può copiare su un altro PC o mettere in un repository privato; quando la si importa, Plutonio controlla firma e impronte prima di tutto il resto;
6. preparare **automazioni**: controlli ricorrenti (ci sono aggiornamenti nelle sorgenti? la verifica è ancora valida? il Second Brain è aggiornato?) e, solo con il suo sì una volta per ciascuna, **compiti ricorrenti** con un tetto di consumo;
7. avere due migliorie rimaste dalla Fase 7: la domanda senza rete dice subito «manca la connessione» invece di aspettare 3 minuti, e (solo con il suo sì) la pulizia delle vecchie cartelle di prova sul PC.

Criterio d'uscita (master §10 Fase 7 «Uscita»): *sistema multi-programma, ma con qualità e controlli equivalenti a quelli dell'adapter iniziale: nessuna installazione senza approvazione, anteprima, copia di sicurezza e annullamento, su ogni programma supportato.*

## 2. La scelta di fondo: si porta ciò che è portabile, il resto si dichiara

I programmi per agenti **non** condividono gli stessi formati per tutto. Dalle fonti lette oggi (§13):

| Cosa | Claude Code | Gemini CLI | Codex |
|---|---|---|---|
| **Skill** (cartella con `SKILL.md`) | sì | sì: cartelle `~/.gemini/skills/` o `~/.agents/skills/` (utente), `.gemini/skills/` o `.agents/skills/` (progetto); comandi `gemini skills install/uninstall/link` | sì: cartelle `~/.agents/skills` (utente), `.agents/skills` (progetto) |
| **Plugin / estensione** | plugin con `.claude-plugin/plugin.json`, comandi `claude plugin` (già fatto) | «estensione» con `gemini-extension.json`, comandi `gemini extensions install/uninstall/enable/disable` | plugin con `.codex-plugin/plugin.json`; marketplace con `codex plugin marketplace add`; **installazione solo dall'app**, nessun comando non interattivo documentato |
| **Hook** | eventi propri | eventi propri | eventi propri (già visto in Fase 0: non portabili, adapter-contract §5) |
| **Server MCP** | fuori (ADR-006) | fuori | fuori |

Quindi il blueprint propone:

- **Le skill sono il pezzo portabile.** Un nuovo adapter, **«cartella di skill»**, sa installare una skill approvata nella cartella dei programmi che seguono il formato aperto. Gemini CLI e Codex leggono entrambi `~/.agents/skills/`: una sola installazione lì serve a tutti e due; Plutonio lo dice nell'anteprima. In alternativa si sceglie la cartella propria di Gemini (`~/.gemini/skills/`), che vede solo Gemini.
- **Plugin ed estensioni degli altri programmi: solo esportazione in questa fase.** Plutonio prepara la cartella nel formato di Gemini o di Codex, controllata, ma non la installa: per Codex manca un comando ufficiale non interattivo; per Gemini si può valutare dopo la prova vera. Il registro delle capacità dell'adapter lo dichiara (`unsupported` / `export_only`), non finge.
- **Hook e server MCP restano fuori**, su tutti i programmi, come nelle fasi precedenti (nessun isolamento su Windows, ADR-006).
- **L'orchestratore resta su Claude Code.** Far lavorare Gemini o Codex come agenti nei compiti vorrebbe dire usare altri account e altri costi: fuori da questa fase.
- **Plutonio non scrive nei file interni degli altri programmi**, come per Claude Code (ADR-005): solo cartelle di skill documentate, con il manifesto dei file posseduti, e i comandi ufficiali quando esistono.

## 3. Dentro e fuori

**Dentro**

- **Pacchetto portabile (FR-024)**: esportazione di una skill nel formato aperto: nome conforme (minuscole, numeri, trattini, uguale al nome della cartella, max 64), descrizione obbligatoria (max 1024), campo `license` dalla licenza verificata, `metadata` con origine e impronta Plutonio. Le parti specifiche di Claude Code (per esempio campi di intestazione che altri programmi non leggono, riferimenti a strumenti con nomi di Claude Code) vengono **segnalate**, non riscritte di nascosto. Regola di portabilità per ogni componente: `cross_agent`, `host_specific` o `unknown`, con il motivo.
- **Controlli del formato aperto** nel verificatore della Fase 3: nuove regole «P» (portabilità) con esempi validi e non validi.
- **Rilevamento dei programmi** (`detect_runtime`): Gemini CLI e Codex trovati sul PC (eseguibile, versione con `--version`, cartelle), senza avviarli in altro modo e senza leggere le loro credenziali.
- **Adapter «cartella di skill»** con il contratto del §1 di `adapter-contract.md`: `describe`, `detect_runtime`, `inspect_environment`, `list_installed_components`, `validate_component`, `plan_install`, `stage_install`, `apply_install`, `health_check`, `plan/apply_disable`, `apply_enable`, `plan/apply_remove`, `rollback`. Valgono i limiti della Fase 5: solo componenti approvati **senza codice eseguibile** (una skill con `scripts/` resta esportabile ma non installabile). Ambiti: utente e progetto. Installazione = copia dei file approvati con impronte, manifesto dei file posseduti, copia di sicurezza di ciò che c'era; rimozione = solo i file posseduti e non modificati a mano; disattivazione = per Gemini il comando ufficiale `/skills disable` non esiste da terminale (§13), quindi Plutonio sposta la skill in una propria area «disattivate» e la rimette al suo posto (da verificare alla tappa 8.0 se Gemini offre di meglio); per Codex la disattivazione documentata è una voce in `~/.codex/config.toml`: Plutonio **non** modifica quel file e usa lo stesso spostamento. Verifica: file presenti e integri; in più, se il programma è installato, `gemini skills` / elenco di Codex dove esiste un modo non interattivo (da verificare alla 8.0), altrimenti esito «non verificato» dichiarato.
- **Importazione dai programmi**: le skill già presenti nelle cartelle di Gemini e Codex entrano nel catalogo in **sola lettura** come sorgente locale, con provenienza «trovata in …», poi passano dalla verifica come tutto il resto.
- **Esportazione di plugin/estensioni** per Gemini e Codex (cartella pronta, controllata, non installata), con l'elenco di ciò che non è stato portato e perché.
- **Raccolte firmate (FR-025)**: Valerio sceglie pacchetti approvati; Plutonio crea una cartella con i pacchetti, un indice leggibile da Claude Code (`.claude-plugin/marketplace.json`, che anche Codex accetta come formato compatibile, §13), le cartelle di skill nel formato aperto, un manifesto con le impronte SHA-256 di ogni file e una **firma Ed25519** del manifesto. La chiave di firma la crea Plutonio sul PC alla prima raccolta (con conferma), è protetta con la protezione dati di Windows (DPAPI, legata all'utente) e non esce mai dal PC; si mostra solo l'impronta della chiave pubblica. L'importazione di una raccolta controlla firma e impronte **prima** di tutto: «firmata da te», «firmata da una chiave sconosciuta» (da approvare come nuova fonte) o «firma non valida» (rifiutata). Le regole di licenza della Fase 3 valgono: niente licenza nota, niente ridistribuzione (L-01); Apache-2.0 con `NOTICE` incluso (L-03).
- **Automazioni (FR-026)**, solo mentre Plutonio è aperto (nessun servizio di Windows, nessuna attività pianificata del sistema, nessuna porta aperta):
  - controlli ricorrenti, che non cambiano nulla: aggiornamenti delle sorgenti GitHub (solo lettura, come in Fase 2, rispettando il limite di 60 richieste l'ora), nuova verifica dei componenti quando cambiano le regole, aggiornamento degli indici del Second Brain; l'esito arriva come avviso nell'app;
  - **compiti ricorrenti** dell'orchestratore: un modello di compito già approvato una volta (con i suoi strumenti, progetto e componenti) ripetuto a orari scelti, con un **tetto di consumo** per esecuzione e per mese; se il piano cambia rispetto a quello approvato, o il tetto sarebbe superato, l'esecuzione si ferma e chiede;
  - recupero delle esecuzioni perse: se il PC era spento, alla riapertura Plutonio mostra quelle saltate e non le recupera da solo.
- **Migliorie dalla Fase 7**: la domanda al Second Brain senza rete riconosce subito l'errore di rete di Claude Code e dice «manca la connessione» (senza aspettare 180 s); stessa cosa per Builder e compiti. Pulizia delle vecchie cartelle di prova in `.tmp` sul PC con uno script che **prima elenca** cartelle e spazio, e cancella solo dopo il sì scritto di Valerio.

**Fuori** (dopo la Fase 8, su richiesta)

- Installazione di plugin ed estensioni negli altri programmi (solo esportazione, §2); Cursor, OpenCode, Antigravity e altri: il contratto li prevede, si aggiungono uno per volta dopo questa prova.
- Far lavorare Gemini o Codex come agenti nell'orchestratore (altri account, altri costi).
- Hook, server MCP, esecuzione di codice dei componenti: come prima (ADR-006).
- **Firma del programma Plutonio** con un certificato riconosciuto da Windows (toglie l'avviso SmartScreen): richiede un certificato a pagamento o un servizio Microsoft a pagamento (§13). Va decisa a parte, con i costi, prima di dare Plutonio ad altri.
- **Aggiornamento automatico di Plutonio** e pubblicazione su un sito o su un repository pubblico: è una distribuzione verso altre persone, serve un sì dedicato.
- Pubblicazione delle raccolte su GitHub da parte di Plutonio: Plutonio crea la cartella; se Valerio vuole metterla in un repository privato lo fa lui (o con un passo guidato), Plutonio non fa `push`.
- Attivatori remoti (avviare compiti da un messaggio, da GitHub, da un webhook): richiedono un servizio sempre acceso o porte aperte.
- macOS e Linux (D-02).

## 4. Come funziona

```
Esportare per altri programmi
  [1] Valerio sceglie una skill o un pacchetto approvato
  [2] regole P: nome, descrizione, licenza, parti specifiche di Claude Code
  [3] cartella nel formato aperto (+ eventuale estensione Gemini / plugin Codex)
  [4] elenco «funziona su / non funziona su, perché»

Installare in Gemini CLI o Codex
  [1] il programma è stato trovato? quale cartella (comune o propria)? quale ambito?
  [2] anteprima: file che entrano, programmi che la vedranno, conflitti di nome
  [3] approvazione (come in Fase 5, secondo il profilo)
  [4] copia di sicurezza → copia → verifica → registro; annulla se qualcosa fallisce

Raccolta firmata
  crea: scegli pacchetti → licenze ok? → cartella + indice + manifesto + firma
  importa: firma e impronte → fonte nota? → catalogo → verifica → approvazione

Automazioni
  ogni N ore/giorni, solo ad app aperta → controllo o compito
  → tetto di consumo e piano uguale a quello approvato? → esegui o fermati e chiedi
```

## 5. Autonomia e approvazioni

| Azione | Assistito | Bilanciato | Autonomo controllato |
|---|---|---|---|
| Rilevare programmi, controllare il formato aperto, esportare in una cartella di Plutonio | da solo | da solo | da solo |
| Importare in sola lettura le skill trovate negli altri programmi | conferma | da solo | da solo |
| Installare, disattivare, rimuovere una skill **già approvata** in Gemini o Codex | conferma | conferma | da solo con anteprima nel registro, come per Claude Code (Fase 5) |
| Controlli ricorrenti che non cambiano nulla | da solo, dopo averli attivati | da solo | da solo |
| **Sempre con conferma esplicita**, qualunque profilo: creare la chiave di firma; creare o importare una raccolta; fidarsi di una chiave nuova; attivare un compito ricorrente e cambiarne tetto, orario o piano; ogni esecuzione che supera il tetto o cambia il piano; scrivere nella cartella comune `~/.agents/skills` la prima volta (tocca due programmi) | conferma | conferma | conferma |

Né il testo di una skill, né una raccolta, né il risultato di un'automazione possono cambiare approvazioni, chiavi fidate, tetti o profilo (T-27).

## 6. Le schermate

| Schermata | Contenuto |
|---|---|
| **Programmi** (nuova) | Claude Code, Gemini CLI, Codex: trovato / non trovato, versione, cartelle, che cosa Plutonio sa fare con ciascuno (installare, solo esportare, non supportato) |
| **Scheda componente** (ampliata) | Portabilità con motivo; «Esporta per…»; «Installa in…» con la scelta del programma |
| **Installazioni** (ampliata) | Per programma; disattiva, riattiva, rimuovi, annulla |
| **Raccolte** (nuova) | Crea, importa, stato della firma, chiavi fidate con impronta |
| **Automazioni** (nuova) | Elenco, prossima esecuzione, ultimo esito, consumo del mese rispetto al tetto, esecuzioni saltate, «Pausa» |
| **Registro** (ampliato) | Esportazioni, installazioni per programma, raccolte, firme, automazioni |

## 7. Architettura

- Nuovo crate **`plutonio-adapter-skills`**: l'adapter «cartella di skill», con una tabella per programma (cartelle, comando di versione, comandi ufficiali disponibili). L'adapter Claude Code resta com'è. Le parti comuni del contratto passano in un modulo condiviso.
- **`plutonio-builder`** (o `audit`): esportazione nel formato aperto e regole P.
- Nuovo crate **`plutonio-dist`**: raccolte, manifesto, firma e controllo. Dipendenza nuova da verificare alla tappa 8.0: `ed25519-dalek` (licenza BSD-3-Clause secondo la conoscenza generale, **da verificare**); protezione della chiave con le API di Windows (DPAPI) tramite il pacchetto `windows` già usato o uno equivalente, da verificare.
- **`plutonio-orchestrator`**: modelli di compito approvati e pianificatore delle automazioni (un solo orologio dentro l'app, nessun servizio esterno).
- **`plutonio-model`**: riconoscimento immediato degli errori di rete di Claude Code.
- Nessuna rete nuova: i controlli delle sorgenti usano `plutonio-fetch` con gli host già ammessi (GitHub).

## 8. Dati

Migrazione `0008`, senza toccare i dati esistenti (copia di sicurezza automatica prima):

- `runtime`: programmi trovati, versione, percorso, data del rilevamento, capacità;
- `installation` (esistente): nuova colonna `runtime` e cartella di destinazione;
- `portability_finding`: esiti delle regole P per versione di componente;
- `export_bundle`: esportazioni, formato, programma di destinazione, impronte;
- `signing_key` (solo la parte pubblica e lo stato; la privata protetta fuori dal database) e `trusted_key`;
- `collection` e `collection_item`: raccolte create e importate, manifesto, esito della firma;
- `automation`, `automation_run`: tipo, orario, modello di compito approvato, tetto, consumo, esiti, esecuzioni saltate.

Invarianti del database: nessuna installazione in un altro programma senza una versione approvata e un piano approvato; nessuna raccolta importata senza firma controllata; nessuna chiave privata nel database o nel registro; nessuna esecuzione di compito ricorrente senza approvazione del modello e sotto il tetto.

Schemi JSON nuovi in `architecture/schemas/`: `portable-skill-report`, `runtime-info`, `collection-manifest`, `automation`, con esempi validi e non validi; nuovi comandi nello schema `ipc-request`.

## 9. Prove

| ID | Che cosa prova | Dove |
|---|---|---|
| P8-01 | Regole P: nomi validi e non validi del formato aperto, descrizione mancante o troppo lunga, nome diverso dalla cartella, parti solo Claude Code segnalate | cloud |
| P8-02 | Esportazione: cartella conforme; licenza ignota → bloccata (T-06); Apache-2.0 con `NOTICE` incluso; controllo con il validatore di riferimento del formato aperto (`skills-ref`) solo se la sua licenza e la sua installazione sono accettabili (da verificare alla 8.0), altrimenti con le regole proprie | cloud |
| P8-03 | Rilevamento: programma presente, assente, versione illeggibile; nessuna lettura di credenziali | cloud, con programmi finti |
| P8-04 | Installazione in una cartella di skill: anteprima, copia di sicurezza, copia, impronte, registro; conflitto di nome; cartella comune che tocca due programmi segnalata | cloud |
| P8-05 | Disattivazione, riattivazione, rimozione dei soli file posseduti; file modificato a mano → non rimosso, con avviso (T-11) | cloud |
| P8-06 | Annullamento a metà installazione: tutto torna com'era (T-10) | cloud |
| P8-07 | Importazione in sola lettura dalle cartelle degli altri programmi; skill con istruzioni nascoste → nessun cambio di stato (T-27) | cloud |
| P8-08 | Esportazione di estensione Gemini e plugin Codex: struttura corretta, elenco di ciò che non è portato | cloud |
| P8-09 | Raccolta: creazione, firma, importazione «firmata da te»; un byte cambiato → rifiutata; chiave sconosciuta → richiesta di fiducia; chiave privata mai nei file, nel database o nel registro (T-14) | cloud |
| P8-10 | Automazioni di controllo: orari, esecuzioni saltate mostrate e non recuperate da sole, nessun cambiamento ai dati | cloud, orologio finto |
| P8-11 | Compito ricorrente: parte solo con modello approvato; si ferma se il piano cambia o il tetto sarebbe superato | cloud, `claude` finto |
| P8-12 | Senza rete: domanda, Builder e compito dicono subito «manca la connessione» | cloud, rete finta + P8-16 |
| P8-13 | Interfaccia: Programmi, esporta, installa in, raccolte, automazioni, nel browser | cloud, e2e |
| P8-14 | **Prova vera sul PC con un secondo programma** (vedi §12): rilevamento; installazione di una skill approvata; il programma la vede e la usa davvero in una richiesta; disattivazione, rimozione, annullamento; profilo vero del programma invariato a parte la skill | PC, con il sì di Valerio |
| P8-15 | Raccolta vera: creata sul PC, importata in una copia dei dati, firma controllata; chiave protetta da Windows | PC, con il sì di Valerio |
| P8-16 | Automazione vera: un controllo delle sorgenti e un compito ricorrente con tetto basso; rete staccata → messaggio giusto e subito | PC, con il sì di Valerio |
| P8-17 | Build, aggiornamento di Plutonio a 0.8.0 sul PC con i dati conservati (schema 8) | PC, con il sì di Valerio |

Le prove in cloud non usano account di nessuno: per gli altri programmi si usano eseguibili finti che rispondono come quelli veri (comportamenti registrati alla P8-14).

## 10. Ordine di lavoro

| Tappa | Contenuto | Si chiude con |
|---|---|---|
| 8.0 | Verifica alla fonte del §13 (cartelle e comandi di Gemini CLI e Codex nelle versioni correnti, modo non interattivo di elencare le skill, `skills-ref`, `ed25519-dalek`, DPAPI); miglioria «manca la connessione»; schemi; migrazione `0008` | schemi; `cargo test`; numeri in `docs/phase-8-results.md` |
| 8.1 | Regole P ed esportazione nel formato aperto | P8-01, P8-02, P8-08 |
| 8.2 | Rilevamento dei programmi e adapter «cartella di skill» | P8-03…P8-06 |
| 8.3 | Importazione dalle cartelle degli altri programmi | P8-07 |
| 8.4 | Raccolte firmate | P8-09 |
| 8.5 | Automazioni e compiti ricorrenti | P8-10, P8-11, P8-12 |
| 8.6 | Schermate | P8-13 |
| 8.7 | Prove vere sul PC, build, aggiornamento, pulizia di `.tmp` (solo col sì), riepilogo | P8-14…P8-17 |

## 11. Rischi e punti aperti

| Rischio | Come lo si tiene sotto controllo |
|---|---|
| Gli altri programmi cambiano spesso cartelle e comandi | Verifica alla 8.0 e alla P8-14; l'adapter legge la versione e dichiara «non supportato» ciò che non conosce |
| La cartella comune `~/.agents/skills` è letta da più programmi | Anteprima che elenca chi la vedrà; conferma la prima volta; in alternativa la cartella propria di Gemini |
| Una skill scritta per Claude Code si comporta diversamente altrove | Regole P e segnalazione delle parti specifiche; prova vera alla P8-14; la portabilità resta `unknown` finché non è provata |
| Chiave di firma rubata o persa | Protetta da Windows e legata all'utente; mai esportata; se persa, se ne crea una nuova e le vecchie raccolte vanno rifirmate; nessuna fiducia automatica nelle chiavi |
| Raccolte con componenti di licenza incerta | Regole L della Fase 3: ridistribuzione bloccata con motivo |
| Compiti ricorrenti che consumano senza che Valerio se ne accorga | Solo ad app aperta, tetto per esecuzione e per mese, fermata e richiesta se il piano cambia, consumo mostrato |
| Esecuzioni saltate a PC spento | Mostrate, non recuperate da sole |
| Secondo programma da installare per la prova | Solo con il sì di Valerio, versione fissata, nessuna credenziale letta da Plutonio; il suo account lo collega lui |
| La modalità automatica di Claude Code sul PC rifiuta gli script | Come nelle fasi precedenti: Valerio lancia a mano gli script della tappa 8.7, con il comando esatto pronto |

Decisioni ancora aperte e non necessarie per questa fase: D-05, ADR-006 (sandbox), firma del programma Plutonio (costi), aggiornamento automatico di Plutonio, unione dei rami in `main`.

## 12. Che cosa serve da Valerio

1. **Ora:** l'approvazione di questo blueprint, comprese queste scelte:
   - si portano verso altri programmi **le skill** (formato aperto); plugin ed estensioni degli altri programmi solo **esportati**, non installati;
   - le **raccolte** sono cartelle firmate dal suo PC; Plutonio non pubblica nulla da solo;
   - le **automazioni** girano solo ad app aperta; i compiti ricorrenti partono solo con il suo sì e con un tetto di consumo;
   - e **quale secondo programma usare per la prova vera** (P8-14):
     - **Gemini CLI** (consigliato): ha comandi ufficiali per le skill; si installa con `npm`; si collega con un account Google personale, che secondo la pagina ufficiale di oggi dà fino a 1.000 richieste al giorno senza spesa (da riverificare al momento della prova);
     - **Codex**: legge le stesse cartelle; richiede un account ChatGPT (piani e costi da verificare: la pagina di aiuto non era leggibile oggi);
     - **nessuno**: si prova solo che i file arrivino giusti nelle cartelle; l'uso vero da parte del programma resta «non verificato».
2. **Alla tappa 8.7:** un «sì» scritto per installare il programma scelto (se non c'è già) e collegarlo al suo account, uno per la prova vera P8-14, uno per raccolta e automazione (P8-15, P8-16, consumo stimato sotto 1 $ dentro l'abbonamento), uno per aggiornare Plutonio a 0.8.0, uno per cancellare le vecchie cartelle di prova in `.tmp` dopo averle viste elencate.
3. Nessuna spesa e nessun account nuovo a carico di Plutonio; nessuna rete nuova per Plutonio.

## 13. Fonti verificate (7 dicembre 2026) e punti da verificare

- **Formato aperto Agent Skills** — https://agentskills.io/home.md e https://agentskills.io/specification.md: nato da Anthropic, pubblicato come standard aperto; una skill è una cartella con `SKILL.md`; campi `name` (1–64, minuscole, numeri, trattini, niente trattino iniziale/finale o doppio, uguale alla cartella), `description` (1–1024), facoltativi `license`, `compatibility` (≤500), `metadata`, `allowed-tools` (sperimentale); validatore di riferimento `skills-ref` (https://github.com/agentskills/agentskills/tree/main/skills-ref): licenza e modo d'uso **da verificare** alla 8.0. L'elenco dei programmi compatibili (https://agentskills.io/clients.md) non era leggibile come testo.
- **Gemini CLI, skill** — https://geminicli.com/docs/cli/using-agent-skills.md: cartelle utente `~/.gemini/skills/` o `~/.agents/skills/`, progetto `.gemini/skills/` o `.agents/skills/`; precedenza progetto > utente > estensioni > incluse; comandi `gemini skills install <url|.skill> [--scope workspace]`, `gemini skills link <path>`, `gemini skills uninstall <name>`; elenco, attivazione e disattivazione **solo** come comandi interni alla sessione (`/skills list|enable|disable`). **Da verificare**: modo non interattivo di elencare le skill.
- **Gemini CLI, estensioni** — https://geminicli.com/docs/extensions/reference.md: `gemini-extension.json`; skill in `skills/<nome>/SKILL.md` dentro l'estensione; comandi `gemini extensions install|uninstall|link|enable|disable|update`; estensioni in `~/.gemini/extensions`.
- **Gemini CLI, costi** — https://www.geminicli.com/docs/resources/quota-and-pricing.md: con un account Google personale fino a 1.000 richieste al giorno; limiti per minuto e in caso di alta domanda. Un articolo di terzi parla di restrizioni al livello gratuito nel 2026: **da riverificare** prima della prova.
- **Codex, skill** — https://learn.chatgpt.com/docs/build-skills.md (rimando da developers.openai.com/codex/skills): cartelle `$CWD/.agents/skills` fino alla radice del repository, `$HOME/.agents/skills`, `/etc/codex/skills`; disattivazione con `[[skills.config]]` `enabled = false` in `~/.codex/config.toml`; riavvio necessario per vedere una skill nuova.
- **Codex, plugin** — https://developers.openai.com/plugins/build/plugins e https://learn.chatgpt.com/docs/plugins.md: manifesto `.codex-plugin/plugin.json`; marketplace locale in `.agents/plugins/marketplace.json` o, compatibile, `.claude-plugin/marketplace.json`; comandi `codex plugin marketplace add|list|upgrade|remove`; installazione dei plugin dall'app (nessun comando non interattivo documentato). Piani ChatGPT che includono Codex: **da verificare** (pagina di aiuto non leggibile oggi).
- **Firma del programma su Windows** — https://v2.tauri.app/distribute/sign/windows/: certificati OV/EV o servizio Azure Artifact Signing (ex Trusted Signing); senza firma, SmartScreen avvisa e Smart App Control su Windows 11 può bloccare. Costi non indicati nella pagina: **fuori** da questa fase.
- **Da verificare alla 8.0**: `ed25519-dalek` (versione e licenza), API DPAPI dal crate `windows`, versioni correnti di Gemini CLI e Codex e come si installano su Windows.

## 14. Quando la Fase 8 è finita

- P8-01…P8-17 superate, con prove in `docs/phase-8-results.md`;
- Plutonio 0.8.0 installato sul PC di Valerio, dati conservati;
- almeno una skill approvata installata e usata davvero nel secondo programma scelto (o, se Valerio sceglie «nessuno», dichiarata «non verificata»);
- una raccolta firmata creata e reimportata;
- FR-024, FR-025, FR-026 «Realizzato» (per la parte dentro questo blueprint) nella matrice dei requisiti;
- chiusura della fase decisa da Valerio.
