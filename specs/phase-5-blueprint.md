# Blueprint della Fase 5 — Installazione sicura in Claude Code e centro di controllo

**Stato:** proposta, in attesa dell'approvazione di Valerio · **Data:** 7 dicembre 2026
**Fonti:** master v0.3 (§3.3 Component Installer, §3.5 Control Center, §7.3–§7.4, §18.1, §22, §23, §28 scenari 9–12 e 17–18, §29, §30), `docs/requirements-matrix.md` (U-09, U-12, FR-008, FR-009, FR-010, FR-015, FR-016, FR-018, NFR-06, NFR-07, NFR-10, NFR-13), `specs/acceptance-criteria.md` (T-09, T-10, T-11, T-12, T-17, T-18, T-23, T-27), `specs/mvp-scope.md` (slice 4), `architecture/adapter-contract.md`, `architecture/security-model.md` §5, §6, §10, `architecture/canonical-data-model.md` §5–§6, `docs/phase-4-results.md`, documentazione ufficiale di Claude Code e prove dal vero del 7 dicembre 2026 (§13).

Finché questo documento non è approvato non si scrive codice della Fase 5 (invariante 1).

## 1. Che cosa si ottiene alla fine della Fase 5

Oggi Plutonio importa, verifica e costruisce plugin, ma li prova solo in un profilo di Claude Code separato e li esporta in una cartella. Alla fine della Fase 5 Valerio potrà:

1. premere **«Installa»** su un componente approvato o su un plugin creato con il Builder, e scegliere **dove**: in tutto Claude Code, oppure solo in uno dei suoi progetti;
2. leggere un'**anteprima** in parole semplici: che cosa verrà aggiunto, quali file di Claude Code cambiano e come, quali permessi usa il componente, come si toglie;
3. confermare, e lasciare che Plutonio faccia da solo **copia di sicurezza, preparazione, installazione e controllo finale**; se qualcosa va storto, Plutonio **torna indietro da solo** e dice che cosa è successo;
4. vedere nella schermata **«Installati»** che cosa ha installato Plutonio, dove, in quale versione e se funziona; e anche che cosa c'è in Claude Code installato da altri (solo in lettura);
5. **disattivare, riattivare, aggiornare, tornare alla versione precedente e rimuovere** ciò che Plutonio ha installato, con le stesse garanzie;
6. ritrovare ogni operazione nel **registro**, con le prove.

Criterio d'uscita (master §30, Fase 5 «Installer sicuro», e slice 4 dell'MVP «Lo installo e torno indietro»): *un componente approvato viene installato nel Claude Code vero di Valerio con anteprima, copia di sicurezza, controllo e possibilità di tornare indietro.* Con la Fase 5 l'MVP è completo (`specs/mvp-scope.md`).

### Che cosa del §10 del master resta alla Fase 6

Il §10 del master mette nella Fase 5 anche l'orchestratore (pianificazione dei compiti, scelta automatica delle capacità, avvio di sessioni di Claude Code). La roadmap rivista dello stesso master (§30), adottata dalla matrice dei requisiti fin dalla Fase 0, lo sposta nella Fase 6, perché l'orchestratore ha bisogno di un installatore affidabile su cui appoggiarsi. Questo blueprint segue il §30: **in Fase 5 installatore e centro di controllo; in Fase 6 l'orchestratore**. Del centro di controllo entrano ora le parti che servono all'installazione: anteprime, approvazioni, profili di autonomia, permessi dei componenti installati, copie di sicurezza, registro. I limiti di CPU, memoria e numero di agenti servono solo quando Plutonio fa lavorare gli agenti, cioè in Fase 6.

## 2. Che cosa cambia rispetto alla Fase 4

Fino a oggi Plutonio non ha mai toccato il Claude Code vero di Valerio: la prova d'installazione girava in un profilo separato e il profilo vero veniva confrontato prima e dopo per dimostrare che non cambiava (P4-14, P4-18). **La Fase 5 è la prima che cambia la configurazione di un altro programma sul PC.** Per questo il blueprint propone queste regole:

| Regola | Perché |
|---|---|
| Plutonio continua ad avviare **solo** l'eseguibile `claude`, senza shell, con l'elenco chiuso di sottocomandi `claude plugin …` (aggiunti: `uninstall`, `enable`, `disable`, `update`, `details`, `marketplace remove`, `marketplace list`), sempre con `--json` dove esiste | Nessun processo nuovo; argomenti in un solo punto del codice (ADR-011) |
| Plutonio **non scrive mai** nei file di Claude Code: impostazioni e registri li cambia Claude Code con i suoi comandi ufficiali | ADR-005; se Claude Code cambia i suoi file interni Plutonio non si rompe |
| Plutonio **legge** i file che i comandi cambieranno (`settings.json` dell'utente, `.claude/settings.local.json` del progetto, i registri dei plugin) per l'anteprima, la copia di sicurezza e i controlli | Serve sapere com'erano prima, per verificare e tornare indietro |
| Unica eccezione alla regola di non scrivere: il ripristino di un file di impostazioni dalla copia di sicurezza, **solo** se i comandi ufficiali non bastano **e** il file è ancora esattamente come Plutonio l'ha lasciato (stessa impronta) | Il ripristino non deve cancellare modifiche fatte nel frattempo da Valerio o da Claude Code; se il file è cambiato, Plutonio si ferma e spiega (stato `recovery_required`) |
| Plutonio scrive i plugin solo in una cartella propria, il **marketplace locale di Plutonio**, dentro i suoi dati | Rimozione sicura: Plutonio cancella solo nella sua cartella, solo file con l'impronta registrata |
| Si installano solo componenti **senza parti che eseguono codice** (skill, agent, comandi, e plugin composti solo da questi) | Hook, server MCP e LSP, monitor, `bin/` e script girano con i permessi di Valerio fuori dalla sandbox di Claude Code; restano esclusi dall'MVP (ADR-006, `specs/mvp-scope.md` §3) |
| Si installano solo componenti **approvati** da Valerio (decisione «approva» o «approva con limiti» della Fase 3) | T-23, NFR-08: un componente non approvato non ottiene nemmeno un piano |
| Ogni modifica parte da un **piano** con impronta; l'approvazione vale solo per quell'impronta, una volta sola e per poco tempo | Se il piano cambia dopo la conferma, l'approvazione decade (canonical-data-model §5, vincolo 2) |
| Prima di ogni modifica: **copia di sicurezza verificata** dei file che cambieranno | canonical-data-model §5, vincolo 3 |
| Un'operazione alla volta su Claude Code | Due installazioni contemporanee potrebbero scriversi sopra |
| La chiave `ANTHROPIC_API_KEY` resta tolta dall'ambiente; i comandi `claude plugin` non usano il modello né l'abbonamento | Nessun costo: provato in Fase 4 (P4-13, P4-14) |

## 3. Dentro e fuori

**Dentro**

- **Rilevamento**: Claude Code presente, versione, cartella di configurazione in uso (quella predefinita o quella indicata da `CLAUDE_CONFIG_DIR` nell'ambiente di Valerio), impostazioni gestite dall'organizzazione che bloccano marketplace o plugin (errore `BLOCKED_BY_MANAGED_POLICY`), progetti di Plutonio con una cartella.
- **Inventario**: `claude plugin list --json` più le skill sciolte in `~/.claude/skills/` e `.claude/skills/` dei progetti. Ciò che non ha installato Plutonio ha provenienza `unknown` ed è solo in lettura.
- **Che cosa si installa**: (a) i plugin creati con il Builder e salvati nel catalogo, dopo la decisione di Valerio; (b) skill, agent e comandi importati e approvati, che Plutonio impacchetta in un plugin suo copiando i file originali al commit fissato, con il testo della licenza (come fa già il Builder in modalità «trova»); (c) plugin importati e approvati composti solo da skill, agent e comandi, copiati com'erano. Licenza ignota: per l'uso personale sul proprio PC non è una ridistribuzione, quindi non blocca, ma l'anteprima lo dice.
- **Dove si installa** (ambiti di Claude Code): **in tutto Claude Code** (ambito `user`, predefinito) oppure **solo in un progetto e solo per Valerio** (ambito `local`: Claude Code scrive in `.claude/settings.local.json` del progetto, file personale che Git di solito ignora). L'ambito `project`, che scrive nel file `.claude/settings.json` condiviso con chi clona il repository, resta fuori: cambierebbe un file che finisce nel repository.
- **Ciclo completo** del master §3.3: piano → anteprima → approvazione → copia di sicurezza → preparazione e verifica in un profilo separato (quello della Fase 4) → applicazione con i comandi ufficiali, verificata passo per passo → controllo finale → registrazione. In errore: ritorno indietro in ordine inverso.
- **Disattivare e riattivare** (`claude plugin disable | enable`), **rimuovere** (`uninstall` e cancellazione dal marketplace di Plutonio dei soli file con l'impronta registrata), **aggiornare** a una nuova versione approvata, **tornare alla versione precedente** (Plutonio conserva la versione installata prima).
- **Aggiornamenti come nuove installazioni** (master §22.3): confronto file per file, cambi di permessi (strumenti degli agent, host dichiarati in `network`, tipi di componente nuovi), licenza. Se un aggiornamento chiede un permesso nuovo è fermo finché Valerio non approva quel permesso, con la differenza mostrata (T-12).
- **Protezione dalle modifiche a mano**: se un file installato da Plutonio è stato cambiato, la rimozione e l'aggiornamento si fermano e chiedono come procedere (T-11, NFR-07).
- **Profili di autonomia applicati all'installazione** (§6) e **permessi per azione** (FR-015), con il registro di ogni passo.
- **Controllo di salute** in qualunque momento: il plugin risulta a Claude Code, nella versione giusta, attivo o no come previsto, con i componenti attesi (`claude plugin details`), file del marketplace con le impronte registrate.
- **Collegamento col Builder**: dalla schermata «Pacchetto generato» il pulsante «Installa» porta al flusso di installazione (master §18.1 passo 9).
- Schermate nuove o ampliate (§5).

**Fuori** (fasi successive o dopo l'MVP)

- Orchestratore, pianificazione dei compiti, scelta automatica delle capacità, avvio di sessioni di lavoro di Claude Code: Fase 6.
- Installare hook, server MCP o LSP, monitor, eseguibili, workflow, dipendenze software: richiede la sandbox (ADR-006); FR-017 è P1 dopo l'MVP.
- Ambito `project` (file condiviso nel repository) e ambito `managed` (organizzazione).
- Installare direttamente da marketplace di terzi (per esempio aggiungere `claude-plugins-official` a Claude Code): Plutonio installa solo dal proprio marketplace, con copie fissate e verificate.
- Aggiornamenti automatici in sottofondo: ogni aggiornamento parte da Valerio. Il marketplace locale non si aggiorna da solo (comportamento predefinito di Claude Code per i marketplace non ufficiali, §13).
- Prova d'uso vero («Claude usa davvero la skill in una conversazione?»): resta strutturale come in Fase 4. Il comando `claude plugin eval` esiste nella 2.1.337, ma esegue il plugin e usa il modello: lo si valuterà per la Fase 6.
- Altri runtime (Fase 8), Second Brain completo (Fase 7).

## 4. Come funziona un'installazione

```
«Installa» (Valerio, da catalogo, scheda o Builder)
  [1] controlli: approvato? senza codice eseguibile? Claude Code pronto? nessun blocco dell'organizzazione?
  [2] piano: file da scrivere nel marketplace di Plutonio, comandi, righe che Claude Code cambierà, impronta
  [3] anteprima in parole semplici e conferma (secondo il profilo di autonomia, §6)
  [4] copia di sicurezza dei file che cambieranno, verificata rileggendola
  [5] preparazione: pacchetto scritto in una cartella temporanea, regole della Fase 3, `validate --strict`,
      prova nel profilo separato
  [6] applicazione, un passo alla volta, con controllo dopo ogni passo:
      a. copia del pacchetto nel marketplace di Plutonio (cartella nuova, impronte registrate)
      b. aggiornamento dell'elenco del marketplace
      c. solo la prima volta: `claude plugin marketplace add` (Claude Code lo dichiara nelle sue impostazioni)
      d. `claude plugin install <nome>@plutonio-local --scope user|local`
  [7] controllo finale: `plugin list --json`, `plugin details`, impronte del marketplace
  [8] esito: installato · non riuscito e annullato · da sistemare (con istruzioni)
```

- Ogni passo è un'operazione con il suo contrario (piano compensabile, master §22.2): `install` ↔ `uninstall`, `marketplace add` ↔ `marketplace remove` (solo se l'ha aggiunto Plutonio e non contiene altri plugin installati), cartella nuova ↔ cancellazione della cartella con le stesse impronte.
- Se un passo fallisce, Plutonio esegue i contrari in ordine inverso e poi confronta i file di impostazioni con la copia di sicurezza. Il confronto è **sul contenuto**, non sui byte: Claude Code riscrive il file con un'altra formattazione e lascia oggetti vuoti (`"enabledPlugins": {}`) dopo una rimozione (prova del §13). Esito: `rolled_back` se il contenuto coincide a meno di questi oggetti vuoti, altrimenti ripristino dalla copia di sicurezza se il file è rimasto come l'ha lasciato Plutonio, altrimenti `recovery_required` con l'elenco di che cosa resta da sistemare.
- Claude Code legge i plugin all'avvio: le sessioni già aperte vedono il cambiamento dopo `/reload-plugins` o un riavvio. L'esito lo dice sempre.
- Il marketplace di Plutonio è una cartella locale: secondo la documentazione (§13) Claude Code carica questi plugin **dal posto in cui sono**, quindi la cartella va trattata come intoccabile dopo l'installazione. Plutonio la controlla con le impronte a ogni controllo di salute e prima di ogni rimozione o aggiornamento.
- Nomi: il marketplace si chiama `plutonio-local`; i plugin hanno nomi univoci. Prima di installare Plutonio controlla che nessun altro plugin con lo stesso nome sia già presente (adapter-contract §4, rischio 4).
- Cartelle con spazi nel percorso (per esempio il nome utente di Windows): i percorsi passano come argomenti separati, mai dentro una riga di comando composta. Da provare sul PC (§9, P5-14).

## 5. Le schermate

| Schermata | Contenuto |
|---|---|
| **Installati** (nuova) | Che cosa ha installato Plutonio: nome, dove (tutto Claude Code o progetto), versione, attivo o no, esito dell'ultimo controllo. Pulsanti: «Controlla», «Disattiva»/«Riattiva», «Aggiorna» (se c'è una versione approvata più recente), «Torna alla versione precedente», «Rimuovi». Sotto, in sola lettura: che cosa c'è in Claude Code installato da altri |
| **Installa** (dentro la scheda, il catalogo e il Builder) | Scelta di dove installare; anteprima: che cosa verrà aggiunto, che cosa sa fare, permessi (per esempio «legge i file del progetto, non li modifica»), file di Claude Code che cambiano con le righe aggiunte, come si toglie; avvisi (licenza ignota, limiti scritti da Valerio). Pulsante di conferma |
| **Avanzamento ed esito** | I passi del §4 uno per uno; in caso di errore, che cosa è stato annullato e che cosa resta da fare, in parole semplici; promemoria `/reload-plugins` |
| **Aggiornamento** | Differenze file per file, permessi nuovi evidenziati, versione attuale e nuova |
| **Impostazioni** (ampliata) | Profilo di autonomia generale e per progetto, con la spiegazione di che cosa Plutonio fa da solo; cartella di configurazione di Claude Code trovata; copie di sicurezza delle impostazioni di Claude Code |
| **Registro** (ampliato) | Ogni installazione, con piano, approvazione, passi, esito, prove |

Se Claude Code non c'è, la versione è troppo vecchia o l'organizzazione blocca l'operazione, l'app lo dice e non finge (NFR-10, T-18).

## 6. Autonomia e approvazioni

Valerio ha scelto il profilo **Autonomo controllato** (D-07). In Fase 5 le azioni partono sempre da un suo gesto («Installa», «Rimuovi»…): l'autonomia decide **quante conferme** servono dopo quel gesto.

| Azione | Assistito | Bilanciato | Autonomo controllato |
|---|---|---|---|
| Controllo di salute, inventario, anteprima, copia di sicurezza, preparazione | da solo | da solo | da solo |
| Ritorno indietro dopo un errore | da solo | da solo | da solo |
| Installare, riattivare, aggiornare senza permessi nuovi un componente approvato e senza codice eseguibile | conferma | conferma | **da solo dopo «Installa»**, con anteprima mostrata e registro |
| Disattivare un componente installato da Plutonio | conferma | da solo | da solo |
| Rimuovere, tornare alla versione precedente | conferma | conferma | conferma |
| **Sempre con conferma esplicita**, qualunque profilo: prima installazione in assoluto (Plutonio aggiunge il suo marketplace alle impostazioni di Claude Code); aggiornamento con permessi nuovi; ripristino di un file di impostazioni dalla copia di sicurezza; qualunque cosa riguardi un file modificato a mano; tutto il §5 di `security-model.md` | conferma | conferma | conferma |

- Il profilo di un progetto non può superare quello generale (già così dalla Fase 1).
- Un'approvazione è legata all'impronta del piano, si usa una volta e scade dopo 15 minuti; se nel frattempo il piano cambia, ad esempio perché Valerio ha modificato le impostazioni di Claude Code, serve una nuova anteprima.
- Nessun componente può approvare se stesso o cambiare il proprio profilo di fiducia (T-27): il testo dei componenti non entra mai nelle decisioni dell'installatore.

## 7. Architettura

- `plutonio-adapter-claude` (crate della Fase 4) diventa l'adapter completo del contratto: `inspect_environment`, `list_installed_components`, `plan_install`, `apply_install`, `health_check`, `plan_update`/`apply_update`, `apply_disable`/`apply_enable`, `plan_remove`/`apply_remove`, `rollback`. Ogni risultato nel formato `adapter-result` già esistente.
- `plutonio-model` (lanciatore): l'elenco chiuso dei sottocomandi si allarga con quelli del §2. Profilo vero: nessun `CLAUDE_CONFIG_DIR` imposto da Plutonio (vale quello di Valerio); profilo separato: come in Fase 4.
- Nuovo modulo `plutonio-core::install`: macchina a stati dell'installazione (canonical-data-model §5: `planned → awaiting_approval → staging → validating → applying → health_check → installed`; in errore `failed → rollback_pending → rolled_back | recovery_required`; poi `disabled`, `removing → removed`), piani, impronte, copie di sicurezza, manifest dei file posseduti, collegamento alle approvazioni e al registro.
- Riuso: `generated.rs` e il pacchetto del Builder per impacchettare i componenti importati; regole della Fase 3 per la verifica; `backup.rs` per le copie di sicurezza dei dati di Plutonio prima della migrazione.
- Nessuna dipendenza esterna nuova prevista (copia di file, impronte e confronto JSON ci sono già). Se ne servisse una: versione fissata, licenza verificata, annotata in `docs/dependencies.md`.
- Nessuna rete nuova: `plutonio-fetch` resta l'unico con rete propria; i comandi `claude plugin` su un marketplace locale non scaricano nulla (§13).

## 8. Dati

Migrazione `0005`, senza toccare i dati esistenti (con copia di sicurezza automatica prima, come per le migrazioni precedenti):

- `install_plan`: componente e versione, ambito, progetto, operazioni, anteprima, approvazioni richieste, impronta, scadenza;
- `installation`: piano, stato (vincoli e transizioni nel database, come per i componenti), approvazione usata, date, esito del controllo, versione precedente per il ritorno indietro;
- `installation_step`: ogni passo con comando, esito, risposta JSON di Claude Code, durata, contrario eseguito;
- `owned_file`: file scritti da Plutonio nel suo marketplace, con impronta (manifest dei file posseduti, master §22.1);
- `settings_backup`: copie dei file di impostazioni di Claude Code prima di ogni modifica, con impronta, verificate rileggendole; conservate nei dati di Plutonio, mai mostrate per intero né scritte nel registro (possono contenere valori riservati: l'anteprima mostra solo le chiavi che cambiano);
- `marketplace_state`: elenco dei plugin nel marketplace di Plutonio e se l'ha aggiunto Plutonio.

Invarianti del database: nessuna installazione `installed` senza file posseduti e copia di sicurezza verificata (I-3); nessun passo `applying` senza approvazione con la stessa impronta; la rimozione tocca solo file in `owned_file` con impronta invariata (I-4).

Schemi JSON nuovi in `architecture/schemas/`: `install-plan`, `installation`, `owned-file`, `install-preview`, con esempi validi e non validi; nuovi comandi nello schema `ipc-request`.

## 9. Prove

| ID | Che cosa prova | Dove |
|---|---|---|
| P5-01 | T-23: componente non approvato, bloccato, con parti eseguibili o di tipo non ammesso → nessun piano, errore tipizzato, registro | cloud |
| P5-02 | Piano e anteprima: righe che Claude Code aggiungerà, file da scrivere, permessi; stessa impronta a parità di dati; impronta diversa se cambia qualcosa | cloud |
| P5-03 | Approvazione: legata all'impronta, una volta sola, scade; un piano cambiato dopo la conferma non si applica (`PLAN_HASH_MISMATCH`) | cloud |
| P5-04 | T-09: installazione riuscita in un profilo separato con Claude Code vero: file presenti, `list --json` e `details` coerenti, manifest dei file posseduti, stato `installed` | cloud (Claude Code 2.1.337) |
| P5-05 | T-10: errore simulato a ogni passo dell'applicazione → ritorno indietro completo, impostazioni equivalenti alla copia di sicurezza, stato `rolled_back` | cloud |
| P5-06 | File di impostazioni cambiato da qualcun altro durante l'operazione → nessuna sovrascrittura, stato `recovery_required` con istruzioni | cloud |
| P5-07 | T-11: file del marketplace modificato a mano → rimozione e aggiornamento si fermano e chiedono; il file non viene cancellato | cloud |
| P5-08 | T-12: aggiornamento che allarga gli strumenti di un agent o aggiunge host di rete → fermo finché il permesso nuovo non è approvato; differenze mostrate | cloud |
| P5-09 | Disattiva, riattiva, aggiorna, torna alla versione precedente, rimuovi: stato di Claude Code e di Plutonio coerenti a ogni passo; dopo la rimozione nel marketplace di Plutonio non resta nulla del componente | cloud |
| P5-10 | Ambito `local`: Claude Code scrive solo in `.claude/settings.local.json` del progetto; `.claude/settings.json` del progetto non cambia | cloud |
| P5-11 | T-17: con «Autonomo controllato» l'installazione di un componente approvato procede dopo «Installa»; prima installazione, rimozione e permessi nuovi aspettano la conferma; tutto nel registro | cloud |
| P5-12 | T-18: Claude Code assente, troppo vecchio, impostazioni dell'organizzazione che bloccano → «non supportato» o «non verificato», nessuna modifica | cloud, con `claude` finto |
| P5-13 | T-14 e T-27: un token finto nelle impostazioni di Claude Code non compare in anteprime, registro, risposte; un componente che chiede di approvarsi non cambia nulla | cloud |
| P5-14 | Interfaccia: installazione, controllo, disattivazione, aggiornamento, rimozione, errore e ritorno indietro nel browser, con un `claude` finto | cloud, e2e |
| P5-15 | Prova su Windows in un **profilo separato**: tutto il ciclo con Claude Code 2.1.332 del PC, percorsi con spazi, PowerShell; il profilo vero di Valerio resta identico | PC, con il sì di Valerio |
| P5-16 | **Prima installazione vera**: un plugin di prova minuscolo creato col Builder, installato nel Claude Code vero di Valerio; controllo di salute; Valerio apre Claude Code e vede il plugin in `/plugin`; poi rimozione; le impostazioni di Claude Code tornano equivalenti a prima | PC, con il sì di Valerio |
| P5-17 | Build, aggiornamento di Plutonio a 0.5.0 sul PC con i dati conservati (schema 5) | PC, con il sì di Valerio |

## 10. Ordine di lavoro

| Tappa | Contenuto | Si chiude con |
|---|---|---|
| 5.0 | Rilettura delle pagine ufficiali (comandi dei plugin, caricamento, impostazioni, impostazioni gestite); punti aperti del §13; schemi ed esempi; migrazione `0005` | validatore degli schemi; `cargo test` |
| 5.1 | Adapter: rilevamento, inventario, piano, anteprima, controllo di salute; lanciatore con i sottocomandi nuovi | P5-01, P5-02, P5-12, P5-13 |
| 5.2 | Installatore: approvazione, copia di sicurezza, preparazione, applicazione passo per passo, ritorno indietro | P5-03…P5-06, P5-10 |
| 5.3 | Ciclo di vita: disattiva, riattiva, aggiorna, versione precedente, rimuovi; modifiche a mano; permessi nuovi | P5-07, P5-08, P5-09 |
| 5.4 | Autonomia e permessi per azione | P5-11 |
| 5.5 | Schermate «Installati», «Installa», avanzamento, aggiornamento, impostazioni; pulsante «Installa» nel Builder | P5-14 |
| 5.6 | Prove sul PC: profilo separato, poi prima installazione vera | P5-15, P5-16 |
| 5.7 | Build, aggiornamento sul PC, riepilogo in `docs/phase-5-results.md` | P5-17 |

## 11. Che cosa serve da Valerio

1. **Ora:** l'approvazione di questo blueprint, comprese queste scelte:
   - Plutonio **modifica la configurazione del suo Claude Code vero**, solo tramite i comandi ufficiali `claude plugin`, dopo un'anteprima e con copia di sicurezza;
   - si installano solo componenti **approvati** da lui e **senza parti che eseguono codice**;
   - due posti dove installare: **tutto Claude Code** (predefinito) o **un solo progetto, solo per lui**;
   - con il suo profilo «Autonomo controllato», dopo «Installa» Plutonio procede da solo per i componenti approvati; chiede sempre conferma per la prima installazione, per rimozioni, ritorni alla versione precedente e permessi nuovi;
   - l'orchestratore passa alla Fase 6, come nel §30 del master.
2. **Alla tappa 5.6:** un «sì» scritto per la prova nel profilo separato sul PC (P5-15), e un altro «sì» scritto per la **prima installazione vera** nel suo Claude Code (P5-16). Nessuna delle due usa l'abbonamento (i comandi `claude plugin` non chiamano il modello), salvo che Valerio voglia provare il plugin in una conversazione.
3. **Alla tappa 5.7:** un «sì» scritto per aggiornare Plutonio sul PC.
4. Nessuna spesa nuova, nessun account nuovo, nessuna credenziale, nessuna rete nuova.

## 12. Rischi e punti aperti

| Rischio | Come lo si tiene sotto controllo |
|---|---|
| Plutonio rovina le impostazioni di Claude Code | Nessuna scrittura diretta; copia di sicurezza verificata; confronto sul contenuto; ripristino solo se il file non è cambiato nel frattempo; prove P5-05, P5-06 |
| Il ritorno indietro non è perfetto: Claude Code lascia oggetti vuoti nelle impostazioni e la copia in cache della versione tolta per 14 giorni (§13) | Lo si considera equivalente e lo si dichiara nell'esito; la cache la pulisce Claude Code da solo |
| Rimuovere il marketplace di Plutonio disinstalla tutti i suoi plugin, ma lascia attivi nei progetti i riferimenti in ambito `project`/`local` (prova del §13) | Plutonio rimuove il marketplace solo quando non resta nessun suo plugin, e prima disinstalla ambito per ambito |
| La cartella del marketplace è letta «sul posto»: un file cambiato lì cambia subito il plugin | Impronte registrate, controllate a ogni controllo di salute; la cartella è solo di Plutonio |
| Formato dei comandi o dei file di Claude Code cambia | Versione minima controllata; uso di `--json`; argomenti in un solo punto; il profilo vero non si legge per indovinare: si usano `list --json` e `details` |
| Claude Code aperto durante l'installazione | Il cambiamento vale dalla sessione successiva o dopo `/reload-plugins`; l'esito lo dice |
| Impostazioni gestite dall'organizzazione | Rilevate prima; errore `BLOCKED_BY_MANAGED_POLICY`. Sul PC di Valerio non sono attese (da verificare alla 5.0) |
| Valori riservati nel `settings.json` di Valerio | Le copie restano nei dati di Plutonio sul PC; l'anteprima e il registro mostrano solo le chiavi che cambiano; mascheramento e prova T-14 |
| La modalità automatica di Claude Code sul PC rifiuta gli script che installano | Come nelle fasi 4: Valerio lancia a mano gli script delle tappe 5.6 e 5.7, con il comando esatto pronto |

Decisioni ancora aperte e non necessarie per questa fase: D-05, ADR-006 (sandbox), ADR-009 (doppioni con il modello), firma del programma, unione dei rami in `main`.

## 13. Fonti verificate (7 dicembre 2026)

- Comandi dei plugin — https://code.claude.com/docs/en/plugins/cli-reference.md: codici d'uscita 0/1; `--scope` vale `user`, `project`, `local` e indica il file di impostazioni in cui il comando scrive (`update` anche `managed`); `install` predefinito `user`; `uninstall` da un solo ambito, con `--keep-data`, e se è l'ultimo ambito cancella opzioni, segreti e dati del plugin; errore `settings_still_on` dalla 2.1.282; `enable`/`disable` senza `--scope` cercano local, project, user; risultato `--json` su una riga.
- Caricamento — https://code.claude.com/docs/en/plugins/loading.md: `marketplace add` scrive il marketplace in `extraKnownMarketplaces` delle impostazioni utente; precedenza `user` < `project` < `local` < `flag` < `managed`; i plugin di un marketplace aggiunto da una cartella locale «si caricano sul posto», le modifiche valgono al successivo avvio o `/reload-plugins` senza cambiare versione; dopo un aggiornamento o una disinstallazione la versione precedente in cache riceve `.orphaned_at` e viene cancellata dopo 14 giorni; i marketplace non ufficiali non si aggiornano da soli; con `strictKnownMarketplaces` o `blockedMarketplaces` l'organizzazione può bloccare un marketplace.
- Manifest — https://code.claude.com/docs/en/plugins-reference: campo `network` (host dichiarati, dalla 2.1.328, non concede né blocca), `engines` (dalla 2.1.323), `dependencies`, `userConfig` con `sensitive`.
- `claude plugin --help` e `claude plugin <sottocomando> --help` di Claude Code 2.1.337 (in cloud): presenti `install`, `uninstall` (`--keep-data`, `--scope`, `--json`), `enable`, `disable` (`--scope`, `--json`), `update` (`--scope`, `--json`), `list --json`, `details`, `marketplace add|remove|list` (`--scope`, `--json`), `validate --strict`, ed `eval` (esegue i casi di prova di un plugin, fuori da questa fase).

**Prova dal vero in cloud** (Claude Code 2.1.337, profilo separato con `CLAUDE_CONFIG_DIR`, plugin di prova `plutonio-demo` in un marketplace locale, nessuna chiamata al modello):

| Comando | Effetto osservato |
|---|---|
| `marketplace add <cartella>` | `extraKnownMarketplaces.plutonio-local` con `source: directory` nel `settings.json` dell'utente; `known_marketplaces.json` |
| `install … --scope user` | `enabledPlugins["plutonio-demo@plutonio-local"]: true`; copia in `plugins/cache/plutonio-local/plutonio-demo/0.1.0/`; `list --json` riporta `installPath` (cache) e `readFromFolder` (cartella del marketplace) |
| `disable` / `enable` | il valore in `enabledPlugins` passa a `false` e torna `true` |
| versione 0.2.0 nel manifest + `update` | `updateOutcome: "updated"`, 0.1.0 → 0.2.0, nuova cartella in cache, «Restart to apply changes» |
| versione riportata a 0.1.0 + `update` | ritorno a 0.1.0 riuscito: il ritorno alla versione precedente funziona con lo stesso comando |
| `install … --scope project` | scrive solo `.claude/settings.json` del progetto |
| altre chiavi già presenti in `settings.json` (`theme`, `permissions`) | conservate; il file viene però **riformattato** (rientro da 4 a 2 spazi, ordine delle chiavi cambiato) |
| `uninstall` + `marketplace remove` partendo da `{"theme":"dark"}` | restano `"enabledPlugins": {}` e `"extraKnownMarketplaces": {}`; cache con `.orphaned_at` |
| `marketplace remove` con il plugin ancora installato | disinstalla il plugin dall'ambito `user`, ma il riferimento in `.claude/settings.json` del progetto resta |

**Non ancora verificato** (tappa 5.0 e prove sul PC): ambito `local` dal vero; comportamento su Windows con percorsi con spazi e barre rovesciate; se l'app desktop di Claude usa gli stessi file `~/.claude` del comando `claude`; versione minima di Claude Code per ciascuna opzione usata (sul PC c'è la 2.1.332, sopra tutte le versioni minime citate); presenza di impostazioni gestite sul PC; se `CLAUDE_CONFIG_DIR` è impostata nell'ambiente di Valerio.

## 14. Quando la Fase 5 è finita

1. Tutte le prove del §9 eseguite, con esito e prove in `docs/phase-5-results.md`; i limiti dichiarati.
2. Sul PC di Valerio un componente approvato è stato installato nel suo Claude Code vero, controllato, e rimosso o lasciato installato secondo la sua scelta, con le impostazioni di Claude Code equivalenti a prima dopo la rimozione.
3. Matrice dei requisiti, decisioni, dipendenze e `CLAUDE.md` aggiornati; MVP completo.
4. Valerio conferma la chiusura.
