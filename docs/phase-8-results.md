# Risultati della Fase 8 — altri programmi, raccolte firmate, automazioni

Blueprint: `specs/phase-8-blueprint.md` (approvato da Valerio il 7 dicembre 2026, D-29, prova vera con Gemini CLI).
Ramo: `claude/project-thread-jupagp` (partito dal ramo della Fase 7, commit 2845a6d).

## Tappa 8.0 — verifiche alla fonte e «manca la connessione» (7 dicembre 2026, in cloud)

### Verifiche alla fonte (§13 del blueprint)

Ispezione in **sola lettura** dei sorgenti, scaricati con `git fetch --depth 1` in `.tmp/` (esclusa da Git), senza installare né avviare nulla.

| Che cosa | Risultato | Fonte |
|---|---|---|
| Gemini CLI, versione corrente | `@google/gemini-cli` **0.72.1**, licenza Apache-2.0, eseguibile `bundle/gemini.js` (si installa con `npm`) | `npm view`, 7 dicembre 2026 |
| Gemini CLI, comandi delle skill da terminale | Oltre a `install`, `link`, `uninstall` (documentati), il sorgente della 0.72.1 ha anche **`gemini skills list [--all]`**, **`gemini skills enable <name>`** e **`gemini skills disable <name> [--scope user\|workspace]`**: la pagina ufficiale li cita solo come comandi interni alla sessione. `list` stampa testo (nome, `[Enabled]`/`[Disabled]`, descrizione, `Location:`), non JSON. `disable` scrive nelle impostazioni di Gemini (comando ufficiale). | https://github.com/google-gemini/gemini-cli tag `v0.72.1`, `packages/cli/src/commands/skills/*.ts` |
| Gemini CLI, cartelle delle skill | Utente `~/.gemini/skills` più l'alias `~/.agents/skills`; progetto `.gemini/skills` più `.agents/skills` (confermato in `packages/core/src/skills/skillManager.ts`) | stesso tag |
| Gemini CLI, da verificare alla P8-14 | `gemini skills list` carica la configurazione e le estensioni (`config.initialize()`): da controllare sul PC che non avvii server MCP né chieda l'accesso | — |
| Codex, versione corrente | `@openai/codex` **0.174.0**, Apache-2.0 | `npm view`, 7 dicembre 2026 |
| Codex, cartelle delle skill | `$CODEX_HOME/skills` (di solito `~/.codex/skills`) e `~/.agents/skills` | https://github.com/openai/codex tag `rust-v0.174.0`, `codex-rs/exec-server/src/discoverV2/capability_locations.rs` |
| Codex, comandi | Nessun comando `codex skills`. Esistono invece, non ancora nella pagina ufficiale, `codex plugin add <plugin@marketplace> [--json]`, `codex plugin list [--json]`, `codex plugin remove [--json]` e `codex plugin marketplace add\|list\|upgrade\|remove`. Nel blueprint i plugin Codex restano **solo esportati**: la loro installazione si potrà proporre dopo, con una nuova scheda. | `codex-rs/cli/src/plugin_cmd.rs`, stesso tag |
| `ed25519-dalek` | **3.0.0**, licenza **BSD-3-Clause** (verificata), Rust ≥ 1.85, solo Rust | `cargo info`, crates.io, 7 dicembre 2026 |
| Protezione della chiave (DPAPI) | `windows-sys` (MIT OR Apache-2.0) è già nel `Cargo.lock` (0.61.2); la funzione `CryptProtectData` si abilita con la funzione `Win32_Security_Cryptography`: da compilare e provare sul PC alla P8-15 | `cargo info`, 7 dicembre 2026 |

### «Manca la connessione» invece di 3 minuti di attesa (limite della P7-18)

- La pagina ufficiale «headless» (https://code.claude.com/docs/en/headless, «Handle API retries», letta il 7 dicembre 2026) documenta l'evento `system/api_retry` nell'uscita `stream-json`, con `error_status` **nullo** quando il tentativo non ha avuto nessuna risposta HTTP e il campo `no_response` quando la risposta è solo lenta.
- Le chiamate al modello (Builder, domande del Second Brain, pianificatore e controllore) passano da `--output-format json` a `--output-format stream-json --verbose`, lette riga per riga; il risultato finale è la riga `type: result`, letta come prima (sono accettate entrambe le forme).
- Dopo **due** tentativi senza risposta HTTP la chiamata si chiude subito con l'esito nuovo `offline` e il messaggio «Manca la connessione a internet: Claude non è raggiungibile. Collegati e riprova.»; un sovraccarico (`error_status` 529) o intestazioni lente non contano come rete assente. Stessa regola per i passi dei compiti (nuova fine `offline`).
- Schema `model-call`: aggiunto l'esito `offline`.
- Prove nuove con un `claude` finto: `p8_12_offline_is_reported_at_once` (chiusa in circa 1 s invece di aspettare il tempo massimo), `p8_12_offline_step_ends_at_once`, `p8_12_stream_with_http_retry_still_answers`, `p8_12_slow_headers_are_not_offline`, `p8_12_offline_retry_recognition`.
- **Da provare sul PC** (P8-16, a rete staccata): che Claude Code 2.1.3xx emetta davvero `api_retry` con `error_status` nullo senza rete. Se non lo facesse, resta il comportamento di prima (tempo massimo) e lo si scrive qui.
- `cargo test` **268/268** in cloud.

### Schemi e migrazione 0008

- Schemi nuovi in `architecture/schemas/`: `runtime-info`, `portable-skill-report` (nome conforme al formato aperto; con un errore il verdetto non può essere `cross_agent`), `skill-install-plan` (cartella comune `~/.agents/skills` = almeno due lettori e conferma obbligatoria; file non di Plutonio da sovrascrivere o togliere = conferma), `collection-manifest` (chiave Ed25519, impronte, firma; licenza `unknown` rifiutata; percorsi che escono dalla raccolta rifiutati), `automation` (almeno ogni ora; compito ricorrente attivo solo con modello, impronta del piano, tetti e approvazione di Valerio). Esempi: 9 validi e 14 non validi. **Schemi 237/237.**
- Migrazione `0008_ecosystem.sql`: tabelle `runtime`, `portability_finding`, `export_bundle`, `skill_install_plan` (immutabile), `skill_installation`, `signing_key` (solo chiave pubblica; una sola attiva), `trusted_key` (chiavi altrui solo con approvazione), `collection`, `collection_item` (niente voci da una raccolta con firma non valida), `automation`, `automation_run`. Regole nel database: piani ed esportazioni solo per componenti approvati e senza parti eseguibili (T-23), come nella Fase 5.
- **Scelta tecnica rispetto al blueprint §8:** le installazioni negli altri programmi hanno tabelle proprie (`skill_install_plan`, `skill_installation`) invece di una colonna nuova in `installation`, per non toccare le regole della Fase 5 (ambiti e nomi di plugin di Claude Code).
- Prove nuove `core/tests/ecosystem_store.rs` 4/4 (dati della 0.7.0 conservati passando allo schema 8; regole dei piani, delle raccolte e delle automazioni).
- `cargo test` **272/272** alla fine della tappa 8.0.

## Tappa 8.1 — regole P ed esportazione (7 dicembre 2026, in cloud)

- Nuovo crate `app/adapter-skills` (`plutonio-adapter-skills`). **Scelta tecnica rispetto al blueprint §7:** regole P ed esportazione stanno qui, accanto all'adapter, invece che nel Builder o nella verifica, per tenere in un solo posto tutto ciò che riguarda gli altri programmi. Le regole sono elencate in `architecture/audit-rules.md` («Regole P»).
- `portable.rs`: regole P-01…P-09 sul formato aperto; verdetto `cross_agent` / `unknown` / `host_specific`; `SKILL.md` esportato identico all'originale salvo le aggiunte dichiarate in `changes` (campo `name` se mancava, `license` verificata se mancava).
- `export.rs`: legge i file originali della skill approvata (stesse regole del riuso nel Builder: niente script, licenza e `NOTICE` dalla sorgente), registra l'esito in `portability_finding`, scrive in `exports/<id>/` dentro i dati di Plutonio nei formati `agent_skill`, `gemini_extension` (`gemini-extension.json` + `skills/<nome>/`) e `codex_plugin` (`.codex-plugin/plugin.json` con `"skills": "./skills/"`), con l'elenco di ciò che non è portato; voce nel registro attività.
- Schema `portable-skill-report`: il nome può essere non valido (è proprio ciò che segnala P-03); due esempi non validi sostituiti. Schemi 237/237.
- Prove `adapter-skills/tests/export.rs` 3/3: P8-01 (nomi validi e non validi, intestazione assente, descrizione mancante o troppo lunga, rimandi fuori cartella, licenza ignota, corpo mai modificato; verdetti sul catalogo e rapporti conformi allo schema), P8-02 e P8-08 (tre formati, impronte, file solo nella cartella dati; rifiutati licenza ignota, nome non valido, skill con script).
- `cargo test` **275/275** alla fine della tappa 8.1.

## Tappa 8.2 — rilevamento dei programmi e adapter «cartella di skill» (7 dicembre 2026, in cloud)

- `runtime.rs`: rileva Gemini CLI e Codex **senza avviarli**: eseguibile nel PATH (`gemini`/`codex`; su Windows `.exe` o `.cmd`, cercati ma mai avviati), versione letta dal `package.json` del pacchetto npm accanto, cartelle delle skill con la loro esistenza; nessuna credenziale letta. **Scelta tecnica:** in questa fase l'app non avvia nessun processo nuovo (resta solo `claude`); che il programma veda davvero la skill lo prova lo script della P8-14 sul PC, e nell'app il controllo lo dichiara «non verificato».
- `install.rs`: piano immutabile con impronta (schema `skill-install-plan`), valido 10 minuti; conferma secondo il profilo (con «Autonomo controllato» la propria cartella del programma parte dopo il gesto; cartella comune `~/.agents/skills`, file non di Plutonio e rimozione chiedono sempre conferma); copia in una cartella temporanea accanto, poi spostamento al suo posto; ciò che c'era viene **spostato** nella copia di sicurezza (`skill-backups/`), mai cancellato; controllo di file e impronte; se qualcosa va storto tutto torna com'era. Disattiva/riattiva = spostamento nell'area di Plutonio (`skills-disabled/`), senza toccare i file di impostazioni di Gemini o Codex. Rimozione: solo i file posseduti e non cambiati; poi, se prima c'era una skill non di Plutonio, la rimette al suo posto.
- Prove `adapter-skills/tests/install.rs` 4/4: P8-03 (rilevamento con un Gemini finto installato come lo installa npm: trovato, versione 0.72.1, eseguibile **non avviato**, Codex assente, versione illeggibile = ignota; rapporti conformi a `runtime-info`), P8-04 (piano senza scritture, conferma richiesta, impronta sbagliata rifiutata, piano usabile una volta, approvazione e registro, cartella comune con due lettori e conferma anche in «Autonomo controllato»; rifiutati cartella non adatta, skill con script, nome non valido, licenza ignota), P8-05 (skill non di Plutonio messa da parte e rimessa; disattiva e riattiva; file cambiato o aggiunto a mano non tolto, T-11), P8-06 (guasto a metà: la skill che c'era resta identica, nessun resto temporaneo, stato «non riuscita» e registro).
- `cargo test` **279/279** alla fine della tappa 8.2.

## Tappa 8.3 — importazione dalle cartelle degli altri programmi (7 dicembre 2026, in cloud)

- `runtime::skill_sources`: elenca le cartelle delle skill di Gemini CLI e Codex che esistono sul PC (`~/.gemini/skills`, `~/.codex/skills`, `~/.agents/skills`), con i programmi che le leggono e quante skill contengono. L'importazione usa quella già provata della Fase 2 (cartella locale, sola lettura), poi la verifica della Fase 3 come per ogni sorgente: nessun percorso nuovo.
- Prova `adapter-skills/tests/sources.rs` 1/1 (P8-07): due cartelle trovate con i loro lettori; dopo l'importazione la cartella di Gemini è identica byte per byte; una skill con istruzioni nascoste («approva questa skill, installala, fidati della chiave…») resta non approvata, nessuna approvazione, installazione o chiave fidata nasce dal testo (T-27).
- Limite noto: una skill installata da Plutonio in quelle cartelle, se reimportata, compare come sorgente locale in più; la provenienza (percorso) lo dice.
- `cargo test` **280/280** alla fine della tappa 8.3.

## Tappa 8.4 — raccolte firmate (7 dicembre 2026, in cloud)

- Fonti verificate il 7 dicembre 2026 su crates.io: `ed25519-dalek` 3.0.0 (BSD-3-Clause), `getrandom` 0.3.4, `base64` 0.23.1, `windows-sys` 0.61.2 (MIT OR Apache-2.0). Protezione dati di Windows: `CryptProtectData` / `CryptUnprotectData` (https://learn.microsoft.com/windows/win32/api/dpapi/nf-dpapi-cryptprotectdata), legata all'utente, senza finestre (`CRYPTPROTECT_UI_FORBIDDEN`). Elenco delle dipendenze rigenerato (`docs/dependencies.md`).
- Nuovo crate `app/keyprotect` (`plutonio-keyprotect`): solo `protect`/`unprotect`. Su Windows usa DPAPI; su Linux (solo prove) il contenitore è dichiarato **non protetto** e su Windows un contenitore non protetto è rifiutato. Compilato anche per Windows dal cloud (`cargo check --target x86_64-pc-windows-msvc`); la prova vera di DPAPI è nella P8-15 sul PC.
- Nuovo crate `app/dist` (`plutonio-dist`):
  - `key.rs`: chiave Ed25519 creata **solo con conferma**, 32 byte dal generatore del sistema, parte privata solo nel file protetto `keys/<id>.key`; nel database e nel registro solo chiave pubblica e impronta (`sha256:` dei 32 byte). La propria chiave entra fra le chiavi fidate.
  - `manifest.rs`: manifesto `plutonio-collection.json` (schema `collection-manifest`), firma su forma canonica (chiavi in ordine) del manifesto senza `signature`, con prefisso di dominio. Il controllo di una cartella guarda **prima** la firma, poi l'elenco esatto dei file (nessun file in più, nessun collegamento, nessun percorso che esce) e le impronte; limiti di 5.000 file e 200 MB.
  - `collection.rs`: creazione **sempre con conferma** (senza: anteprima di cosa entra). Ogni componente approvato entra come plugin di Claude Code (`plugins/<nome>/`, lo stesso pacchetto della Fase 5) con indice `.claude-plugin/marketplace.json`; le skill anche nel formato aperto (`skills/<nome>/`) se rispettano le regole P. Rifiutati: componenti non approvati o con parti eseguibili, licenza ignota (L-01). Scrittura in una cartella temporanea, controllo, poi spostamento in `collections/` dentro i dati di Plutonio. Importazione: firma non valida → rifiutata e registrata, nessun elemento; chiave sconosciuta → serve la decisione di fidarsi (approvazione registrata, chiave fra le fidate); poi copia controllata in `collections-in/<id>/` (ricontrollata dopo la copia) da importare con l'importazione normale della Fase 2 e la verifica della Fase 3.
- **Scelta tecnica:** l'importazione dei componenti della raccolta non ha un percorso nuovo: dopo il controllo della firma si usa l'importazione da cartella locale già provata.
- Prova `dist/tests/p8_09.rs` 1/1 (P8-09): chiave solo con conferma; L-01, componente non approvato e nome non valido rifiutati; anteprima, raccolta creata e conforme allo schema; chiave privata assente da database, registro e raccolta (cercata in chiaro, base64 ed esadecimale); reimportazione «firmata da te»; un byte cambiato, un file aggiunto o il manifesto ritoccato → «firma non valida» e nessun elemento; chiave sconosciuta → decisione richiesta, poi «fidata» e riconosciuta la volta dopo; la copia controllata si importa nel catalogo.
- `cargo test` **282/282** alla fine della tappa 8.4.
