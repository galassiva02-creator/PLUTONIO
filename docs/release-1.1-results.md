# Plutonio 1.1.0 «Messa in sicurezza» — prove

Blueprint: `specs/release-1.1-blueprint.md`, approvato da Valerio il 2026-12-12 (D-55, D-56, D-57; regola D-54). Lavoro fatto in cloud il **2026-12-12** sul ramo `claude/project-thread-kd3who` (Linux, Rust come nelle tappe precedenti). Il PC di Valerio non è stato toccato; nessun `claude -p`, nessun uso dell'abbonamento.

## Riepilogo

| Prova | Comando | Esito (2026-12-12) |
|---|---|---|
| Prove Rust di tutti i moduli (escluso `plutonio-desktop`, che non si compila su Linux) | `cd app && cargo test --workspace --exclude plutonio-desktop` | **333/333** superate, 0 non riuscite (prima della 1.1.0: 324/324) |
| Schemi JSON, esempi validi e non validi | `python3 execution/validation/validate_schemas.py` | **251/251** casi con l'esito atteso |
| Tipi dell'interfaccia | `cd app/ui && npm ci && npx tsc --noEmit -p .` | nessun errore |
| Testi dell'interfaccia | `python3 execution/scripts/check_ui_text.py` | 0 problemi in 28 file |
| Prova nel browser contro il core vero | `cd app && cargo build -p plutonio-devbridge && cd ui && PLAYWRIGHT_PATH=/opt/node-tools/node_modules/playwright node e2e/run.mjs` | **57/57** passaggi superati (eseguita tre volte; la prima delle ultime due ha trovato una gara nel pannello — la scelta di una voce si azzerava quando l'anteprima si rileggeva — corretta e rieseguita due volte 57/57) (prima: 55/55; nuovi T-57 e T-58) |
| Dipendenze | `python3 execution/scripts/list_dependencies.py` | 553 pacchetti, 38 diretti; nessuna dipendenza nuova (`GetCurrentPackageFullName` chiamata direttamente da `kernel32`, senza crate); documentata `parking_lot`, diretta dalla 1.0.2 e rimasta «da documentare» |
| Controllo di una copia dei dati | `cargo run -p plutonio-core --example db_inspect -- <copia di plutonio.db>` | provato su dati di prova creati con `t19 seed`: `integrity_check` ok, versione 9, `journal_mode` wal |
| Script per il PC | `execution/scripts/r11_windows.ps1 -Step check \| update \| after` | **non eseguito**: serve Windows e il sì di Valerio (T-60) |

Commit (in ordine): `b69aa61` consenso per nome, radici di prova, ritiro · `57f8bcc` connettore `plutonio-brain` · `e66026c` «Ripara», «in attesa», Pulizia, incidente · `de94ffb` interfaccia · `27683cd` script e `db_inspect` · `da898fe` versione 1.1.0 · `d16c170` anteprima della Pulizia nel registro · più il commit di questi documenti.

## Tappa per tappa

### 1.1.0 — Diagnosi sul PC
Non fatta qui: è il primo passo di Valerio (`r11_windows.ps1 -Step check`, sola lettura). Lo script raccoglie i fatti per scegliere fra H1 (connettore registrato con un'altra cartella dei dati) e H2 (copie private dei dati nella cartella di un pacchetto di Windows). Le correzioni comuni del §6.4 (messaggio, modo ridotto, argomenti registrati, controllo onesto) sono già nel codice e valgono in entrambi i casi.

### 1.1.1 — Requisiti e casi
`docs/requirements-matrix.md`: U-18, FR-039…FR-044, NFR-16, NFR-17. `specs/acceptance-criteria.md`: sezione I con T-47…T-60. D-55…D-57 erano già in `memory/decisions.md`.

### 1.1.2 — Schema della base
`architecture/schemas/ecosystem-base.schema.json`: campo `components` (almeno uno; `kind` `plugin` o `skill`; `path` senza `..` né cartelle nascoste) e `components_checked_at`. Esempi: valido `ecosystem-base.componenti-nominati.json`; non validi `componenti-vuoti`, `percorso-che-risale`, `tipo-componente-ignoto`. `validate_schemas.py` 251/251.

### 1.1.3 — Base
- Tolta la voce `howardhsieh/agent-security-skills`: la base passa da 61 a **60** voci.
- `components` aggiunto a **19** voci intere con commit fissato (32 componenti in tutto), letto alla fonte su `raw.githubusercontent.com` al commit fissato, il 2026-12-12 (`components_checked_at`): mattpocock/skills, obra/superpowers, affaan-m/ecc, dietrichgebert/ponytail, garrytan/gstack, addyosmani/agent-skills, anthropics/skills (solo `document-skills` ed `example-skills`; `example-skills` resta non nominata dove serve, vedi T-48), nextlevelbuilder/ui-ux-pro-max-skill, leonxlnx/taste-skill, pbakaus/impeccable, cloudflare/security-audit-skill, remotion-dev/skills, browser-use/video-use, jakeschincariol/instagram-agent-skill, heygen-com/hyperframes, megatroll222/vox-collage-broll, artemnovitckii/claude-animation-skills, feitangyuan/onetake, lemomo-ai/lemo-opuscar.
- **Voci non risolte** (commit `unknown` nella base, quindi senza `components`): msitarzewski/agency-agents, hkuds/cli-anything, emilkowalski/skills, supabase/agent-skills, coreyhaines31/marketingskills e le quattro copie di cartelle (hallmark, anatomy, ffmpeg-skill, video-lens). Con la regola D-54 punto 4 non coprono nulla: niente approvazione automatica finché qualcuno non le fissa e nomina i componenti alla fonte. Le schede di `anthropics/claude-plugins-official` hanno già la sottocartella (o sono un marketplace) e restano com'erano.

### 1.1.4 — Consenso per nome e ritiro
- `core/src/consent.rs`: `expected_match` dà `Named` (sottocartella, componente nominato, ponte), `Part` (parte di un plugin nominato), `Unnamed` (stessa fonte, non nominato). Una scheda intera senza `components`, i marketplace e le voci `reference_only` non coprono nulla. `auto_approve` rifiuta, nell'ordine: radice di prova (`fixture_root`), non nominato (`not_named`), senza commit fissato (`no_pinned_commit`, escluso il ponte).
- `multipc/src/align.rs`: `retire_removed` toglie dai dati le voci di origine base che non sono più nel file (mai il ponte né il Second Brain): consensi ritirati (`consent.grant_retired`), righe collegate tolte, evento `expected.retired` con la voce intera. Si chiama in `seed_base` e all'apertura dell'app (`EcoHost::new`).
- Prove: T-48 (`installer/tests/r11_safety.rs`, `base_repos.rs`), T-49 (`ecosystem/tests/prepare_all.rs`, `t49_t58_t59_…`).

### 1.1.5 — Solo nominati, radici di prova, verifica dalla radice
- «Prepara tutto» (`ecosystem/src/prepare.rs::approving`): plugin e skill non nominati restano nel catalogo con il motivo «Non nominato nella base: resta nel catalogo, non si installa.» (T-50).
- Verifica: regola **S-10** (`block`) e posto dei file misurato dal percorso relativo alla radice del plugin; insieme di regole `2026-12-12.1` (`architecture/audit-rules.md`). T-51 in `audit/tests/security.rs` (8/8).
- Installer: `check_installable` rifiuta le radici di prova con `FIXTURE_COMPONENT` anche se approvate a mano o col consenso (T-52).

### 1.1.6 — Copia col consenso e parti eseguibili «in attesa» (D-56)
- Prima di copiare: impronta di ogni file uguale a quella verificata e impronta della cartella del plugin uguale a quella della versione (`CONTENT_CHANGED` altrimenti).
- Col consenso, `check_copied_granted` (`builder/src/package.rs`) rifiuta hook, monitor, `bin/`, script, file JSON di configurazione, binari, la sintassi G-05 e le chiavi `hooks`, `mcpServers`, `lspServers`, `monitors` del manifesto.
- «Prepara tutto»: un plugin con parti eseguibili resta «In attesa del registro degli hook (Plutonio 1.5.0)» con l'elenco di ciò che esegue; `check_installable` rifiuta comunque ciò che esegue programmi.
- Prove: T-53 (`r11_safety.rs`, `standing_consent.rs`), **prova S-07 (T-47)** in `prepare_all.rs`: tre campioni (`tests/fixtures/x/risky-plugin`, `examples/pdf/pdf-tools`, `x/.claude/plugins/cache/example-market/formatter`) con hook `curl … | sh`, `.mcp.json` con `npx -y` e `bin/ls` (testi inerti): 0 consensi e 0 installazioni, ognuno con il motivo; di nuovo 0 con la scheda che li nomina; approvazione forzata nei dati (il database stesso la rifiuta: un'altra difesa) e installazione diretta → `FIXTURE_COMPONENT`; i tre bloccati dalla verifica; nessun loro file nel profilo di Claude Code. Il plugin buono si installa.

### 1.1.7 — Connettore `plutonio-brain`
- `Store::diagnose`: percorso assoluto, dimensione e ora UTC di `plutonio.db`, `-wal`, `-shm`, versione trovata (lettura in sola lettura) e supportata, `packaged` (su Windows con `GetCurrentPackageFullName`, verificata su Microsoft Learn il 2026-12-12: `APPMODEL_ERROR_NO_PACKAGE` = 15700, `ERROR_INSUFFICIENT_BUFFER` = 122).
- `plutonio-mcp`: aspetta fino a 10 s se i dati sono a una versione minore (l'app li sta aggiornando); se non si aprono non esce più ma scrive su stderr una frase chiara e una riga JSON con la diagnosi e parte nel **modo ridotto** (`initialize` e `tools/list` rispondono, gli strumenti danno «Il Second Brain non è disponibile: … Apri Plutonio e premi «Ripara».», riprova ad aprire i dati al massimo ogni 5 s). `--diagnose` stampa la diagnosi ed esce senza scrivere.
- `add_brain` confronta `--data` registrato (da `claude mcp get`, riga «Args:», verificata l'8 dicembre in `docs/release-1.0-results.md`) con la cartella vera; se il connettore è di Plutonio e la cartella è sbagliata lo toglie e lo registra di nuovo (`connector.stale_removed`). Il controllo prova il programma con gli **argomenti registrati** (`brain_probe`: `initialize` e lo strumento `progetti`) e dice «da riparare» con il motivo.
- Prove: T-54, T-55 (`mcp-brain/tests/r11_brain.rs`, programma vero), T-56 (`prepare_all.rs`, Claude Code vero in un profilo separato: cartella sbagliata → `failed` + `stale` con il motivo; «Ripara» lo registra di nuovo; connettore con lo stesso nome che avvia un altro programma → `conflict`, non toccato).
- Ramo H1/H2 del §6.4 punto 6: da scegliere dopo la diagnosi sul PC (vedi «Scostamenti»).

### 1.1.8 — «Ripara» (D-55)
`setup_repair`: solo connettori (il Second Brain sempre in coda) e verifica; nessuna importazione, nessun programma, nessun plugin o skill; il ponte è fermo («Il nuovo orchestratore arriva con Plutonio 1.4.0…») e `rules/plutonio.md` non si scrive né si toglie; il modello locale si scarica ancora dall'interfaccia se manca (D-27). Anche «Prepara tutto» non genera più il ponte. Il controllo di salute non propone più «Ripara» per la regola e il plugin dell'orchestratore («Niente da fare per ora: arriva con Plutonio 1.4.0.»). Prove: T-57 (`prepare_all.rs` e browser).

### 1.1.9 — Pulizia
Comandi `setup_cleanup_preview` (sola lettura; `count_only` per la Panoramica, che non scrive nel registro), `setup_cleanup_apply` (con `confirmed: true`; `data: true` per i gruppi A–D; voci E–F una per una in `files`), `setup_cleanup_restore` («Rimetti com'era»). Prima di cambiare: copia verificata (`backup::create_labeled`, tipo `pre-cleanup`) e rapporto in `data/cleanup/<ora>.json`; le cartelle si **spostano** in `<dati>/quarantena-<data>/<ora>/<gruppo>/<nome>`; l'indice `plutonio-local` si rifà; mai `claude plugin uninstall`, mai elenchi che non sono di Plutonio. Interfaccia: pannello «Pulizia» negli Installati (sezione «Fonti, catalogo e installati») e avviso «Ci sono N voci da pulire» nella Panoramica. Prove: T-58 (`prepare_all.rs`; browser con la cartella `resto-vecchio`, schermata `app/ui/e2e/screenshots/61-pulizia.png`).

### 1.1.10 — Incidente
Evento `security.incident` (`INC-2026-12-12-01`) scritto una volta sola all'apertura (`ecosystem/src/incident.rs`), testo passato dal mascheratore, nessun percorso personale. T-59: un solo evento dopo tre aperture, catena intatta, nessun segreto nei dettagli.

### 1.1.11 — Versione
1.1.0 in tutti i `Cargo.toml` di `app/`, in `desktop/tauri.conf.json`, `ui/package.json` e `ui/package-lock.json` (stessi file del passaggio alla 1.0.6, `c49a416`). Build e aggiornamento sul PC: da fare (sotto).

### 1.1.12 — Documenti
`architecture/generation-rules.md` (G-03 sostituita da D-54), `architecture/security-model.md` (minaccia 15, Windows senza sandbox dei comandi, precisazione del D-40, procedura per gli incidenti), `architecture/audit-rules.md` (S-10, misura dalla radice, `2026-12-12.1`), `CLAUDE.md` (fase corrente, consenso, comandi, script), `docs/release-1.0-results.md` (nota sulle 1.0.4–1.0.6 e sul numero D-50), questo documento.

## Incidente del 2026-12-12 (INC-2026-12-12-01)

Procedura in sei passi (`architecture/security-model.md`), compilata:

1. **Fermare.** Valerio ha tolto i cinque plugin da Claude Code; nessun «Prepara tutto» né «Ripara» con la 1.0.6 da allora (avvertenza ripetuta nel blueprint §15).
2. **Fotografare.** Controllo in sola lettura sul PC del 2026-12-12 (riferito dalla sessione principale, `nuova-architettura/10-sicurezza.md` §2–§3): componenti `formatter`, `pdf-helper-pro`, `pdf-tools`, più `agentsec-guard` e `agentsec-kit` per la stessa strada; fonte `howardhsieh/agent-security-skills` letta al commit `12dd0d9`, voce della base con commit `unknown`; elenco locale `plutonio-local`; 12 tentativi d'invio falliti, `~/.zshrc` creato, nessun dato uscito. La foto completa dei dati la fa `r11_windows.ps1 -Step check` (copia in `.tmp\r11`).
3. **Capire.** Cinque difetti insieme (blueprint §2): scheda senza sottocartella che copriva tutto il repository (`consent::expected_for`); «Prepara tutto» che installava tutti i plugin della fonte (`prepare::approving`); file di prova misurati dalla radice del repository e contati come documentazione (`audit::security`); copia col consenso che controllava solo i percorsi (installer); voce tolta dalla base che restava nei dati (`align::seed_base`).
4. **Contenere.** Correzioni della 1.1.0, ognuna con la sua prova: consenso solo per nome (T-48, T-50), radici di prova mai installabili (S-10, `FIXTURE_COMPONENT`, T-51, T-52), verifica dalla radice del plugin, parti eseguibili «in attesa» (D-56, T-53), ritiro delle voci tolte (T-49); prova S-07 (T-47) a 0 installazioni, da ripetere a ogni versione (NFR-17).
5. **Togliere.** Nei dati: ritiro automatico della voce `howardhsieh` all'apertura della 1.1.0; i resti (installazioni fantasma, cartelle `agentsec-*` in `plutonio-local`, cache di Claude Code) li toglie Valerio con la Pulizia, voce per voce per i file di Claude Code, con quarantena e «Rimetti com'era» (T-58; sul PC con T-60). Le cartelle già spostate a mano in `.tmp\quarantena-2026-12-12\` restano lì.
6. **Imparare.** Evento `security.incident` nel registro (T-59); regola D-54 e D-56; minaccia 15 e procedura in `architecture/security-model.md`; regola S-10 in `architecture/audit-rules.md`; G-03 riscritta.

## Scostamenti dal blueprint

1. **`audit_corpus` prima e dopo (tappa 1.1.5, T-51)** non eseguito: il corpus non è in questo ambiente e lo scaricamento da `codeload.github.com` è rifiutato (403). Il rischio che S-10 blocchi componenti veri resta da misurare: si fa alla prossima occasione con il corpus (comando in `CLAUDE.md`), e le differenze si rivedono a mano.
2. **Quarantena della Pulizia** in `<cartella dei dati>/quarantena-<data>/<ora>/` invece di `.tmp\quarantena-<data>\`: `.tmp` è la cartella temporanea del repository, che sull'app installata non esiste; la cartella dei dati è sempre la stessa dell'app e resta sotto il suo controllo. Il rapporto JSON elenca ogni spostamento.
3. **Numero della regola:** la nuova regola delle radici di prova è **S-10** (le regole S arrivavano a S-09).
4. **Impronta della cartella** non controllata per i plugin `strict: false` che condividono la cartella con altri (`host_extras.shared_directory`): lì l'impronta della versione non corrisponde alla cartella intera. Resta il controllo file per file.
5. **Togliere i cancelli uno alla volta (T-47)** è emulato con scenari (scheda che nomina i tre, approvazione forzata nei dati, installazione diretta) invece di disattivare il codice; in più il database stesso rifiuta di approvare una versione bloccata dalla verifica (trigger `decision_blocked`), un cancello in più che la prova registra.
6. **Voci senza commit fissato:** 9 voci restano senza `components` (elenco sopra): non c'è un commit da leggere alla fonte.
7. **Codice solo Windows** (`GetCurrentPackageFullName`) non compilato qui: c'è un ramo per gli altri sistemi che risponde «non Windows». Si compila con `build_windows.ps1`.
8. **D-57 (`-wal` e `-shm` sempre presenti, `SQLITE_FCNTL_PERSIST_WAL`)** non implementato: dipende dall'esito H2 della diagnosi sul PC (`-Step check`); se H2 si conferma serve una tappa in più, col sì.
9. **Stato «da riparare» del connettore** salvato come `failed` con il dettaglio, perché il vincolo della tabella `connector_installation` ammette solo `connected`, `needs_auth`, `failed`, `unknown` e la 1.1.0 non cambia lo schema (resta 9). Il comando di controllo restituisce `stale: true` e il motivo.
10. **Anteprima della Pulizia nel registro:** `cleanup.previewed` si annota quando la apre il pannello; la Panoramica chiede solo il numero (`count_only`) per non riempire il registro a ogni apertura.
11. **Pulizia, gruppo D:** si archiviano i componenti (`archived_at`) delle fonti non più previste e senza installazioni vive; la fonte non ha una colonna «archiviata», quindi resta com'è.
12. **Script `r11_windows.ps1 -Step after`, anteprima della Pulizia:** lo script non può chiamare il core dell'app; calcola i resti dell'elenco locale e della cache confrontandoli con `claude plugin list --json` e controlla la voce `howardhsieh` e i consensi sulla copia dei dati.

## Da fare sul PC (T-60), con il sì di Valerio, in PowerShell dalla radice del repository

1. `powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\r11_windows.ps1 -Step check` — diagnosi in sola lettura (rapporto `.tmp\r11\check-report.json`).
2. `powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\build_windows.ps1` — build della 1.1.0.
3. `powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\r11_windows.ps1 -Step update` — aggiornamento alla 1.1.0.
4. Nell'app: «Ripara» nella Panoramica, poi la Pulizia negli Installati (i dati con un sì, le cartelle voce per voce).
5. `powershell -NoProfile -ExecutionPolicy Bypass -File execution\scripts\r11_windows.ps1 -Step after` — MC-01, ER-04, impronte.

## Sul PC (NZXT), 2026-12-12

- `r11_windows.ps1 -Step check` (commit 0576eb9): 16/17. **H1 esclusa** (`--data` registrato = cartella vera). **H2 confermata**: l'app Claude (pacchetto `Claude_pzs8sxrjxfjjc`) ha una sua copia privata di `dev.plutonio.app\data` in `LocalCache` (plutonio.db da 421.888 byte, ferma al 2026-12-11 20:46 UTC): il connettore avviato dall'app Claude legge quella copia vecchia. Con Claude Code a riga di comando `plutonio-brain` risulta «Connected» e risponde (6 strumenti, progetti visibili). La copia privata si sposta solo col sì di Valerio (D-57, non ancora fatto).
- `build_windows.ps1` e `-Step update`: 15/15. Plutonio 1.1.0 installato, schema 9, 9.925 componenti e 3 progetti conservati, registro 2457 → 2464 con catena intatta, evento INC-2026-12-12-01 una volta, consensi automatici dei 5 plugin dell'incidente ritirati (`standing_grants` 1 → 0), `plutonio-mcp --diagnose`: trovata 9, supportata 9, non in pacchetto.
- Pulizia nell'app (computer use, sì di Valerio per le cartelle): 77 + 1 voci di dati (voci ritirate, consensi orfani, 4 fonti finte `example-org/fixture-repo-*`, fonte `howardhsieh/agent-security-skills` archiviata, 5 installazioni fantasma dell'incidente) e 32 cartelle in quarantena (`claude-marketplace\plugins` e cache `plutonio-local` di Claude Code). Tre resoconti con «Rimetti com'era».
- **Difetto trovato: «Ripara» non partiva** («Non c'è una preparazione in corso»). L'app desktop ha due istanze del core (`ui` e `work`); `setup_repair` non era nell'elenco dei comandi dell'istanza `work`, quindi preparava il lavoro su `ui` mentre i passi andavano su `work`. Le prove e2e usano una sola istanza e non potevano vederlo.

### 1.1.1 — correzione

- L'elenco dei comandi dell'istanza `work` sta ora nel core (`plutonio_ecosystem::WORKER_COMMANDS`, con `setup_repair` e `consent_revoke`); l'app desktop lo usa. Prova nuova `worker_routing::commands_with_job_state_run_on_worker`: ogni comando che tocca il lavoro in corso deve stare nell'elenco.
- Panoramica: «Claude Code non vede …» non conta più tra le cose che «Ripara» sistema da solo (D-55: non reinstalla plugin); dice di aprire la Pulizia se li si è tolti a mano. Prova in `ecosystem/tests/health.rs`.
- Versione 1.1.1. `cargo test --workspace --exclude plutonio-desktop` 334/334 (Linux). App desktop da compilare sul PC.

### Chiusura sul PC (2026-12-12)

- `-Step update` alla 1.1.1 (commit aa48cca): 15/15; 9.829 componenti (96 archiviati dalla Pulizia: fonti finte e `howardhsieh/agent-security-skills`), registro intatto.
- «Ripara» (computer use): riuscito; Panoramica da 4 a 2 interventi (regola dell'orchestratore, rimandata alla 1.4.0; accesso al connettore hostinger, lo fa Valerio con `/mcp`). Skill e plugin: 53, tutti visti da Claude Code.
- `-Step after`: 9/9 (MC-01 10 su 10, ER-04 frase chiara, plugin `plutonio` e `rules\plutonio.md` invariati, nessun consenso sui plugin dell'incidente).
- D-57, parte «copia privata»: col sì di Valerio (scheda, 11:24 UTC) la cartella `LocalCache\Local\dev.plutonio.app` del pacchetto `Claude_pzs8sxrjxfjjc` è stata rinominata da lui in `dev.plutonio.app.quarantena-2026-12-12` (niente cancellato; si ripristina ridandole il nome). Da verificare alla prossima apertura del Second Brain dall'app Claude. La parte «-wal/-shm sempre presenti» resta da fare.
