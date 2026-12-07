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
