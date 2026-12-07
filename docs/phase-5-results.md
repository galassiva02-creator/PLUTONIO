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
