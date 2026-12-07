# Risultati della Fase 5 — Installazione sicura in Claude Code

Blueprint: `specs/phase-5-blueprint.md` (approvato, D-23). Ogni tappa riporta che cosa è stato provato, dove, con quale esito e che cosa resta da provare.

## Tappa 5.0 — fonti, schemi, migrazione

### Fonti rilette (7 dicembre 2026)

Pagine ufficiali di Claude Code: comandi dei plugin (https://code.claude.com/docs/en/plugins/cli-reference.md), caricamento (https://code.claude.com/docs/en/plugins/loading.md), manifest (https://code.claude.com/docs/en/plugins-reference); `claude plugin <sottocomando> --help` di Claude Code 2.1.337. Fatti e citazioni nel §13 del blueprint.

### Prove dal vero in cloud (Claude Code 2.1.337, profili separati con `CLAUDE_CONFIG_DIR`, nessuna chiamata al modello)

Il ciclo completo (aggiunta del marketplace locale, installazione, disattivazione, riattivazione, aggiornamento, ritorno alla versione precedente, disinstallazione, rimozione del marketplace) è nel §13 del blueprint. In più, alla tappa 5.0, l'**ambito `local`**, che il blueprint segnava come non ancora verificato:

| Passo | Effetto osservato |
|---|---|
| `install … --scope local` lanciato dalla cartella del progetto | crea `.claude/settings.local.json` con `enabledPlugins["plutonio-demo@plutonio-local"]: true`; `.claude/settings.json` del progetto **identico**; nel `settings.json` dell'utente solo la dichiarazione del marketplace (aggiunta prima) |
| `list --json` | `scope: "local"`, con `projectPath` uguale alla cartella del progetto, anche se lanciato da un'altra cartella |
| `uninstall … --scope local` | `settings.local.json` resta, con `"enabledPlugins": {}` |

Conseguenze per il codice (dentro il blueprint):

- il comando per l'ambito `local` va lanciato con la cartella del progetto come cartella di lavoro (il lanciatore usa oggi una cartella vuota: per questi comandi la cartella di lavoro è il progetto, e il comando resta senza shell e con argomenti fissi);
- se `settings.local.json` non esisteva prima, dopo la rimozione resta un file con un oggetto vuoto. Il confronto sul contenuto lo considera equivalente; Plutonio lo cancella solo se il file contiene esattamente ciò che Claude Code vi ha lasciato (è il caso «ripristino dalla copia di sicurezza a file invariato» del blueprint §2), altrimenti lo lascia e lo dice.

### Schemi

Quattro schemi nuovi in `architecture/schemas/`, con 9 esempi validi e 18 non validi:

- `install-plan`: azione, componente, plugin, ambito (`user` o `local`, `project` rifiutato), operazioni con il loro contrario, cambi di impostazioni attesi (solo `enabledPlugins` ed `extraKnownMarketplaces`), file nel marketplace con impronta, permessi, approvazioni richieste, impronta del piano, scadenza. Regole: `local` solo con progetto; rimozione e ritorno alla versione precedente sempre con conferma; un permesso nuovo chiede `new_permission`; aggiungere il marketplace a Claude Code chiede `first_install`; percorsi solo relativi al marketplace, senza `..`, lettere di unità o barre rovesciate; nessuna operazione di scrittura diretta delle impostazioni.
- `installation`: stati del modello canonico, passi con esito e contrario, controllo di salute; `installed` solo con copia di sicurezza, approvazione e controllo riuscito (I-3); da `applying` in poi serve l'approvazione; errori e «da sistemare» con motivo ed elenco.
- `owned-file`: manifest dei file posseduti; un file `created` non può avere un'impronta precedente (nessuna sovrascrittura).
- `install-preview`: anteprima per l'interfaccia, solo tipi senza codice eseguibile; se serve conferma, c'è il motivo.

`python3 execution/validation/validate_schemas.py`: **138/138** (111 precedenti + 27).

### Migrazione `0005_install.sql`

Tabelle `install_plan`, `settings_backup`, `installation`, `installation_state_transition`, `installation_step`, `owned_file`, `marketplace_state`. Regole nel database:

- piano immutabile, impronta unica; solo ambiti `user` e `local` (con progetto);
- nessun piano di installazione per versioni non approvate (`component_not_approved`) o con superfici eseguibili (`unsupported_component_type`) (T-23);
- transizioni dell'installazione solo quelle del modello canonico;
- `applying` solo con un'approvazione dell'utente per quel piano **e per la stessa impronta**, e con la copia di sicurezza verificata (vincoli 2 e 3);
- `installed` solo con controllo di salute `ok` e, per installazioni e aggiornamenti, con file posseduti registrati (I-3);
- un'approvazione vale per una sola installazione;
- percorsi dei file posseduti senza `/` iniziale, `..`, barre rovesciate o lettere di unità;
- copia di sicurezza: un file esistente ha impronta e percorso; un file assente è registrato come tale.

Prove nuove in `app/core/tests/install_store.rs` (4): passaggio dallo schema 4 allo schema 5 con i dati conservati; regole del piano; regole dell'installazione; regole della copia di sicurezza. Aggiornate a schema 5 le prove che controllano la versione dello schema.

`cd app && cargo test`: **164/164** (160 + 4), con Claude Code 2.1.337 nel PATH.

**Tappa 5.0 conclusa.** Restano da verificare sul PC (tappa 5.6): percorsi con spazi e barre rovesciate su Windows, cartella di configurazione in uso, impostazioni gestite, se l'app desktop di Claude usa gli stessi file del comando `claude`.

## Tappa 5.1 — adapter: rilevamento, inventario, piano, anteprima, controllo di salute

Codice nuovo o esteso:

- `app/model/src/claude.rs`: elenco chiuso dei sottocomandi ampliato come nel blueprint §2 (`marketplace add --scope user`, `marketplace remove --scope user`, `marketplace list`, `install`/`uninstall`/`enable`/`disable`/`update` con `--scope user|local`, `details`), sempre con `--json` dove esiste; ambiti solo `user` e `local` (tipo `Scope`); nomi solo in kebab-case. Nuova destinazione `CliTarget`: profilo (nessun `CLAUDE_CONFIG_DIR` = profilo vero dell'utente) e cartella di lavoro (vuota, oppure la cartella del progetto per l'ambito `local`). Nessun processo nuovo: sempre e solo `claude`, senza shell, senza `ANTHROPIC_API_KEY`.
- `app/adapter-claude/src/environment.rs` (solo lettura): cartella di configurazione (`CLAUDE_CONFIG_DIR` o `~/.claude`), lettura dei file JSON di Claude Code senza modificarli, confronto sul contenuto delle impostazioni (formattazione, ordine e oggetti vuoti lasciati da Claude Code non contano), impostazioni gestite dai file di sistema (`managed-settings.json` e `managed-settings.d/`: `strictKnownMarketplaces`, `blockedMarketplaces`, `enabledPlugins` a `false`; registro di Windows e impostazioni dal server: `not_verified`, fa fede il rifiuto del comando ufficiale), `inspect_environment`, `list_installed_components`, `health_check`.
- `app/adapter-claude/src/plan.rs` (funzioni pure): piano (`install-plan`) e anteprima (`install-preview`) per installare, aggiornare, riattivare, disattivare, rimuovere, tornare alla versione precedente; operazioni con il loro contrario; cambi attesi nelle sole chiavi `enabledPlugins` ed `extraKnownMarketplaces`; conferme richieste (`first_install`, `remove`, `rollback_version`, `new_permission`, `manual_change`); impronta su JSON canonico (chiavi ordinate a ogni livello), senza identificativo e orari.

Scoperta con Claude Code 2.1.337 in cloud: `claude plugin details` **non trova i plugin installati in ambito `local`**, nemmeno se lanciato dalla cartella del progetto («Plugin … not found»), mentre `list --json` li elenca. Per l'ambito `local` il controllo dei componenti si fa quindi sui file del marketplace di Plutonio (con le impronte), e il risultato lo dice. Inferenza non verificata: potrebbe dipendere dalla fiducia della cartella del progetto, che Plutonio non concede.

| Prova | Esito |
|---|---|
| P5-02 piano e anteprima conformi agli schemi; prima installazione con `marketplace_add` e conferma `first_install`; stessa impronta con altro identificativo e orari; impronta diversa se cambia un file o se il marketplace è già noto | ok |
| P5-02 ambito `local` (file personale del progetto, argomento `--scope local`), rimozione (conferma `remove`, voce tolta), aggiornamento con permesso di rete nuovo (conferma `new_permission`, «NUOVO» nell'anteprima, T-12), disattivazione (contrario `plugin_enable`), file cambiato a mano (conferma `manual_change`, T-11) | ok |
| piano rifiutato: già installato, non installato, `local` senza progetto, percorsi `../x`, `/abs`, `C:/x`, `a\b`, `a//b`, nome non in kebab-case | ok |
| regola della cartella di configurazione; confronto sul contenuto; file assente, illeggibile, con BOM | ok |
| P5-12 impostazioni gestite: elenco ammesso senza cartelle locali → blocco; con cartelle locali → nessun blocco; plugin spento dall'organizzazione; file illeggibile → ci si ferma | ok |
| P5-12 / P5-13 ispezione senza Claude Code → `not_verified`; impostazioni illeggibili → `failed`; organizzazione che blocca → `BLOCKED_BY_MANAGED_POLICY`; un token finto nelle impostazioni non compare nel risultato (escono solo le chiavi dei plugin); nessun comando avviato | ok |
| inventario: plugin di Plutonio riconosciuti, gli altri con provenienza `unknown`, skill sciolte elencate; profilo vero senza `CLAUDE_CONFIG_DIR` | ok |
| controllo di salute: ok; file cambiato a mano → `failed` con «modificato»; versione e stato diversi → solo quei controlli falliti; senza Claude Code → `not_verified` | ok |
| elenco chiuso ampliato: argomenti esatti, `project` impossibile, nomi non ammessi rifiutati | ok |
| **con Claude Code vero 2.1.337**, profilo separato: marketplace locale, installazione in ambito `local` lanciata dalla cartella del progetto (`.claude/settings.local.json` creato, `.claude/settings.json` assente), inventario, controllo di salute `ok`, ispezione con la dichiarazione del marketplace | ok |

P5-01 (T-23) è già garantita nel database dalla migrazione 0005 (tappa 5.0); il rifiuto con errore tipizzato e registro arriva con l'installatore (tappa 5.2).

`cd app && cargo test`: **174/174** (164 + 10). Validatore degli schemi: 138/138 (invariato).

## Tappa 5.2 — installatore: approvazione, copia di sicurezza, applicazione, ritorno indietro

Codice nuovo: crate `app/installer` (`plutonio-installer`). Scostamento dal blueprint (§7 indicava `plutonio-core::install`): l'installatore sta in un crate a parte perché deve avviare `claude` attraverso `plutonio-model`, e il core resta senza processi esterni. Nessuna dipendenza esterna nuova (`docs/dependencies.md` invariato).

- `prepare_install`: controllo T-23 (solo versioni «approvate» o «approvate con limiti», niente parti eseguibili; errore tipizzato `COMPONENT_NOT_APPROVED` / `UNSUPPORTED_COMPONENT_TYPE` e voce nel registro), blocchi dell'organizzazione, lettura delle impostazioni e di `marketplace list` / `plugin list`, piano e anteprima (tappa 5.1), salvataggio del piano immutabile e dell'installazione in `awaiting_approval`. Non cambia nulla.
- `approve`: approvazione dell'utente legata all'impronta vista, scade con il piano (15 minuti), una volta sola.
- `execute`: ricalcola il piano e confronta l'impronta (`PLAN_HASH_MISMATCH` se il mondo è cambiato dopo la conferma); copia di sicurezza delle impostazioni toccate (utente e, per l'ambito `local`, `.claude/settings.local.json` del progetto), riletta e confrontata; copia del pacchetto con controllo delle impronte, `claude plugin validate --strict` e prova d'installazione nel profilo separato; poi i passi del piano uno per uno: scrittura dei file in una cartella nuova del marketplace di Plutonio (`<dati>/claude-marketplace`, registrati come file posseduti), indice del marketplace, `marketplace add` (solo la prima volta), `plugin install --scope user|local` (per `local` lanciato dalla cartella del progetto); controllo di salute.
- In errore: contrari in ordine inverso (`uninstall`, `marketplace remove`, indice di prima, file posseduti tolti solo se ancora con l'impronta registrata). Se un comando di Claude Code fallisce dopo aver già scritto, Plutonio tenta comunque di annullarlo. Poi confronto sul contenuto con la copia di sicurezza: uguale → `rolled_back`; diverso → **nessuna sovrascrittura**, stato `recovery_required` con l'elenco di che cosa resta e dove sta la copia. Un `settings.local.json` creato da Claude Code e rimasto con il solo `{"enabledPlugins": {}}` viene tolto, perché prima non c'era.
- Plutonio non scrive mai nei file di Claude Code: li cambia solo Claude Code con i suoi comandi.

Formato `--json` verificato in cloud il 2026-12-07 con Claude Code 2.1.337: una riga JSON su stdout con `outcome` `ok` o `failed`, e in errore `failureCode` (per esempio `not_found`, `not_installed`) e uscita 1. Un `uninstall` che trova il plugin già tolto risponde `not_installed`: per il ritorno indietro conta come riuscito. Un plugin senza `author` non passa `validate --strict` (avviso trattato come errore).

| Prova | Esito |
|---|---|
| P5-01 componente non approvato → nessun piano, `COMPONENT_NOT_APPROVED`, voce `install.refused` nel registro, nessun comando avviato; il database rifiuta comunque il piano | ok |
| P5-03 conferma senza impronta giusta rifiutata; seconda conferma rifiutata; senza conferma non parte; dopo la conferma il marketplace risulta aggiunto da altri → `PLAN_HASH_MISMATCH`, nessun comando che cambia qualcosa | ok |
| P5-04 (Claude Code finto) quattro passi, 3 file posseduti, indice del marketplace, impostazioni con il plugin attivo, approvazione consumata, copia di sicurezza verificata, voce `install.installed` | ok |
| P5-05 errore simulato a ogni passo (file, indice, `marketplace add`, `install`, controllo finale) → `rolled_back`, impostazioni equivalenti alla copia (altre chiavi conservate), marketplace di Plutonio vuoto, niente installato | ok (5/5) |
| P5-05 `install` che fallisce dopo aver scritto → annullato, `rolled_back` | ok |
| P5-06 impostazioni cambiate da altri durante l'operazione → `recovery_required`, il cambiamento altrui resta, copia di sicurezza identica all'originale | ok |
| P5-10 (Claude Code finto) ambito `local`: cambia solo `settings.local.json`, `settings.json` del progetto identico byte per byte, impostazioni dell'utente senza il plugin; in errore il file locale torna assente | ok |
| **Claude Code vero 2.1.337**, profili separati: P5-04 installazione in ambito user con controllo di salute tutto ok; P5-05 errore al controllo finale → disinstallato e marketplace tolto, impostazioni equivalenti a quelle di prima; P5-10 ambito `local` con `settings.json` del progetto invariato | ok |

Tutti i risultati di `get` rispettano lo schema `installation`; piano e anteprima gli schemi `install-plan` e `install-preview`.

`cd app && cargo test`: **182/182** (174 + 8), con Claude Code 2.1.337 nel PATH.

## Tappa 5.3 — ciclo di vita: disattiva, riattiva, aggiorna, versione precedente, rimuovi

Codice: `app/installer/src/lib.rs` esteso. Ogni operazione (`Request`: installa, aggiorna, torna alla versione precedente, riattiva, disattiva, rimuovi) è un piano nuovo con la sua installazione, legata a quella attiva (`previous_installation_id`); lo stesso ciclo della tappa 5.2 vale per tutte: anteprima, conferma legata all'impronta, copia di sicurezza, passi con il loro contrario, controllo finale.

- **Disattiva / riattiva**: `claude plugin disable | enable`; stato finale `disabled` / `installed`. Riattivare richiede che il componente sia ancora approvato (T-23).
- **Aggiorna**: la cartella della versione attiva viene **spostata** nei dati di Plutonio (`install-versions/`), poi i file nuovi e `claude plugin update`. In errore tornano i file di prima e Claude Code viene riallineato con un altro `update`. Stessa versione o nome diverso → rifiutato.
- **Torna alla versione precedente**: è un aggiornamento verso il pacchetto installato prima (Plutonio lo conserva); chiede sempre conferma.
- **Rimuovi**: `claude plugin uninstall`, poi Plutonio toglie dal suo marketplace **solo i file con l'impronta registrata** e rifà l'indice; chiede sempre conferma. Il controllo finale verifica che Claude Code non elenchi più il plugin e che non resti alcun file di Plutonio.
- **Modifiche a mano (T-11)**: prima di ogni operazione Plutonio confronta i file del plugin con le impronte registrate. Se qualcosa è cambiato, il piano lo dice e richiede la conferma `manual_change`; alla rimozione il file cambiato **resta**, all'aggiornamento la vecchia cartella con il file cambiato resta nei dati di Plutonio (il risultato dice dove). Un cambiamento fatto dopo la conferma fa scadere il piano (`PLAN_HASH_MISMATCH`).
- **Permessi nuovi (T-12)**: i permessi (strumenti degli agent, host di rete del manifest) si confrontano con quelli della versione installata; quelli nuovi sono segnati `new`, l'anteprima li mostra come «NUOVO» e il piano richiede la conferma `new_permission`.
- Un'operazione alla volta: se un'altra è in corso, la seconda è rifiutata. Un'operazione parte solo dall'installazione attiva (non da una superata o rimossa).

Correzione alla migrazione 0005 (mai uscita sul PC): l'impronta del piano non è più unica nel database, perché lo stesso piano si può ripetere (nuovo tentativo dopo un ritorno indietro, disattiva e riattiva più volte). L'approvazione resta legata al singolo piano e si usa una volta sola (trigger `approval_already_used`, provato).

Verificato in cloud il 2026-12-07 con Claude Code 2.1.337: `update --json` risponde con `updateOutcome` (`updated` o `up_to_date`), `oldVersion`, `newVersion`, e funziona anche verso una versione più bassa; `disable` su un plugin già disattivato risponde `failed` con `failureCode: already_in_goal_state`.

| Prova | Esito |
|---|---|
| P5-09 (Claude Code finto) installa → disattiva (senza conferma) → riattiva → aggiorna a 0.2.0 → torna a 0.1.0 (con conferma) → rimuovi (con conferma): impostazioni e file coerenti a ogni passo; dopo la rimozione cartella del plugin assente, indice vuoto, 3 file registrati come tolti; operazioni da un'installazione superata o rimossa rifiutate | ok |
| **P5-09 con Claude Code vero 2.1.337**, profilo separato: stesso ciclo completo | ok |
| P5-05 errore durante l'aggiornamento → `rolled_back`, file e versione di prima sia nel marketplace sia per Claude Code; l'installazione di prima resta attiva | ok |
| P5-07 file cambiato a mano: aggiornamento con conferma `manual_change`, vecchia cartella conservata con il file cambiato; rimozione con conferma, il file cambiato resta e gli altri spariscono; cambiamento dopo la conferma → `PLAN_HASH_MISMATCH`, nulla toccato | ok |
| P5-08 agent nuovo → `new_permission`; agent che passa a scrivere e host di rete nuovo → due permessi segnati nuovi, «NUOVO» nell'anteprima, conferma necessaria | ok |
| P5-03 (aggiornata) stesso piano preparato due volte: ammesso; approvazione riusata su un'altra installazione: rifiutata dal database | ok |

`cd app && cargo test`: **187/187** (182 + 5), con Claude Code 2.1.337 nel PATH.

## Tappa 5.4 — autonomia, permessi per azione, componenti importati

**Autonomia (blueprint §6, T-17).** Il profilo in vigore (quello generale, o quello del progetto se più prudente) decide se, dopo il gesto dell'utente, serve una conferma in più:

- `plutonio-core::policy`: azioni `install.install`, `install.enable`, `install.update` libere solo con «Autonomo controllato»; `install.disable` libera con «Bilanciato» e «Autonomo controllato»; `install.remove` e `install.rollback_version` mai silenziose.
- Il piano riporta la conferma chiesta dal profilo (`install` in `required_approvals`), accanto a quelle sempre obbligatorie (`first_install`, `new_permission`, `manual_change`, `remove`, `rollback_version`). Cambiare profilo dopo l'anteprima cambia l'impronta: serve un'anteprima nuova.
- `run_if_allowed`: se il piano non chiede conferme, il gesto («Installa», «Disattiva»…) è registrato come approvazione dell'utente e l'operazione parte; altrimenti si ferma con l'elenco delle conferme che servono, e l'attesa finisce nel registro (`install.confirmation_required`).

**Componenti importati (blueprint §3 b, c).** `wrap_component` prepara un pacchetto installabile da un componente importato e approvato (tabella nuova `wrapped_package` nella migrazione 0005, piano con `target.kind = component_version`):

- skill, agent, comandi: impacchettati in un plugin di Plutonio (`plutonio-<nome>`, versione 0.1.0) con le stesse funzioni del Builder in modalità «trova»: file originali copiati byte per byte al commit dell'importazione, testo della licenza in `licenses/`, README con fonte e commit, `plutonio.json` con le impronte;
- plugin: copiato com'è, solo se contiene skill, agent, comandi, documenti e licenze; rifiutato se ha file eseguibili o di configurazione attiva (hook, `.mcp.json`, `.lsp.json`, script…), la sintassi che esegue comandi, elementi non importati, oppure se non dichiara nome e versione `x.y.z`.

Scoperta: il campo `has_executable_surface` della **versione del plugin** non copre gli hook contenuti nel plugin (il plugin di prova con `hooks/hooks.json` ha 0). Per i plugin copiati il controllo che conta è quindi quello sui file, fatto qui; il rifiuto è provato.

Limiti dichiarati: un plugin importato che non passa `claude plugin validate --strict` (per esempio senza `author` o senza `version`) non si installa, e Plutonio lo dice; un componente impacchettato ha sempre versione 0.1.0, quindi una versione nuova dello stesso componente si installa togliendo la precedente (l'aggiornamento diretto vale per i pacchetti del Builder).

| Prova | Esito |
|---|---|
| P5-11 «Autonomo controllato»: prima installazione ferma (`first_install`) e nessun comando partito; dopo la conferma installato; disattiva, riattiva, aggiornamento senza permessi nuovi e seconda installazione procedono dopo il gesto; aggiornamento con permesso nuovo, ritorno alla versione precedente e rimozione aspettano la conferma; 8 operazioni = 8 approvazioni dell'utente consumate, 4 attese annotate, catena del registro integra | ok |
| P5-11 «Bilanciato»: riattivare chiede conferma, disattivare no; «Assistito»: anche disattivare chiede conferma; progetto «Assistito» con profilo generale «Autonomo controllato»: l'installazione in quel progetto chiede conferma | ok |
| componente non approvato → nessun pacchetto (`COMPONENT_NOT_APPROVED`); skill impacchettata con manifest, README, provenienza, file originali e licenza; preparata una volta sola; agent impacchettato; plugin copiato com'è (5 file); plugin con hook approvato → rifiutato (`UNSUPPORTED_COMPONENT_TYPE`, indica `hooks/hooks.json`) | ok |
| **Claude Code vero 2.1.337**, profilo separato: skill importata e plugin importato installati (piano e anteprima conformi agli schemi, attivi nelle impostazioni), poi rimossi; marketplace di Plutonio vuoto alla fine | ok |

`cd app && cargo test`: **190/190** (187 + 3). Validatore degli schemi: 138/138.

## Tappa 5.5 — schermate e prova nel browser (7 dicembre 2026)

**Comandi dell'interfaccia.** Sette comandi nuovi nel contratto (`architecture/schemas/ipc-request.schema.json`, ora 61 comandi; 7 esempi validi e 6 non validi in più): `install_environment`, `install_list`, `install_prepare`, `install_run`, `install_get`, `install_check`, `install_backups`. Stanno in `app/installer/src/host.rs` (`InstallHost`, sopra l'host del Builder): le richieste fuori dal contratto sono rifiutate prima di arrivare al codice; `install_run` parte solo con l'impronta del piano che la persona ha visto (`confirmed_plan_hash`) oppure, senza, solo se il piano non chiede conferme; se il Builder sta usando Claude Code l'installatore aspetta. L'app desktop (`app/desktop`) usa lo stesso host, ma **non è stata compilata**: si compila solo su Windows (tappa 5.7).

**Schermate.**

- «Installati» (nuova): che cosa Plutonio ha messo in Claude Code (dove, versione, stato, ultimo controllo), con «Controlla», «Disattiva»/«Riattiva», «Aggiorna alla…», «Torna alla versione precedente», «Rimuovi»; sotto, in sola lettura, gli altri plugin e le skill sciolte che Claude Code ha già.
- «Installa in Claude Code…» nella scheda del catalogo (solo per componenti approvati) e nel pacchetto del Builder: scelta del posto (tutto Claude Code, oppure un solo progetto e solo per te), anteprima (che cosa fa, che cosa viene aggiunto, permessi con «NUOVO», righe delle impostazioni che cambiano, file, avvisi, come si toglie), riquadro «Serve la tua conferma» con i motivi, poi i passi uno per uno e l'esito, compreso «Non riuscito: tutto è tornato come prima».
- «Impostazioni e dati»: sezione «Installazioni in Claude Code» (profilo usato, stato, cartella di Plutonio, copie di sicurezza delle impostazioni, spiegazione di che cosa chiede conferma con ogni profilo).
- «Registro attività»: per le operazioni di installazione, «Vedi piano, passi ed esito».

**Prova nel browser (P5-14).** `node e2e/run.mjs` con il `claude` finto esteso: i sottocomandi `claude plugin` rispondono nel formato `--json` verificato su Claude Code 2.1.337, tengono lo stato per profilo e scrivono `settings.json` e `.claude/settings.local.json` come quello vero. Il ponte di sviluppo rifiuta di partire senza `PLUTONIO_INSTALL_PROFILE`, così la prova non può toccare un profilo vero.

| Prova | Esito |
|---|---|
| pacchetto non approvato: l'anteprima è rifiutata («Si installano solo componenti che hai approvato»), nessun comando parte; «Installati» vuoto | ok |
| dopo verifica e approvazione nella scheda: anteprima con posto, componente, permessi, righe delle impostazioni, conferma «prima installazione»; nulla cambia prima della conferma; 4 passi riusciti, stato «Attivo», invito a `/reload-plugins`; nelle impostazioni solo la riga del plugin e l'elenco di Plutonio, il resto invariato | ok |
| «Installati»: riga con posto e stato; «Controlla» → «a posto»; «Disattiva» e «Riattiva» senza conferma in più, riflessi nelle impostazioni di Claude Code | ok |
| file modificato a mano: il controllo segnala il problema; «Rimuovi» chiede conferma e avvisa del file; dopo la rimozione il file modificato resta, i file di Plutonio no, la riga nelle impostazioni è tolta | ok |
| errore durante l'installazione: «Non riuscito: tutto è tornato come prima», 2 passi annullati e 1 non riuscito, impostazioni identiche a prima, nessun file rimasto | ok |
| installazione dal catalogo in un solo progetto: scritta solo in `.claude/settings.local.json` del progetto, non nel file condiviso né nelle impostazioni dell'utente; «Installati» mostra il progetto; sezione nelle impostazioni con le copie di sicurezza; registro con piano, passi ed esito | ok |

Prova in più con **Claude Code vero 2.1.337** in un profilo separato (`installer/tests/host.rs`): gli stessi comandi dell'interfaccia dall'inizio alla fine (ambiente, elenco, anteprima conforme allo schema, rifiuto senza conferma e con impronta sbagliata senza cambiare nulla, installazione, controllo, copie di sicurezza, disattivazione senza conferma, rimozione solo con conferma, impostazioni tornate senza il plugin).

Difetti trovati dalla prova e corretti: un avviso ripetuto due volte nell'anteprima; la prova del contratto contava 54 comandi.

Limite dichiarato: **«Aggiorna» non è provato nel browser.** Il Builder dà sempre la versione 0.1.0, quindi nell'app oggi il pulsante «Aggiorna alla…» non compare mai; l'aggiornamento e il ritorno alla versione precedente sono provati nel motore (tappa 5.3, anche con Claude Code vero) e passano dagli stessi comandi dell'interfaccia. Far crescere la versione nel Builder è una modifica da proporre.

`cd app && cargo test`: **191/191** (190 + 1). Prova nel browser: **36/36** (30 + 6), immagini 28–34 in `app/ui/e2e/screenshots/`. Validatore degli schemi: 151/151. `npx tsc --noEmit`: pulito.

## Tappa 5.6 — prove sul PC: preparazione in cloud (7 dicembre 2026)

**Difetto trovato preparando la prova e corretto.** Dopo la rimozione dell'ultimo plugin, nelle impostazioni di Claude Code restava la riga `extraKnownMarketplaces.plutonio-local` (l'elenco di Plutonio): il blueprint (§12) dice che Plutonio la toglie quando non resta nessun suo plugin. Ora il piano di rimozione dell'ultimo plugin, se l'elenco l'ha aggiunto Plutonio, comprende `claude plugin marketplace remove plutonio-local --scope user --json` (con il suo contrario `marketplace add`), l'anteprima mostra la riga «tolta», e l'installazione successiva è di nuovo una «prima installazione» con conferma. Prove aggiornate: P5-11 (la reinstallazione dopo l'ultima rimozione aspetta `first_install`; attese annotate 5), comandi dell'interfaccia con Claude Code vero (riga assente dopo la rimozione, passo `marketplace_remove` presente), prova nel browser (riga assente; ritorno indietro con 3 passi annullati).

**Strumenti per il PC.**

- `app/installer/examples/p5_pc.rs`: la prova vera e propria, con tre modi (`separate`, `real-install`, `real-remove`). Usa i comandi dell'interfaccia (`install_*`) su dati di Plutonio di prova, in cartelle con spazi nel nome; per aggiornamento ed errore simulato usa il motore direttamente. Nel rapporto finiscono solo esiti e impronte, mai il contenuto delle impostazioni.
- `execution/scripts/p5_15_windows.ps1` (P5-15): ciclo completo in un profilo separato e confronto dell'impronta del Claude Code vero prima e dopo.
- `execution/scripts/p5_16_windows.ps1 -Step install | remove` (P5-16): prima installazione vera di un plugin minuscolo con una sola skill di testo, poi rimozione e confronto delle impostazioni.

Scostamento dichiarato dal blueprint: il plugin di prova di P5-16 **non è creato con il Builder** (userebbe l'abbonamento) ma è una skill fissa di testo, importata e approvata nei dati di prova e impacchettata da Plutonio con le stesse funzioni del Builder. Così la prova non fa nessuna chiamata al modello.

**Collaudo in cloud** con Claude Code vero 2.1.337 su Linux (gli script PowerShell non si possono provare in cloud: partono per la prima volta sul PC):

| Prova | Esito |
|---|---|
| `p5_pc separate`, cartelle con spazi: ambiente, prima installazione ferma senza conferma, installazione, controllo, elenco, disattiva, riattiva, aggiornamento 1.0.0 → 1.1.0, ritorno alla 1.0.0, file modificato a mano visto e segnalato, errore simulato con ritorno indietro, installazione in un solo progetto dopo il solo gesto, rimozione, marketplace vuoto, impostazioni equivalenti a quelle iniziali, elenco di Plutonio tolto, registro integro | 23/23 |
| `p5_pc real-install` poi `real-remove` (in cloud con `CLAUDE_CONFIG_DIR` su una cartella di prova, partendo da `{"theme":"dark"}`): installato, controllo a posto, copia di sicurezza; rimosso, impostazioni equivalenti a prima (restano `enabledPlugins: {}` ed `extraKnownMarketplaces: {}`, come nella prova del blueprint §13), nessun plugin di Plutonio elencato | 4/4 e 6/6 |

`cd app && cargo test`: **191/191**. Prova nel browser: **36/36**. Le prove sul PC (P5-15, P5-16) aspettano il sì scritto di Valerio.

### P5-15 sul PC — fatta il 7 dicembre 2026

Lanciata da Valerio a mano in PowerShell (`execution\scripts\p5_15_windows.ps1`) sul ramo `claude/project-thread-2g6wul`; esito letto dalla schermata che ha incollato nel thread alle 18:18 UTC (il commit esatto è nel rapporto sul PC, `.tmp\p5-15\report.json`, non letto dal cloud). È la prima volta che il codice della Fase 5 viene compilato ed eseguito su Windows.

| Prova | Esito |
|---|---|
| `claude.exe` trovato in `C:\Users\<utente>\.local\bin`; compilazione della prova su Windows | ok |
| ciclo completo nel profilo separato, cartelle con spazi (`K:\Claude AI\plutonio\.tmp\p5-15\prova con spazi\…`): gli stessi 23 controlli del collaudo in cloud | 23/23 |
| Claude Code vero identico a prima (impronte di impostazioni, plugin, marketplace) | ok |

Nessun difetto specifico di Windows trovato.

### P5-16 sul PC — prima installazione vera, fatta il 7 dicembre 2026

Lanciata da Valerio a mano in PowerShell (`execution\scripts\p5_16_windows.ps1`, commit 1a1a5b6), nel suo Claude Code vero (profilo `C:\Users\<utente>\.claude`); esito letto dalle schermate incollate nel thread alle 18:22 UTC.

| Prova | Esito |
|---|---|
| `-Step install`: ambiente pronto; anteprima con le due righe attese (`extraKnownMarketplaces.plutonio-local`, `enabledPlugins.plutonio-saluto-di-prova@plutonio-local = true`); plugin installato; controllo di salute (elencato, versione 0.1.0, attivo, componenti presenti, 5 file con l'impronta registrata); copia di sicurezza delle impostazioni fatta e verificata | 4/4 |
| Valerio vede il plugin: nell'elenco dei plugin dell'app di Claude compare «Plutonio saluto di prova», Skill, «Di Generato con Plutonio», «Installato in locale» (schermata nel thread). Lo ha guardato dall'elenco dei plugin dell'app desktop, non con `/plugin` nel terminale | visto |
| `-Step remove`: plugin ancora a posto prima di rimuovere; rimosso; impostazioni equivalenti a prima; elenco di Plutonio non più nelle impostazioni; Claude Code non elenca più plugin di Plutonio; registro integro | 6/6 |

Restano sul PC, in `.tmp\p5-15` e `.tmp\p5-16` (escluse da Git), i dati di prova e la copia di sicurezza delle impostazioni: si cancellano solo con il sì di Valerio.

### Tappa 5.7 sul PC — build e aggiornamento a 0.5.0 (7 dicembre 2026)

Lanciati da Valerio a mano in PowerShell al commit 1676b97; esito incollato nel thread alle 18:25 UTC.

- `build_windows.ps1`: interfaccia, app desktop (Tauri) e 5 avvii di prova riusciti (installer `Plutonio_0.5.0_x64-setup.exe`, 6,47 MB, sha256 `c105d11e…8853`; finestra in 111 ms di media; dati veri non toccati). **Prove del motore: 1 fallita** su Windows, `real_claude_code_inventory_and_health` (adapter-claude, Claude Code 2.1.332 del PC): il controllo di salute in ambito `local` dava `failed`.
- `p5_17_windows.ps1` (P5-17): 11/11. Plutonio 0.5.0 installato, dati allo schema 5, 91 componenti e 1 progetto conservati, backup automatico 4 → 5, registro integro.

**Causa (dedotta, non vista direttamente: le righe dei singoli controlli non erano nel testo incollato).** Il controllo di salute confrontava la cartella del progetto così come la scrive Claude Code (`C:\…`) con quella data dalla prova, passata da `canonicalize`, che su Windows ha la forma `\\?\C:\…`. Nell'app P5-15 era passata perché lì entrambe le cartelle arrivano scritte allo stesso modo; il difetto avrebbe potuto comparire anche nell'app con una cartella scritta in modo diverso. Correzione: `environment::same_dir` confronta le forme canoniche di entrambe; prova nuova `same_dir_accepts_different_spellings`. `cargo test` in cloud: **192/192**. Da riprovare su Windows.

**Riprova su Windows (18:30 UTC, commit ae259dd, lanciata da Valerio):** `cargo test --locked` sul PC tutto verde, **180/180** (le 12 prove che usano un `claude` finto scritto come script di shell sono solo per Linux e su Windows contano 0), compresa `real_claude_code_inventory_and_health` con Claude Code 2.1.332 e le prove con Claude Code vero dell'installatore (installazione, ciclo di vita, componenti importati). Causa confermata nei fatti: con la correzione la prova passa.

Limite: Plutonio 0.5.0 installato sul PC è stato costruito al commit 1676b97, **senza** questa correzione. Per averla serve ricostruire e reinstallare (stessa versione, dati già allo schema 5).

## Riepilogo della Fase 5

| Tappa | Esito | Prove |
|---|---|---|
| 5.0 schemi, dati, verifiche alla fonte | fatta | schemi 138/138, migrazione 0005 |
| 5.1 adapter in sola lettura, piano, anteprima, controllo di salute | fatta | P5-01, P5-02, P5-12, P5-13 |
| 5.2 installatore con approvazione legata all'impronta, copia di sicurezza, ritorno indietro | fatta | P5-03…P5-06, P5-10, anche con Claude Code vero |
| 5.3 ciclo di vita, modifiche a mano, permessi nuovi | fatta | P5-07, P5-08, P5-09 |
| 5.4 autonomia, componenti importati | fatta | P5-11 |
| 5.5 schermate | fatta | P5-14, browser 36/36 |
| 5.6 prove sul PC | fatta | P5-15 23/23; P5-16 installazione vera 4/4, visto, rimozione 6/6 |
| 5.7 build e aggiornamento | fatta | P5-17 11/11; cargo su Windows 180/180 dopo una correzione |

Numeri finali: `cargo test` 192/192 in cloud, 180/180 su Windows; prova nel browser 36/36; schemi 151/151.

Limiti dichiarati: «Aggiorna» non compare nelle schermate perché il Builder dà sempre la versione 0.1.0 (l'aggiornamento è provato nel motore e sul PC in P5-15); un componente importato impacchettato ha sempre 0.1.0; un plugin importato che non passa `validate --strict` non si installa; il controllo di salute è strutturale e non prova che Claude usi il plugin in una conversazione; il plugin di prova di P5-16 non è stato creato col Builder; l'installatore è un crate proprio (`app/installer`) e non un modulo del core. Sul PC restano `.tmp\p5-15` e `.tmp\p5-16` con dati di prova e una copia delle impostazioni di Claude Code.

### Reinstallazione con la correzione e chiusura (7 dicembre 2026, 18:35 UTC)

Valerio ha scelto «Reinstalla, poi chiudi». `build_windows.ps1` al commit 6c05a80: prove del motore, interfaccia, app desktop e 5 avvii di prova tutti riusciti (installer `Plutonio_0.5.0_x64-setup.exe`, 6,47 MB, sha256 `0bcd227f…1206`); poi installazione silenziosa sopra (`/S`), lanciata da Valerio. L'installazione silenziosa non stampa nulla: che sia finita bene non è stato controllato da uno script (la stessa procedura in P5-17 aveva dato codice 0 e dati conservati).

**D-24: Fase 5 chiusa da Valerio il 7 dicembre 2026.**
