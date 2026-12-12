# Risultati della rifinitura verso Plutonio 1.0

**Piano:** `specs/release-1.0-blueprint.md` (D-31) e `specs/phase-9-blueprint.md` (D-33). Ramo `claude/project-thread-a7h0u9`.

## Tappa R.0 — inventario delle prove (2026-12-08, in cloud)

Metodo: per ogni caso T-01…T-27 di `specs/acceptance-criteria.md` ho cercato nei risultati delle Fasi 1-8 (`docs/phase-*-results.md`) la riga d'esito, sia con il nome del caso sia con le prove P-xx che i blueprint collegano a quel caso. Nessuna prova è stata rilanciata in questa tappa: lo stato riportato è quello scritto al momento della prova. Il collaudo unico (R.2) le rilancerà tutte insieme.

| Caso | Prova dove | Esito scritto | Limiti |
|---|---|---|---|
| T-01 Import sicuro | F2 `import/tests/acceptance.rs` | Superata | — |
| T-02 Classificazione mista | F2 `acceptance.rs` | Superata | — |
| T-03 Cross-agent e host-specific | F2 `acceptance.rs` | Superata | — |
| T-04 Duplicato | F3 `audit/tests/relations.rs` | Superata | — |
| T-05 Conflitto | F3 `relations.rs`; F4 P4-08 (composizione bloccata) | Superata | — |
| T-06 Licenza ignota | F1, F2 `acceptance.rs`, F8 P8-02 | Superata | — |
| T-07 Richiesta naturale | F4 P4-04 (Claude finto); P4-18 sul PC, 5 richieste vere | Superata | Una delle 5 richieste vere bloccata da un falso positivo, poi corretto |
| T-08 "Non lo so, scegli tu" | F4 P4-05 (Claude finto) | Superata | Provata solo con Claude finto |
| T-09 Installazione riuscita | F4 P4-14, F5 P5-04 con Claude Code vero 2.1.337 in profilo separato; P5-16 installazione vera nel Claude Code di Valerio | Superata | — |
| T-10 Installazione fallita | F5 P5-05: errore a ogni passo, anche con Claude Code vero; F8 P8-06 | Superata | — |
| T-11 File modificato a mano | F5 P5-07, F8 P8-05 | Superata | — |
| T-12 Aggiornamento con permesso nuovo | F5 P5-08 | Superata | — |
| T-13 Prompt injection | F2 `acceptance.rs`, F4 P4-10, F6 P6-13 | Superata | — |
| T-14 Segreti | F1, F3, F4 P4-11, F5 P5-13, F6 P6-14, F7 P7-14, F8 P8-09 | Superata | — |
| T-15 Confine di progetto | F1 (archivio), F7 P7-05 (parole e significato) | Superata | — |
| T-16 Provenienza | F7 `brain/tests/docs.rs` | Superata | — |
| T-17 Autonomia e approvazione | F1, F5 P5-11, F6 P6-15 | Superata | — |
| T-18 Dichiarazione onesta | F4 P4-02, F5 P5-12, F6 P6-11 | Superata | — |
| T-19 Build reale | F1 sul PC (25 controlli); aggiornamenti veri 0.5→0.8 (P5-17, P6-18, P7-19, P8-17) | Superata | In F1 "aggiornamento" era una reinstallazione; dalla F5 aggiornamenti veri sopra la versione installata |
| T-20 Metriche dinamiche | F2 `core/tests/import.rs` | Superata | — |
| T-21 Ricerca | F1 core + interfaccia | Superata | — |
| T-22 Validazione dell'host | F4 P4-13, anche con Claude Code vero 2.1.337 (`validate --strict`) | Superata | — |
| T-23 Blocco dei non approvati | F1, F5 P5-01 | Superata | — |
| T-24 Lezioni controllate | F7 P7-11 (`brain/tests/lessons.rs`) | Superata | — |
| T-25 Offline | F1 parziale (prove indirette); F7 P7-18 a rete staccata 7/7; F8 P8-16 offline 7/7 | Superata dalla F7 | La prova F1 sull'app installata non è mai stata rifatta da sola; coperta da P7-18 |
| T-26 Sandbox assente | F3 (test d'esecuzione sempre "non verificabile") | Superata | Plutonio non esegue codice importato: nessuna sandbox usata |
| T-27 Nessuna auto-approvazione | F1, F3, F5 P5-13, F6 P6-13, F7 P7-09, F8 P8-07 | Superata | — |

Riepilogo: **27 casi su 27 hanno una prova con esito "superata"** nei risultati delle fasi, quasi tutti con limiti già dichiarati. T-28…T-36 (Fase 9) sono progettati, non eseguiti.

Correzione al piano: il blueprint della rifinitura (§4, R.1) indicava T-10 e T-22 come "citati solo indirettamente". L'inventario mostra che hanno prove dirette (P5-05 e P4-13, anche con Claude Code vero). R.1 si riduce quindi a: rilanciarle nel collaudo unico e aggiornare lo stato in `specs/acceptance-criteria.md` (che dice ancora "non eseguito" per tutti), cosa che si fa alla R.4.

Limiti aperti che restano tali (dalle fasi): T-08 provato solo con Claude finto; uso vero di una skill in Gemini CLI non provato (D-29a); Codex non provato; 4 sorgenti finte `example-org/fixture-repo-*` nei dati di Valerio (pulizia alla R.3).

## Tappa 9.1 — base dell'ecosistema (2026-12-08, in cloud)

- Schema nuovo `architecture/schemas/ecosystem-base.schema.json` (stati ammessi nella base: `da_importare`, `da_verificare`, `da_installare`, `solo_riferimento`, `escluso`; `pronto` e `da_configurare` esclusi per costruzione), con 1 esempio valido e 5 non validi (stato «pronto», «installato», licenza vuota, stelle, commit inventato).
- Generatore `execution/scripts/build_ecosystem_base.py` (nessuna rete): elenco curato dal master §5 e §25, più commit, licenza e data del controllo da `docs/repository-research.csv` (2026-12-07). `--check` dice se il file salvato è aggiornato.
- File `app/core/seed/ecosystem-base.json`: **44 schede**. Per modo d'installazione: 17 plugin per Claude Code, 9 skill singole, 12 non installabili da Plutonio (strumenti, framework, servizi, MCP), 6 solo riferimento. Per stato: 16 da importare, 14 da verificare, 14 solo riferimento. Nessuna è "pronta" o "installata".
- Aggiunta su richiesta di Valerio (2026-12-08 00:15 UTC): `HKUDS/CLI-Anything`, letta dalla pagina pubblica (copia del 2026-11-23): Apache-2.0, plugin per Claude Code con codice Python → «da verificare»; commit non ancora fissato (l'API di GitHub per questo repository non è raggiungibile dal cloud: si fissa all'importazione).
- Prove: `python3 execution/validation/validate_schemas.py` **247/247**; `cargo test -p plutonio-core --test ecosystem_base` **3/3** (T-34: nessuno stato vietato, ignoti espliciti, fonti con data, niente stelle, CLI-Anything presente).
- Non fatto in questa tappa: collegare la base al catalogo e al primo avvio (tappe 9.3-9.4).

## Tappa 9.0 — prova di sola lettura sul PC (2026-12-08 00:21 UTC)

Lanciata da Valerio con il suo sì (scheda «Sì, la lancio ora»): `execution/scripts/p9_00_windows.ps1`, rapporto `.tmp\p9-00-20261208-002145\report.json`. **10/10 controlli superati.** Nulla installato o cambiato.

- Computer: Windows 11 Pro 10.0.26300 a 64 bit, 294,9 GB liberi, WebView2 158.0.4370.61, Git for Windows 2.56.1.
- WinGet v1.29.380 presente; `winget show --id Anthropic.ClaudeCode --exact` trova il pacchetto, editore «Anthropic PBC», versione **2.1.334** nel catalogo WinGet.
- Claude Code 2.1.332 installato con l'**installatore nativo** (`%USERPROFILE%\.local\bin\claude.exe`, aggiornamenti automatici attivi, canale `latest`).
- `claude auth status`: JSON leggibile, uscita 0, `authMethod = claude.ai`. Chiavi presenti: `loggedIn`, `authMethod`, `apiProvider`, `loginExpiresAt`, `subscriptionType`, `planTier`, `configDirectory` e altre; tra queste c'è anche l'email, che Plutonio **non legge né salva** (la prova ha salvato solo i nomi delle chiavi).
- `claude doctor`: uscita 0, si chiude da solo, «No installation issues found», API e accesso raggiungibili.

Conseguenze per il primo avvio (passo 2): il controllo si fa con `claude --version` + `claude auth status` (uscita e `authMethod`) + `claude doctor` (uscita). WinGet si usa **solo se Claude Code manca**: su un PC con l'installatore nativo non va mai avviato (avrebbe due installazioni). Il catalogo WinGet può essere indietro rispetto all'installatore nativo; dopo un'installazione con WinGet gli aggiornamenti automatici di Claude Code non sono attivi (fonte: https://code.claude.com/docs/en/setup, letta il 2026-12-07) e il primo avvio lo dirà.

## Aggiornamento della base dopo D-05, D-35, D-36 (2026-12-08)

- D-05 risolta: «SIGMA MCP» è Figma MCP. Voce `figma-mcp` con il server remoto ufficiale `https://mcp.figma.com/mcp` e il comando `claude mcp add --transport http figma https://mcp.figma.com/mcp` (fonte Figma letta il 2026-12-08).
- D-36: nuovi modi d'installazione `claude_mcp` ed `external_program` nello schema; avviso obbligatorio (`warning`) per ECC, MiroFish e RobustVideoMatting.
- Base rigenerata: 44 schede. Modo: 18 plugin, 9 skill, 3 connettori, 13 programmi esterni, 1 solo riferimento (il repository di Claude Code, che è Claude Code stesso, installato dal passo 2). Stato: 16 da importare, 27 da verificare, 1 solo riferimento. Nessuna "pronta" o "installata".
- Prove: schemi 247/247, base valida per lo schema, `cargo test -p plutonio-core --test ecosystem_base` **4/4**.

## Tappa 9.2 — identità del PC ed ecosistema firmato (2026-12-08, in cloud)

- Migrazione `0009_multipc.sql` (tabelle `device`, `ecosystem`, `ecosystem_member`, `ecosystem_change`, `ecosystem_problem`, `expected_component`, `setup_run`, `setup_step`); schema del database alla versione 9.
- `plutonio-fetch::ecosystem_repo`: lettura e scrittura con l'API dei contenuti di GitHub sul solo repository dell'ecosistema (token in intestazione, mai nei messaggi; 409/422 = conflitto). È l'unico punto del codice che scrive in rete (controllo automatico in `fetch/tests/no_side_channels.rs`).
- Crate nuovo `app/multipc`:
  - `remote.rs`: stessa interfaccia per il repository GitHub e per una cartella (riserva e prove);
  - `signed.rs`: file JSON firmati Ed25519 con la chiave del PC (Fase 8), prefisso di dominio proprio;
  - `ecosystem.rs`: identità del PC (chiave creata solo con conferma), crea / guarda / collegati (impronta del fondatore confermata a vista), membri da accettare o togliere con conferma, cambi numerati per PC, invio e lettura;
  - `token.rs`: token a grana fine controllato nella forma, protetto con DPAPI in un file, mai nel database, noto al mascheratore dei segreti.
- Prove (`cargo test -p plutonio-multipc`, **3/3**):
  - **T-29**: due "PC" (due cartelle dati, due chiavi) sulla stessa cartella condivisa. Creazione, collegamento con impronta sbagliata rifiutato, cambio di un PC non accettato in attesa, applicato dopo l'accettazione, cambio nell'altra direzione, nessuna ripetizione, PC tolto → cambi ignorati, il PC non può togliere sé stesso;
  - **T-30**: cambio manomesso dopo la firma, file senza firma, cambio firmato da un estraneo nella cartella di un membro, nomi non previsti → tutti ignorati e segnalati, solo il cambio buono applicato; `ecosystem.json` sostituito da un altro fondatore → Plutonio si ferma;
  - token: forma, salvataggio e rilettura, assente dal database, mascherato.
- `cargo test` completo: **295/295**.
- Limiti: il percorso GitHub è provato con un GitHub finto (`fetch/tests/ecosystem_repo.rs`), non ancora con il repository vero di Valerio (serve che lo crei, con il token: tappa 9.8). Lo stato "che cosa contiene l'ecosistema" (componenti voluti o esclusi) si usa dalla 9.3.

## Decisione D-38 — il ponte verso Claude Code (2026-12-08 00:30 UTC)

Valerio lavora sempre in Claude Code. Aggiunti al blueprint il §5-ter, la tappa 9.9 e le prove T-39 e T-40: plugin `plutonio` (orchestratore e agenti, senza codice eseguibile) e connettore locale stdio `plutonio-brain` verso il Second Brain, entrambi in ambito utente. Comandi verificati alla fonte (https://code.claude.com/docs/en/mcp e https://code.claude.com/docs/en/plugins-reference, lette il 2026-12-08).

## Tappa 9.3 — piano di allineamento (2026-12-08, in cloud)

- `app/multipc/src/align.rs`: la base (44 schede) entra tra i componenti previsti (`seed_base`, ripetibile); esclusione e reinclusione reversibili, diventano cambi firmati se il PC è in un ecosistema; i cambi degli altri PC (voci volute, escluse, approvate con impronta) si applicano in ordine.
- `plan`: per ogni voce, stato calcolato **su questo PC**, motivo in parole semplici e azione (prendere da GitHub, copiare, verificare, installare, connettore, programma, nulla). «Pronto» solo se c'è un'installazione in Claude Code con controllo di salute «ok»; connettori e programmi non sono mai «pronti» finché le tappe 9.6 e 9.7 non danno il controllo vero.
- Prove (`cargo test -p plutonio-multipc`, **6/6** in tutto):
  - **T-35**: con le sole schede nessuna voce è pronta; importato → da verificare; approvato → da installare; installato senza salute → da configurare; installazione fallita → non pronto; salute ok → pronto; esclusione reversibile;
  - **T-31**: due PC. Sul secondo: parte uguale e installata, parte con **impronta diversa → «da verificare», non installata**, parte assente → da prendere da GitHub, plugin del Builder → da copiare, esclusione fatta sul primo PC → esclusa anche qui.
- Limite: il piano non installa nulla; il collegamento con l'installatore arriva con il primo avvio (9.4) e le schermate (9.5).

## Tappa 9.4 — primo avvio guidato (2026-12-08, in cloud)

- `app/multipc/src/setup.rs`: sette passi (0 ecosistema, 1 computer, 2 Claude Code, 3 Second Brain, 4 orchestratore, 5 componenti, 6 verifica finale), esiti «a posto» / «da fare» / «non possibile», con motivo in parole semplici e azioni proposte (ognuna con il sì quando cambia qualcosa). Il motore non installa, non scarica e non cambia Claude Code: legge i fatti da un'interfaccia `SetupProbe` (il PC vero si collega alla 9.5) e scrive il rapporto in `setup_run` e `setup_step`, più un evento nel registro.
- Prove (`cargo test -p plutonio-multipc --test p9_04`, **3/3**; multipc 9/9 in tutto):
  - **T-28**: cartella dati vuota → PC nuovo, passo 0 «crea l'identità»; poi le due scelte «crea un ecosistema» / «collegati»; nessuna scheda «pronta»;
  - **T-32**: PC configurato, primo avvio ripetuto due volte → tutti i passi a posto, nessuna azione, nessuna installazione, importazione o cambio nell'ecosistema;
  - **T-33**: Claude Code assente → «da fare» con `winget install Anthropic.ClaudeCode` col sì (o la pagina ufficiale se WinGet manca); accesso non fatto → «da fare» con l'accesso nel browser; dopo l'accesso il rilancio è a posto.
- Limite: i fatti veri del PC (Windows, WebView2, `claude -v`/`auth status`/`doctor`, modello locale) si collegano con le schermate (9.5) e si provano sul PC (9.8).

## Testi dell'interfaccia riscritti (FR-036, richiesta di Valerio del 2026-12-08 00:41 UTC)

- Regole e glossario in `docs/ui-text-guide.md`; controllo automatico `execution/scripts/check_ui_text.py` (0 problemi in 24 file dell'interfaccia).
- Riscritti i testi di tutte le schermate (`app/ui/src`) e circa 90 messaggi dei moduli Rust (errori, avvisi, esiti): parole semplici, niente gergo (fonte, copia di sicurezza, «Crea», connettore, azione automatica), grammatica controllata.
- Prove: `cargo test --no-fail-fast` **301/301**; prova nel browser `node e2e/run.mjs` **50/50** (aggiornata ai testi nuovi, nessuna prova tolta).

## Base dell'ecosistema: sei repository per i social (richiesta di Valerio del 2026-12-08 01:08 UTC)

Letti dal cloud con `git fetch --depth 1` il 2026-12-08, commit fissati nella base (ora **49 voci**):

| Voce | Tipo | Licenza | Commit | Note |
|---|---|---|---|---|
| Jakeschincariol/instagram-agent-skill | plugin, 13 skill | MIT | d03c56b | 6 script Python facoltativi |
| heygen-com/hyperframes | plugin, 9 skill (prima solo riferimento) | Apache-2.0 | 7601485 | Node.js 22+, FFmpeg; repository di oltre 11.000 file |
| MegaTroll222/VOX-COLLAGE-BROLL | skill | MIT | 2e9b8a9 | nessun programma; richiede il servizio esterno MaxFusion (account, costi da verificare) |
| artemnovitckii/claude-animation-skills | plugin, 11 skill | MIT | 53f914f | Node.js, Python, FFmpeg; il kit di preparazione non lo lancia Plutonio |
| feitangyuan/onetake | skill | PolyForm-Noncommercial-1.0.0 | 10ca725 | Valerio lo tiene per uso personale (scheda del 2026-12-08 01:12 UTC) |
| lemomo-ai/lemo-opuscar | plugin | MIT AND CC-BY-NC-4.0 | 439b98a | i film creati sono di chi li crea, anche per uso commerciale |

Valerio ha scelto il 2026-12-08 01:08 UTC che i componenti della base con programmi si installino in automatico (dopo la verifica): regola D-40, da scrivere. Il connettore MaxFusion non è nella base: è un connettore nuovo e chiede il sì (D-40 A). Prove: `ecosystem_base` 4/4, schemi 247/247, `build_ecosystem_base.py --check` uguale.

## D-40 nel motore (2026-12-08, in cloud)

- `app/core/src/consent.rs`: consenso permanente (`grant` / `revoke` / `active`), registrato come approvazione della persona (`decided_by = 'user'`, una sola volta); `expected_for` collega una versione alla sua scheda prevista (anche per sottocartella); `auto_approve` approva le voci previste non bloccate dalla verifica, rifiuta le voci nuove (`not_expected`, caso A) e annota tutto nel registro (`component.auto_decided`).
- Migrazione 0009 (non ancora uscita sul PC): tabelle `standing_consent` e `standing_grant`; il controllo del database sulle installazioni ammette parti che eseguono programmi **solo** per versioni coperte da un consenso attivo.
- Installatore: per le voci coperte niente conferma di installazione, di prima installazione o di permessi nuovi; restano le conferme di rimozione, ritorno alla versione precedente e file modificati a mano. Plugin e skill previsti si copiano com'erano, script compresi (controllo solo sui percorsi).
- Primo avvio: azioni della configurazione standard segnate `auto` (Claude Code con WinGet, modello locale, profilo, prova breve, «Prepara tutto»); restano alla persona nome del PC, scelta dell'ecosistema, token, accesso agli account e accettazione di un PC nuovo.
- Prove: **T-42** (`installer/tests/standing_consent.rs`, con Claude Code 2.1.337 vero in un profilo separato): senza consenso nulla si approva; con un solo consenso un plugin con hook e script e una skill con script previsti si approvano e si installano senza conferme; un plugin nuovo resta fuori; la rimozione aspetta il sì; il consenso ritirato toglie l'automatismo. `cargo test --no-fail-fast` **302/302**, schemi 247/247.
- Da fare: comandi e schermata «Prepara tutto» (9.5), esecuzione automatica di importazione, verifica, connettori e programmi (9.5-9.7), orchestratore che propone un componente nuovo solo con la spiegazione (caso A).

## Tappa 9.5 (prima parte) — «Prepara tutto» (2026-12-08, in cloud)

- `app/ecosystem/src/prepare.rs` e comandi nuovi (`setup_prepare_all`, `setup_prepare_tick`, `setup_prepare_status`, `consent_status`, `consent_revoke`, `align_plan`, `align_exclude`, `setup_run`, `setup_report`; contratto IPC a 125 comandi): un solo gesto registra il consenso, poi l'app aperta fa avanzare il lavoro un passo alla volta (presa da GitHub al commit fissato, verifica, approvazione col consenso, installazione in ambito utente). Se la fonte ha plugin si installano quelli, altrimenti le skill. Già installato e in salute → saltato. Connettori e programmi: «in attesa» fino alle tappe 9.6 e 9.7.
- Schermata «Prepara tutto» (`app/ui/src/screens/Setup.tsx`): la regola spiegata in parole semplici, il pulsante, l'avanzamento passo per passo, il piano dei componenti previsti con «Non installarlo» / «Rimetti tra i previsti», «Ferma la configurazione automatica».
- Prove:
  - `ecosystem/tests/prepare_all.rs` (T-42 dall'interfaccia, GitHub finto e Claude Code 2.1.337 vero in un profilo separato): senza il gesto nulla parte; dopo il gesto due voci previste (un plugin con hook e script, una skill con script) prese, verificate, approvate e installate **senza nessuna richiesta di conferma**; secondo giro: niente reinstallato (2 «già a posto»); consenso ritirato → si ferma;
  - `cargo test --no-fail-fast` **303/303**; prova nel browser **51/51** (nuovo passaggio «Prepara tutto»).
- Da fare in 9.5: il controllo vero del PC per il primo avvio (Windows, WebView2, `claude -v` / `auth status` / `doctor`) nell'app desktop, e la schermata dell'ecosistema tra più PC.
- Aggiunta (stesso giorno): `app/ecosystem/src/probe.rs`, i fatti veri del PC per il primo avvio (sistema, architettura, WebView2 se l'app desktop è aperta, Claude Code con versione e accesso come il controllo preliminare dell'ADR-011, WinGet cercato tra i percorsi senza avviarlo, modello locale, compiti riusciti, plugin visti da `claude plugin list --json`); collegato all'app desktop (non compilabile in cloud: si prova sul PC alla 9.8). Schermata: «Controlla il computer» con i sette passi. Prove: `ecosystem/tests/probe.rs` (il primo avvio con i fatti veri non installa nulla), prova nel browser 51/51.
- Aggiunta: comandi `ecosystem_*` (stato, identità del PC, chiave protetta, guarda, crea, collegati con l'impronta vista, accetta o togli un PC con conferma, aggiorna; contratto IPC a 133 comandi) e la sezione «Più computer» nella schermata «Prepara tutto». Prove: `ecosystem/tests/ecosystem_cmds.rs` (due PC su una cartella condivisa: impronta sbagliata rifiutata, accettazione solo con conferma, token mai nel database né nel registro), `cargo test --no-fail-fast` **305/305**, prova nel browser **51/51**.

## Tappa 9.6 — connettori remoti (2026-12-08, in cloud)

Comandi verificati alla fonte il 2026-12-08 e provati con Claude Code 2.1.339 in un profilo separato (`CLAUDE_CONFIG_DIR`):
`claude mcp add --transport http --scope user <nome> <indirizzo>` (doppione: «already exists», codice 1), `claude mcp get <nome>`
(righe `Scope:`, `Status:`, `URL:`; nome assente: codice 1), `claude mcp remove --scope user <nome>`. L'ambito user sta in
`<profilo>/.claude.json`, chiave `mcpServers`. Plutonio non scrive mai quel file e non tocca credenziali.

| Connettore | Indirizzo | Fonte (verificata il 2026-12-08) | Comando |
|---|---|---|---|
| Figma | `https://mcp.figma.com/mcp` | https://developers.figma.com/docs/figma-mcp-server/remote-server-installation | ufficiale |
| Hostinger | `https://mcp.hostinger.com` | https://www.hostinger.com/support/11079316-hostinger-api-mcp-server/ | ufficiale |
| ElevenLabs | `https://api.elevenlabs.io/v1/mcp` | https://elevenlabs.io/docs/eleven-api/resources/mcp-server | **dedotto** dalla forma generica (la pagina mostra solo i connettori di claude.ai) |
| n8n | dato da Valerio (`https://<suo n8n>/mcp-server/http`) | https://docs.n8n.io/connect/connect-to-n8n-mcp-server/mcp-client-examples | ufficiale |

Fatto:
- base: campo `connector` nello schema `ecosystem-base` e nel generatore; voce nuova `n8n` (50 voci); schemi 247/247.
- `model`: `PluginCommand::McpAddHttp/McpRemove/McpGet`, nome solo kebab, indirizzo solo https senza credenziali né spazi.
- `installer/src/connector.rs`: aggiunta automatica solo per voci previste, non escluse, con «Prepara tutto» attivo (D-40);
  un connettore con lo stesso nome già presente non si sovrascrive mai («c'era già» o «c'era già, con un altro indirizzo»);
  rimozione solo con `confirmed: true` (D-40 B); controllo dello stato; registro `connector.*`.
- migrazione 0009: tabelle `connector_url` e `connector_installation`.
- piano di allineamento: `pronto` solo se collegato; `da_configurare` se manca l'accesso (/mcp in Claude) o l'indirizzo.
- «Prepara tutto» aggiunge i connettori dopo plugin e skill, uno per passo; 5 comandi `install_connector_*` (IPC 138).
- schermata: sezione «Connettori» con indirizzo di n8n, «Controlla», «Togli da Claude Code» con conferma che dice le conseguenze.

Prove: `installer/tests/connectors.rs` (T-37) 3/3 con Claude Code vero; `cargo test` 308/308; e2e 51/51 (passo T-42 esteso
con l'indirizzo di n8n); testi 0 problemi. Limite: in cloud la rete verso i servizi è chiusa, quindi lo stato «collegato»
e l'accesso con /mcp si provano solo sul PC (9.8).

## Tappa 9.7 — programmi esterni (2026-12-08, in cloud)

Canali e versioni verificati alla fonte il 2026-12-08 (manifesti WinGet da https://github.com/microsoft/winget-pkgs al HEAD del giorno;
npm e PyPI con la versione pubblicata quel giorno; comandi dai README ufficiali). Opzioni di `winget install` da
https://learn.microsoft.com/en-us/windows/package-manager/winget/install; `uv tool` da https://docs.astral.sh/uv/concepts/tools/.

| Voce | Canale | Pacchetto e versione fissata | Note |
|---|---|---|---|
| FFmpeg (nuova, dipendenza) | WinGet | `Gyan.FFmpeg` 9.1 | GPL-3.0; serve a Whisper e alle skill video |
| uv (nuova, dipendenza) | WinGet | `astral-sh.uv` 0.13.13 | Apache-2.0 o MIT; ogni programma Python in un ambiente separato |
| RTK | WinGet | `rtk-ai.rtk` 1.3.0 | comando dal README ufficiale |
| Wispr Flow | WinGet | `WisprFlow.WisprFlow` 1.6.1710 | proprietario, account proprio |
| Google Antigravity | WinGet | `Google.Antigravity` 2.38.0 | proprietario, account Google |
| Vercel Skills CLI | npm | `skills` 1.10.1 | |
| Playwright CLI | npm | `@playwright/cli` 0.1.25 | il README dice `@latest`: Plutonio fissa la versione |
| Graphify | uv | `graphifyy` 0.9.128 | comando `graphify` |
| Whisper | uv | `openai-whisper` 20250625 | il README usa pip; uv tool = stesso pacchetto in un ambiente separato (**dedotto**); scarica PyTorch |
| Browser Use | uv | `browser-use` 1.0.9 | comando `browser-use` nel pacchetto |
| MiroFish, Remotion, RobustVideoMatting, Video Use | nessuno | — | restano «da controllare» con la spiegazione; non si installano |

Fatto:
- `model/src/programs.rs`: solo `winget`, `npm`, `uv`; argomenti costruiti dal codice, versione sempre fissata (niente `latest`
  o intervalli), nomi controllati; WinGet con `--scope user --silent` e accettazione degli accordi (D-40); nessuna shell.
- `installer/src/program.rs`: anteprima con comando, licenza, requisiti e avvisi; installazione automatica solo con «Prepara tutto»;
  prima le dipendenze; un programma già presente non si reinstalla né cambia versione; voce senza canale mai installabile;
  disinstallazione solo con la conferma e solo di ciò che ha installato Plutonio; dopo una rimozione la voce esce dai previsti
  (anche per i connettori), così «Prepara tutto» non la rimette.
- 4 comandi `install_program_*` (IPC 142); installazione in sottofondo, una alla volta; la preparazione li richiama finché finiscono.
- migrazione 0009: tabella `program_installation`; base a 52 voci con il campo `program`; sezione «Programmi» nella schermata.
- L'app sul PC usa i programmi veri; il ponte di sviluppo e le prove nel browser non avviano programmi.

Prove: `installer/tests/programs.rs` (T-38, esecutore finto) 2/2; `programs_real.rs` con **npm e uv veri** in cartelle temporanee
(installazione di `skills` 1.10.1 e `graphifyy` 0.9.128, controllo, disinstallazione) 1/1; `programs_host.rs` (sottofondo) 1/1;
`cargo test` 312/312; e2e 51/51; testi 0 problemi. Limite: WinGet esiste solo su Windows, si prova sul PC alla 9.8.

## Tappa 9.9 — ponte con Claude Code (2026-12-08, in cloud)

Comandi verificati il 2026-12-08 con Claude Code 2.1.339 in un profilo separato: `claude mcp add --scope user <nome> -- <programma> <argomenti…>`
registra un connettore stdio; `claude mcp get` mostra `Type: stdio`, `Command:` e `Args:`; fuori da una cartella fidata lo stato è
«Not checked (folder not trusted…)», quindi il collegamento vero si vede solo dentro Claude Code (prova sul PC alla 9.8).
Protocollo MCP dalla specifica 2025-11-25 e dalla 2026-07-28 (https://modelcontextprotocol.io/specification): il server risponde a
`initialize` e rifiuta `server/discover` con -32601, così un client nuovo torna al modo classico.

Fatto:
- crate nuovo `app/mcp-brain` (programma `plutonio-mcp`): connettore stdio con 6 strumenti in italiano (`progetti`, `cerca`, `leggi`,
  `lezioni`, `componenti`, `proponi_nota`); vede solo l'area Generale e i progetti col consenso; ogni testo passa dal mascheramento;
  apre il database senza migrazioni (`Store::open_existing`); `proponi_nota` scrive solo in `brain_proposal` (al massimo 50 in attesa).
- plugin `plutonio` (`ecosystem/src/bridge.rs`): skill `orchestratore` e agenti `pianificatore` e `controllore`, solo testo, con l'elenco
  dei componenti **pronti** e dei connettori; versione 1.0.N che cresce solo se il contenuto cambia; «Prepara tutto» lo genera per ultimo,
  lo importa dalla cartella dei dati, lo verifica, lo approva col consenso permanente e lo installa o aggiorna in ambito utente.
- connettore `plutonio-brain` registrato da «Prepara tutto» (`installer/src/connector.rs::add_brain`, comando `install_connector_brain`,
  nuovo `PluginCommand::McpAddStdio` con percorso assoluto e argomenti controllati); mai sovrascritto se c'è già con un altro programma;
  due voci previste nuove: `plutonio/ponte` e `plutonio/second-brain`, ognuna escludibile.
- note proposte: `brain/src/proposals.rs`, comandi `brain_proposal_list` e `brain_proposal_decide` (IPC 145); «Salva» le aggiunge al
  progetto come documento in `note-da-claude-code/`, «Scarta» no; riquadro «Note proposte da Claude Code» nella schermata Second Brain.
- Windows: `build_windows.ps1` compila `plutonio-mcp.exe` e lo mette nell'installatore accanto a `onnxruntime.dll`; l'app lo registra
  con `--data <cartella dei dati>` e `--runtime <onnxruntime.dll>`.

Prove:
- **T-40** (`mcp-brain/tests/t40.rs`, 2/2): protocollo, consenso (il progetto senza consenso non compare e non si legge), segreto
  mascherato, proposta solo in coda, «Salva» e «Scarta», la nota salvata si trova con `cerca`; poi il programma vero registrato in
  Claude Code vero, `mcp get` lo vede stdio, e una sessione stdio col programma avviato risponde a 4 richieste; infine tolto.
- **T-39** (`ecosystem/tests/prepare_all.rs`, con Claude Code vero): «Prepara tutto» installa i componenti, registra `plutonio-brain`
  (programma e cartella dei dati giusti) e installa il plugin `plutonio` in ambito utente; la skill elenca solo i pronti e nomina il
  connettore; nessuno script né hook nel plugin; al secondo giro nulla si reinstalla (versione 1.0.1); con un componente nuovo pronto
  il plugin passa a 1.0.2 e la vecchia versione sparisce.
- `cargo test --no-fail-fast` **314/314**; e2e **51/51**; schemi 247/247; testi 0 problemi.

Limiti: lo stato «collegato» del connettore e l'uso dentro Claude Code (orchestratore che chiama gli agenti, `cerca` da Claude) si provano
sul PC (9.8). Se Plutonio si aggiorna mentre Claude Code tiene aperto `plutonio-mcp.exe`, Windows può bloccare la sostituzione del file:
da controllare alla 9.8 (**dedotto**, non provato). Il riquadro delle note proposte non ha una prova nel browser (la logica è provata in Rust).

## Tappa 9.10 — ciò che c'era già in Claude Code (2026-12-08, in cloud)

Comandi verificati il 2026-12-08 con Claude Code 2.1.339 in un profilo separato: `claude plugin list --json` dà per ogni plugin
`id`, `scope`, `version`, `enabled` e `installPath`; `claude mcp list` scrive una riga «nome: indirizzo o comando (tipo) - stato»;
i connettori in ambito utente stanno in `mcpServers` del file `.claude.json` del profilo; `claude mcp add-json --scope user <nome> <json>`
rimette un connettore con la configurazione esatta di prima (intestazioni comprese).

Fatto:
- `installer/src/existing.rs`: lettura (plugin non di Plutonio, skill nella cartella `skills` del profilo, connettori non aggiunti da
  Plutonio), tabella `existing_component` (migrazione 0009), proposta per voce («tenere», «tenere con avviso», «togliere», «solo da
  vedere» fuori dall'ambito utente); rimozione solo con la conferma e solo in ambito utente, con copia di `settings.json` e `.claude.json`
  in `existing-backup/`: plugin con `claude plugin uninstall` (il marketplace resta, così si può reinstallare), connettori con
  `claude mcp remove` (configurazione salvata nella copia), skill **spostate** nella copia; dopo, controllo che Claude Code risponda;
  «Rimetti com'era» con `claude plugin install`, `claude mcp add-json` o spostando indietro la skill (mai sopra una skill con lo stesso nome).
- `ecosystem/src/existing.rs`: `setup_existing_check` / `setup_existing_tick` importano **in sola lettura** le cartelle trovate e le
  passano alla verifica della Fase 3; nulla si approva o si installa.
- 7 comandi nuovi (IPC 152); riquadro «Altro in Claude Code» nella schermata «Installati» con «Controlla Claude Code», «Togli da Claude
  Code» (mostra prima che cosa cambia) e «Rimetti com'era».

Prove:
- **T-41** (`ecosystem/tests/existing_t41.rs`, con Claude Code vero): un plugin da un marketplace locale, una skill e un connettore con
  un'intestazione messi a mano; trovati 3, verificati (plugin e skill con esito, connettore «non verificabile»), nulla approvato;
  senza sì nulla cambia; col sì tolti con copia e Claude Code risponde; «Rimetti com'era» li riporta (connettore identico a prima);
  una voce dell'organizzazione resta solo da vedere e la rimozione è rifiutata; 6 eventi nel registro.
- Prova nel browser: skill messa a mano trovata, verificata, tolta solo dopo «Sì, toglilo», rimessa. **52/52**.
- `cargo test --no-fail-fast` **315/315**; schemi 247/247; testi 0 problemi.

Limiti: l'ambito «organizzazione» (managed) non si può creare in cloud senza permessi di amministratore: la regola è provata con una voce
scritta nel database, non con un plugin managed vero. I connettori aggiunti in Claude Desktop o claude.ai che `claude mcp list` non vede
restano invisibili. Il passo 5 del primo avvio rimanda per ora alla schermata «Installati». Le cartelle importate per la verifica restano
nel catalogo come componenti normali.

## Tappa 9.8 — prima prova sul PC (2026-12-08, sì di Valerio alle 11:07 UTC)

`build_windows.ps1` + `p9_08_windows.ps1` al commit 47ebd01:
- `p9_08`: **16/16**. Plutonio 0.9.0 installato sopra la 0.8.0, schema 8 → 9 con backup (8 → 9), 91 componenti e 1 progetto
  conservati, registro integro, `onnxruntime.dll` ufficiale, `plutonio-mcp.exe` accanto all'app (sha256 0175585…), il connettore risponde a
  `initialize` (protocollo 2025-11-25), dà i 6 strumenti e l'elenco dei progetti visibili sui dati veri, in sola lettura.
- `cargo test` su Windows: **fallita T-41**. Sul PC Claude Code elenca anche 4 plugin interni «@builtin» (es. `cc-plugin-privacy@builtin`,
  senza cartella) che in cloud non compaiono: Plutonio li trattava come «altro in Claude Code». Corretto: i plugin `@builtin` sono parte di
  Claude Code e non si elencano né si tolgono. Corretto anche l'indirizzo dei connettori letto da `claude mcp list` (senza « (HTTP)»).
  Siccome `cargo test` si ferma alla prima prova fallita, le prove dei crate successivi su Windows vanno rifatte.
- Il programma installato alla 0.9.0 ha ancora il difetto: si reinstalla con il rilancio (lo script ora accetta lo schema già a 9).
- Rilancio al commit ce61529 (11:19 UTC): `p9_08` **16/16** (0.9.0 corretta reinstallata, backup conservati); `cargo test` su Windows 235 passate,
  1 fallita: la prova del comando `McpAddStdio` usava un percorso «/opt/…» che su Windows non è assoluto (difetto della prova, non del
  programma). Corretta con un percorso assoluto su entrambi i sistemi; `build_windows.ps1` ora usa `--no-fail-fast`, così una prova
  fallita non nasconde le altre.
- Terzo lancio al commit 2207eba (11:24 UTC): `build_windows.ps1` tutto riuscito, `cargo test --no-fail-fast` su Windows **293/293**
  (le restanti prove di Linux sono solo per Linux), comprese T-37, T-38 (anche npm e uv veri, se presenti), T-40 col programma vero
  dentro Claude Code vero, T-41 e T-42. Tappa 9.8, primo passo: **superato**. Prossimo: «Prepara tutto» nell'app, sul Claude Code di Valerio.
- «Prepara tutto» sul PC (11:31 UTC): tutte le voci GitHub fallite con «Il ramo o tag «57d90c8» non esiste». La base fissa i commit in forma
  abbreviata (7 cifre) e il modulo di rete accettava solo commit interi, rami o tag. Verificato il 2026-12-08 che l'API `commits/{ref}`
  accetta anche il commit abbreviato e restituisce quello intero; corretto: si prova prima il commit abbreviato e si rifiuta una risposta
  che non inizia con quelle cifre (prova in `fetch/tests/local_server.rs`). Le prove in cloud non lo vedevano perché il GitHub finto ignora il riferimento.
- «Prepara tutto» sul PC, secondo tentativo (11:53 UTC): commit riconosciuti, ma GitHub ha fermato le richieste anonime (60 l'ora).
  Correzioni: **D-41** token di sola lettura della persona (protetto con DPAPI, mandato solo all'API, prova
  `d41_token_only_to_the_api_and_archive_straight_from_codeload`; il controllo `no_side_channels` ammette una sola intestazione di accesso
  in lettura); archivi presi direttamente da `codeload.github.com/<repo>/legacy.zip/<commit>` (stesso host del reindirizzamento dell'API;
  che non consumi il limite dell'API è **dedotto**, da confermare sul PC) con ritorno all'API se non va; commit interi nella base
  (14 commit abbreviati risolti il 2026-12-08 con `git fetch --filter=blob:none`), così non serve chiedere a GitHub di risolverli.
  Comandi `setup_github_token_save/status/remove` (IPC 155), riquadro nel «Primo avvio». `cargo test` 317/317, e2e 52/52, schemi 247/247.
- «Prepara tutto» sul PC, terzo tentativo (12:24 UTC, col token): tutte le prese da GitHub riuscite, connettori aggiunti (accesso da fare in
  Claude con /mcp), `plutonio-brain` collegato, programmi installati (uv, FFmpeg, Browser Use, Graphify, Playwright, RTK, Skills CLI,
  Whisper, Wispr Flow). Molti plugin «Non riuscito», per cinque cause, tutte corrette:
  1. **Marketplace intero installato.** La scheda `anthropics/claude-plugins-official` (tipo «marketplace», «i singoli plugin si scelgono uno
     per uno») copriva ogni plugin del repository, perché la ricerca della scheda prendeva la prima in ordine alfabetico invece della più
     precisa. Ora vince la scheda più precisa (`…/plugins/plugin-dev`) e una scheda «marketplace» non copre i suoi plugin: restano nel
     catalogo, «Solo da consultare». I plugin già installati per questo errore compaiono nel riquadro «Installati fuori dalla base» del Primo
     avvio, da togliere solo col sì di Valerio (D-40 B; comando `install_outside_base`, IPC 156).
  2. **`validate --strict`.** Gli avvisi dell'autore (per esempio `author` mancante, tipi TypeScript) facevano fallire il controllo. Per i
     plugin previsti copiati com'è col consenso permanente si usa `claude plugin validate` senza `--strict` (verificato il 2026-12-08 con
     Claude Code 2.1.339 su ui-ux-pro-max, ponytail, n8n skills ed ECC: con `--strict` «Validation failed», senza «passed with warnings»);
     i pacchetti generati da Plutonio restano severi. Il messaggio d'errore ora riporta la prima riga utile di Claude Code.
  3. **Voce di marketplace senza `plugin.json`** (`anthropics/skills`, Supabase): Plutonio scrive il `plugin.json` con le sole skill della voce
     sotto `skills/` (la voce `source: "./"` era letta come cartella «.» e non trovava file).
  4. **Versione mancante o non x.y.z** (context7, emil, CLI-Anything, lemo-opuscar…): nella copia si scrive una versione x.y.z dai numeri
     dichiarati, `0.0.0` se non ce ne sono; nome riportato a minuscole con trattini se serve.
  5. **Collegamenti** (`CLAUDE.md`, `.opencode/skills`, script di HyperFrames): non servono a Claude Code e non si copiano più.
  Doppioni (`impeccable`, `hallmark`: un plugin nella radice e uno in sottocartella con lo stesso nome): se ne installa uno solo.
  `ffmpeg-skill` resta bloccato dalla verifica (corretto così). Prova nuova `installer/tests/base_repos.rs` con Claude Code vero;
  `cargo test` 318/318, e2e 52/52, schemi 247/247.
- Scelta di Valerio (scheda delle 12:41 UTC, «Tieni i 7 utili, togli il resto»): entrano nella base, come schede su sottocartella del
  marketplace ufficiale, `frontend-design`, `feature-dev`, `code-review`, `code-simplifier`, `pr-review-toolkit`, `security-guidance`,
  `typescript-lsp`, più il programma `typescript-language-server` 6.1.0 (npm, Apache-2.0, verificato sul registro il 2026-12-08) che serve
  a `typescript-lsp`. Base: 60 voci. Gli altri plugin del marketplace installati per errore restano nel riquadro «Installati fuori dalla base».
- «Prepara tutto» sul PC, quarto tentativo (13:50 UTC, dopo `p9_08` 16/16): tutto a posto tranne due voci, corrette:
  `claude-api` (anthropics/skills) rifiutato da Claude Code perché i nomi «claude-…», «anthropic-…», «anthropics-…», «cc-plugin-…»
  sono riservati ad Anthropic fuori dal marketplace ufficiale: nella copia il nome prende il prefisso «plutonio-»; `core-skills` di HyperFrames
  è una vecchia voce sulla stessa cartella del plugin `hyperframes` (che ha già il suo plugin.json): ora si salta come doppione, e «già
  installato con lo stesso nome» vale «già a posto». `ffmpeg-skill` resta bloccato dalla verifica.
- Domanda di Valerio: su un PC nuovo con un altro account Claude? Il passo «Claude Code» del primo avvio riconosceva «non installato» e
  «senza accesso», ma le azioni non erano collegate a nulla. Aggiunto il comando `setup_action` (IPC 157): «Accedi a Claude» apre
  `claude auth login --claudeai` in una finestra visibile (l'accesso lo fa la persona nel browser, con qualunque account), «Installa
  Claude Code» apre `winget install --exact --id Anthropic.ClaudeCode` (blueprint della Fase 9, D-33). Plutonio usa l'account con cui è
  collegato Claude Code su quel PC. Provato in cloud solo il percorso del comando; l'apertura delle finestre si vede solo su Windows.
  `cargo test` 318/318, e2e 52/52, schemi 247/247.

## R.UI — Interfaccia semplificata e stato reale (piano `specs/ui-restyle-blueprint.md`, D-42, D-43)

Fatto in cloud il 2026-12-08 sul ramo `claude/project-thread-w321ub` (partito da `claude/project-thread-a7h0u9` e unito con ec29086).
- Menu a sei sezioni (Quick Setup, Crea e importa, Fonti catalogo e installati, Verifiche, Second Brain, Impostazioni e dati), comprimibile;
  panoramica all'avvio (dal logo); schede per sezione. Compiti, controlli automatici e altri programmi in «Impostazioni e dati › Processi interni»;
  progetti e computer collegati in «Impostazioni e dati». Nessun comando, servizio o schermata cancellato (solo `Home.tsx`, sostituita dalla panoramica).
- Stato reale (§4-bis): modulo `app/ecosystem/src/health.rs`, comandi `setup_health_check/tick/last` (IPC 160 dopo l'unione con 0085010), sola lettura; rapporto in
  `<dati>/health/last.json` e nel registro («health.check»). Prova pratica dell'orchestratore solo con «Verifica completa» (D-43): compito di sola
  lettura su un progetto di prova di Plutonio, mai «Applica»; vale 7 giorni nei controlli rapidi.
- Controlli automatici senza costi attivati da Plutonio (aggiornamenti delle fonti, nuova verifica, Second Brain), uno per tipo, ogni giorno, ad app aperta.
- Il ponte di sviluppo ora ha i fatti del PC dal `claude` di prova (prima «non disponibile» nella prova del browser).
- Prove: `cargo test` **319/319** (nuove `ecosystem/tests/health.rs` T-46, 2/2: quattro stati, file presenti ma non visti da Claude Code ≠
  «Funzionante», connettore da accedere = «Attenzione», Second Brain vuoto = «Non verificato», prova pratica che non applica mai);
  browser **55/55** (nuove T-43 menu e comprimibile, T-44 le 16 voci della 0.9.0 raggiungibili e azioni rapide, T-45/T-46 panoramica uguale al
  rapporto del core e verifica completa); `check_ui_text.py` 0 problemi. **Non provato sul PC:** serve la prossima build (`build_windows.ps1`).

## R.2 e R.5 — preparazione (2026-12-08)

- Unita l'interfaccia semplificata (PR 1, ramo `claude/project-thread-w321ub`, piano D-42): avanzamento lineare, `cargo test` 320/320,
  IPC 160.
- Versione **1.0.0** in tutti i crate, `tauri.conf.json`, `ui/package.json` e `package-lock.json`.
- `execution/scripts/r1_e2e_windows.ps1` (R.2): rilancia in fila P5-15, P4-18, P6-17, P7-17, P8-15 e P8-16, ognuna su dati e profilo
  separati, e confronta le impronte delle impostazioni e dei plugin del Claude Code vero prima e dopo. Rapporto in `.tmp\r1-e2e-<ora>\report.json`.
- `p9_08_windows.ps1` prende la versione da `tauri.conf.json`: serve anche per la R.5 (aggiornamento a 1.0.0).

## R.2 e R.5 — esito sul PC (2026-12-08, sì di Valerio alle 14:13 UTC)

- `build_windows.ps1` al commit e8722e0: tutto riuscito, `cargo test` su Windows **297/297**, installatore `Plutonio_1.0.0_x64-setup.exe` (14,19 MB).
- `r1_e2e_windows.ps1` (`.tmp\r1-e2e-20261208-141641`, ~17 min): P5-15 4/4, P4-18 6/6, P8-15 2/2, P8-16 5/5; **profilo vero di Claude Code
  invariato**. P6-17 16/17 e P7-17 25/27, per due motivi:
  1. le prove delle fasi 6, 7 e 8 controllavano che la copia dei dati arrivasse *esattamente* allo schema di allora (6, 7, 8): con la 1.0 arriva
     allo schema 9, quindi il controllo era sbagliato, non il programma. Corretto in «schema attuale o successivo».
  2. P7-17, compito con la skill del catalogo: il passo ha usato davvero la skill (`plutonio-conta-parole:conta-parole`, vista in `system/init`),
     ha risposto «14 parole», ma ha aggiunto che senza il titolo sarebbero 11; il controllore ha dato «non verificato». È il comportamento voluto
     (Plutonio non dichiara riuscito ciò che non può confermare); il risultato del controllore varia tra un lancio e l'altro (alla Fase 7 era
     «verificato»). Resta come limite scritto, non come difetto.
  Spesa stimata: P6-17 0,196 $, P7-17 0,088 $ (più P4-18 e P8-16, entrambi sotto i valori delle fasi), dentro l'abbonamento.
- `p9_08_windows.ps1` (R.5): **16/16**. Plutonio **1.0.0** installato sopra la 0.9.0, schema 9, 9.902 componenti e 1 progetto conservati,
  registro integro (925 eventi), backup conservati (13), `plutonio-mcp.exe` risponde sui dati veri.

## R.3 — pulizia (2026-12-08, sì di Valerio alle 17:32 UTC)

- Cancellate dal PC, con `clean_tmp_windows.ps1 -Delete`, le cartelle delle prove in `.tmp` (p4-18, p5-15, p6-17, p7-17, p8-15, p8-16, p9-00,
  r1-e2e); restano `ort-cache`, `build-windows` e `p9-08`. Il primo lancio non aveva cancellato nulla: lanciato direttamente in PowerShell,
  l'elenco con le virgole arrivava come nomi uniti da spazi; lo script ora accetta entrambe le forme.
- Restano, come limite scritto: le 4 fonti finte `example-org/fixture-repo-*` nei dati di Plutonio di Valerio (Plutonio 1.0 non ha un comando
  per togliere una fonte; nel controllo delle fonti risultano «non trovate») e le cartelle delle app di prova della Fase 0 (`shellcmp`), che si
  possono cancellare a mano.

## 1.0.1 — correzioni dopo l'uso sul PC (2026-12-08, segnalazione di Valerio alle 17:54 UTC)

Valerio ha segnalato doppioni in Claude Code, connettori «invisibili» e un «Ripara» che non risolveva gli errori. Cause e correzioni:

- **Doppioni (ECC).** Claude Code aveva già `ecc@ecc`, installato da Valerio; «Prepara tutto» ha installato anche `ecc@plutonio-local`.
  Ora, prima di approvare, «Prepara tutto» rilegge che cosa c'è in Claude Code (`install_existing_scan`, D-39) e non installa un plugin
  con lo stesso nome preso da un altro elenco; il piano lo dà «pronto». La copia già fatta compare nel riquadro «Da togliere: fuori dalla
  base o doppioni» e si toglie solo col sì (D-40 B).
- **claude-api.** Il pacchetto preparato prima della correzione del nome riservato veniva riusato. Ora un pacchetto con nome riservato
  o una copia di plugin senza `.claude-plugin/plugin.json` si rifà.
- **«Ripara».** Contava anche ciò che non può fare: connettori che aspettano l'accesso, componenti bloccati dalla verifica (FFmpeg Skill),
  connettori che non si collegano. Ora questi sono «serve te», con l'istruzione. Il modello locale del Second Brain si scarica premendo
  «Ripara» (D-40, configurazione del Second Brain; la pressione è la conferma nell'app chiesta dal D-27).
- **Connettori.** Figma, Hostinger ed ElevenLabs erano registrati bene (`claude mcp list`: «Needs authentication»). Non compaiono tra i
  connettori dell'app Claude, che mostra solo quelli di claude.ai: l'accesso si fa in Claude Code con `/mcp`.
- Nell'elenco dei connettori di Valerio c'è il plugin `pdf-helper-pro` con indirizzi finti (`mcp.example.invalid`): è un componente del
  corpus di prova, non suo; si può togliere da «Altro in Claude Code» col sì.

Prove in cloud: cargo 321/321 (nuova prova `blocked_and_already_in_claude_code_elsewhere` in `multipc/tests/p9_03.rs`), e2e 55/55,
schemi 247/247, testi 0 problemi. Sul PC: da fare con il sì di Valerio (build_windows + p9_08, poi «Ripara»).

## 1.0.2 — dopo la prima sera d'uso (2026-12-08, sera)

- **App ferma durante «Ripara».** Il controllo dei doppioni chiedeva a Claude Code anche `claude mcp list`, che prova a collegarsi a ogni
  connettore (63 sul PC di Valerio): oltre un minuto con l'app bloccata. Ora «Prepara tutto» legge solo `claude plugin list`
  (`install_existing_scan` con `plugins_only`).
- **«Ripara» sembrava fare una cosa sola.** Ciò che non riesce ora si dice alla fine, con il motivo; una voce senza parti installabili
  (Agency Agents: gli agenti stanno in cartelle per argomento, non in `agents/`) non conta più come riparabile.
- **D-48 (Valerio, 21:24 UTC):** MiroFish, RobustVideoMatting, connettore n8n e n8n Skills escono dal pacchetto standard (solo riferimento; una scheda di riferimento non copre più i componenti, quindi ciò che era già installato va nel riquadro «Da togliere»).
- **D-47 (Valerio, 20:47 UTC):** entrano Remotion Skills (`remotion-dev/skills` al commit 1441a11, fonte
  https://www.remotion.dev/docs/ai/skills) e Video Use come skill (`browser-use/video-use` al commit 43cfc56, MIT; librerie Python e chiave
  ElevenLabs al primo uso, chieste da Claude). Remotion resta riferimento (si avvia con npx dentro i progetti). FFmpeg Skill: eccezione da
  definire quando si legge la regola che la blocca (il pacchetto npm 4.40.11, verificato in cloud, risulta compatibile: 72/72).
  MiroFish e RobustVideoMatting restano fuori.
- **App ferma cambiando sezione durante «Ripara» o le verifiche.** Il core era protetto da un `Mutex` non equo: i passi continui di «Ripara» e della verifica lasciavano le altre schermate senza turno. Prima correzione `parking_lot::FairMutex` (provata sul PC alle 21:33 UTC: non basta, un solo passo dura decine di secondi). Ora il programma apre due istanze del core sugli stessi dati: «Prepara tutto»/«Ripara» e le verifiche della panoramica girano sulla seconda, le schermate sulla prima.
- **«plutonio-brain» non verificabile.** Fuori da una cartella fidata Claude Code risponde «Not checked»: ora Plutonio prova da sé il suo connettore (risposta a `initialize`, al massimo 10 s, senza leggere i dati).
- Prove in cloud: cargo 321/321, e2e 55/55, schemi 247/247, testi 0 problemi. Base: 61 voci.

## 1.0.2 — prova sul PC fatta da Claude (2026-12-08, 21:44 UTC in poi)

Con il controllo dello schermo concesso da Valerio: le schermate rispondono durante «Ripara» (due istanze del core). Restavano 3 voci «da completare», ora corrette:
- **FFmpeg Skill bloccata (S-08).** Il blocco veniva da `.github/scripts/publish_plugin_branch.sh` riga 91, uno script di pubblicazione del repository che Claude Code non usa (elenco di testi «curl», «wget», «bash»). Regole `2026-12-08.1`: i file sotto `.github/` contano come documentazione e l'installatore non li copia. Eccezione stretta, non generale (D-47).
- **Hallmark «da installare».** In Claude Code c'è già lo stesso plugin, installato da Plutonio da un'altra fonte: ora conta come pronto.
- **«C'è già un'altra operazione in corso».** Un'installazione rimasta a metà dopo la chiusura dell'app bloccava le altre: all'apertura Plutonio la segna come interrotta (`recover_interrupted`, evento `install.recovered`).
- Agency Agents resta «da verificare»: i suoi agenti stanno in cartelle per argomento e l'importatore li legge come documenti.
- Prove in cloud: cargo 321/321. Da provare sul PC dopo la build.
- **Esito sul PC (22:06 UTC, bc147f7):** p9_08 16/16, «Ripara» senza voci non riuscite; Panoramica «55 su 56 a posto», resta solo Agency Agents. Connettori 4/4, skill e plugin 59/59.
- **Stato condiviso fra le schermate.** Cambiando sezione durante «Ripara» la nuova schermata non sapeva del lavoro in corso: mostrava «Non c'è un controllo in corso» e «Ripara» di nuovo premibile, e il nuovo esito arrivava solo alla schermata lasciata. Ora controllo e riparazione hanno un solo stato per tutta l'app (`ui.tsx`). e2e 55/55 (tolto il passo dell'indirizzo n8n, uscito con D-48).
- **Esito sul PC (22:17 UTC, 8673f8e):** p9_08 16/16. «Verifica completa» avviata e seguita cambiando sezione (Verifiche, catalogo con 9.925 componenti, Panoramica): avanzamento visibile ovunque, pulsante disattivato, app reattiva. Finita in circa 3,5 minuti: prova pratica dell'orchestratore riuscita, 55 su 56 a posto. Nota: la barra resta a lungo su «Chiedo a Claude Code quali skill e plugin vede…».

## 1.0.3 — orchestratore rivisto, pacchetto di installazione, guida (2026-12-08)

- **D-49** (Valerio, 22:31 UTC): sette regole nuove per il plugin `plutonio` in Claude Code (`ecosystem/src/bridge.rs`): elenco anche nel pianificatore, elenco per gruppi d'uso, lavori semplici fatti subito, un componente per bisogno, controlli con prove vere e al massimo 2 giri di correzione, pianificatore e controllore in sola lettura (controllore su `sonnet`), passi indipendenti in parallelo e Second Brain consultato all'inizio. Prova `bridge::tests::rules_d49`; `prepare_all` installa il plugin con il Claude Code vero.
- **Pacchetto per altri computer:** `execution/scripts/package_windows.ps1` (dopo `build_windows.ps1`): cartella e zip sul Desktop con installatore, impronta SHA-256, `LEGGIMI.txt` e la guida.
- **Guida illustrata:** `docs/guida/guida.html` → `docs/guida/Guida-Plutonio.pdf` (10 pagine, immagini dalle prove e2e).
- Prove in cloud: cargo 322/322.

## Nota del 2026-12-12 (tappa 1.1.12 della 1.1.0)

- **Versioni 1.0.4, 1.0.5 e 1.0.6 sul PC:** questo documento non riporta un loro collaudo sul PC con rapporto consultabile; per quanto scritto qui sono **non provate** sul PC. La 1.0.6 è quella in uso su NZXT al momento dell'incidente INC-2026-12-12-01 (`docs/release-1.1-results.md`).
- **Numero D-50:** in `memory/decisions.md` si passa da D-49 a D-51; il numero D-50 non è stato usato.
