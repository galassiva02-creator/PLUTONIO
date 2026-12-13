# PLUTONIO — Costituzione del progetto

> Da leggere all'inizio di ogni sessione di lavoro. Le specifiche di dettaglio stanno nei documenti dedicati: questo file contiene solo scopo, invarianti, limiti, convenzioni e mappa.

## Scopo
PLUTONIO è un'applicazione desktop che importa, cataloga, verifica, compone, installa e orchestra componenti per agenti AI (skill, plugin, agent, hook, MCP, tool), con un Second Brain ibrido. Primo runtime supportato: Claude Code. Fonte di verità del prodotto: `docs/PLUTONIO_Progetto_Master_v0.3.md`.

## Fase corrente
**Plutonio 1.8.0 — Restyling completo, ottimizzazione e test: fatto in cloud il 2026-12-13, da installare su NZXT (`r18 -Step update`/`-Step after`, T-139)** (blueprint `specs/release-1.8-blueprint.md` approvato il 2026-12-13, D-68, partendo da `main` 1.7.6): menu a sette sezioni, Panoramica con indicatori reali, ricerca nelle liste, operazioni con blocco nell'interfaccia e nel core (`cc_lock`), notifiche a quattro stati e Diagnostica; nessuna funzione tolta, nessun cambio ai dati; nessuna prova con l'abbonamento.
**Plutonio 1.7.0 — Più computer, base aggiornabile, pulizia in blocco, guida: in corso; installata su NZXT il 2026-12-13 (`r17 -Step after` 9/9, T-128); 1.7.1 con le correzioni della Panoramica e «Cambia la chiave» (T-131) e la guida aggiornata; resta Vale-Lab** (blueprint `specs/release-1.7-blueprint.md` approvato il 2026-12-13, D-67): pulizia in blocco con un solo sì, base aggiornabile firmata, inventario, ecosistema sul repository GitHub privato (D-34), guida e tutorial; prima tutto su NZXT, Vale-Lab come ultimo passo dopo un controllo in sola lettura; nessuna prova con l'abbonamento.
**Plutonio 1.6.4 — Modulo Ricerca e Dati: conclusa, installata su NZXT il 2026-12-13 (`r164 -Step after` 17/18, T-121 con scostamento scritto)** (blueprint `specs/release-1.6.4-blueprint.md` approvato il 2026-12-13, D-66): modulo `Ricerca e Dati` con lo specialista `ricerca`, connettori remoti Exa e Firecrawl senza chiave solo per progetto, Crawl4AI solo scheda; nessuna prova con l'abbonamento.
**Plutonio 1.6.3 — Modulo Video e Audio: conclusa, installata su NZXT il 2026-12-13 (`r163 -Step after` 23/23, T-116)** (blueprint `specs/release-1.6.3-blueprint.md` approvato il 2026-12-13, D-65): modulo `Video e Audio` senza guide, HyperFrames e FFmpeg Skill solo per progetto (spenti prima per tutti), statistiche di HyperFrames spente nel progetto, Animation Skills e Video Lens spenti, Whisper a richiesta; nessuna prova con l'abbonamento.
**Plutonio 1.6.2 — Modulo Marketing e SEO: conclusa, installata su NZXT il 2026-12-13 (`r162 -Step after` 18/18, T-111)** (blueprint `specs/release-1.6.2-blueprint.md` approvato il 2026-12-13, D-64): modulo `Marketing e SEO` con kit di sei guide, Instagram Agent acceso solo per progetto, avviso del doppione `marketing` di claude.ai; nessuna prova con l'abbonamento.
**Plutonio 1.6.1 — Moduli Sviluppo e Sicurezza: conclusa, installata su NZXT il 2026-12-13 (`r161 -Step after` 29/29, T-106)** (blueprint `specs/release-1.6.1-blueprint.md` approvato il 2026-12-13, D-63): moduli `Sviluppo` e `Sicurezza`, plugin già installati (Impeccable, security-guidance) e Playwright MCP accesi solo per progetto, voci dei moduli fuori dal conto di «Ripara»; nessuna prova con l'abbonamento.
**Plutonio 1.6.0 — Moduli Avanzati (primo gruppo: Design e Web): conclusa, installata su NZXT il 2026-12-13 (`r16 -Step after` 16/16, T-101)** (blueprint `specs/release-1.6-blueprint.md` approvato il 2026-12-12, D-62): plugin di modulo generati `plutonio-mod-<id>` (solo testo: specialista e kit riconfezionato con licenze ammesse), accensione per tutto Claude Code o per un progetto (`claude plugin enable --scope local` dalla cartella del progetto, con copia), sezione Moduli, H6–H11 scritti ma spenti fino alla Misura, modulo `Design e Web`, Impeccable e security-guidance solo per progetto dopo la prova su Windows; nessuna prova con l'abbonamento.
**Plutonio 1.5.0 — Hook di Plutonio e registro degli hook: conclusa, installata su NZXT il 2026-12-12 (`r15 -Step after`, T-92)** (blueprint `specs/release-1.5-blueprint.md` approvato il 2026-12-12, D-61): programma `plutonio-hook.exe`, che avvia **Claude Code** come hook e non Plutonio (niente rete, nessun processo, nessun modello, mai `allow`); plugin generato `plutonio-hooks` con H1–H5; registro e inventario degli hook; regole di permesso approvate; `grilling` nel Full Workflow; RTK. La 1.4.0 è installata su NZXT (2026-12-12, `r14 -Step after` 17/17, T-81 superata).
**Plutonio 1.4.0 — Nuovo plugin `plutonio`: conclusa** (blueprint `specs/release-1.4-blueprint.md` approvato il 2026-12-12, D-60): orchestratore corto, tabelle per settore da `routing.json`, pianificatore, revisore e quattro specialisti Standard con skill precaricate, regola corta; Context7 col sì (caso A); Ponytail come testo e plugin spento. La 1.3.0 è installata su NZXT (2026-12-12, `r13 -Step after`).
**Plutonio 1.3.0 — Contatore dello spazio e snellimento: conclusa** (blueprint `specs/release-1.3-blueprint.md` approvato il 2026-12-12, D-59): contatore in sola lettura, proposte di spegnimento, `claude plugin disable/enable` solo per le voci scelte da Valerio, nessuna rimozione. La 1.2.1 è installata su NZXT (2026-12-12, `r12 -Step after` 9/9).
**Plutonio 1.2.0 — Dati della base e `routing.json`: conclusa** (blueprint `specs/release-1.2-blueprint.md` approvato il 2026-12-12, D-58): campi nuovi della base, commit obbligatori (S-08), voci nuove solo dalla versione del loro passo (`rollout`), `routing.json` come unica fonte; Claude Code non cambia. La 1.1.1 è installata su NZXT (2026-12-12, `r11 -Step after` 9/9).
**Plutonio 1.1.0 — Messa in sicurezza: codice fatto in cloud il 12 dicembre 2026** (blueprint `specs/release-1.1-blueprint.md` approvato, D-55, D-56, D-57; prove in `docs/release-1.1-results.md`); restano la diagnosi e l'aggiornamento sul PC con `r11_windows.ps1` (T-60). Dopo l'incidente INC-2026-12-12-01 valgono D-54 (regola sugli hook, sostituisce G-03; consenso permanente solo per componenti nominati uno per uno nella base), D-55 («Ripara» non installa nulla e non tocca orchestratore né regola fino alla 1.4.0) e D-56 (plugin della base con hook, connettori o programmi «in attesa» fino al registro degli hook della 1.5.0).
**Rifinitura verso Plutonio 1.0: in corso** (il master finisce con la Fase 8; scelta D-31a, piano `specs/release-1.0-blueprint.md` approvato il 7 dicembre 2026, D-31). Eccezione D-32: entrano nella 1.0 tre funzioni chieste da Valerio (più computer, primo avvio guidato, base dell'ecosistema) come **Fase 9**, blueprint `specs/phase-9-blueprint.md` **approvato l'8 dicembre 2026 (D-33)**: codice solo entro il suo perimetro. Eccezioni ammesse solo dalla Fase 9: scrittura con l'API dei contenuti di GitHub sul **solo** repository dell'ecosistema, con il token a grana fine di Valerio limitato a quel repository e protetto con DPAPI (D-34); avvio di `winget install Anthropic.ClaudeCode` solo se Claude Code manca e solo col sì; dal D-36, connettori con `claude mcp add/remove` (ambito user, accesso fatto dalla persona in Claude) e programmi esterni della base dal loro canale ufficiale (`winget`, `npm`, `pip` in ambiente separato, installatore ufficiale), versione fissata, comando mostrato prima, **un sì per ogni voce**. Dal D-38, il ponte: plugin `plutonio` (orchestratore e agenti, senza codice eseguibile) e connettore locale stdio `plutonio-brain` verso il Second Brain, in ambito user, col sì. Dal D-39, controllo dei componenti già presenti in Claude Code e rimozione con `claude plugin uninstall` / `claude mcp remove` (skill spostate in copia), un sì per voce, reversibile. **Dal D-40 (regola generale):** tutta la configurazione standard già decisa (base dell'ecosistema anche con programmi, Second Brain, orchestratore, ponte, dipendenze, controlli, aggiornamenti non distruttivi) si fa in automatico dopo un solo avvio e dopo la verifica della Fase 3, senza un sì per voce; il permesso si chiede solo per (A) un plugin, una skill o un connettore nuovo, fuori dalla base, spiegando che cos'è e che cosa aggiunge, e (B) una rimozione da Claude Code, dicendo quale, perché e con quali conseguenze (blueprint §5-quinquies). Questo vale come consenso permanente di Valerio per le voci della base nell'elenco «Serve sempre il consenso» qui sotto. **Dal D-54 (punto 4):** quel consenso vale solo per i componenti nominati uno per uno nella scheda della base, al commit fissato, verificati e senza parti eseguibili; radici di prova, di esempio, di cache o nascoste mai.
**Fase 5 — Installazione sicura in Claude Code: conclusa** (D-24, 7 dicembre 2026; prove in `docs/phase-5-results.md`, Plutonio 0.5.0 sul PC). Fasi 1, 2, 3 e 4 concluse (D-16, D-18, D-20, D-22). **Fase 6 — Orchestratore: conclusa** (D-26, 7 dicembre 2026; Plutonio 0.6.0 sul PC, prove in `docs/phase-6-results.md`). **Fase 7 — Second Brain: conclusa** (D-28, 7 dicembre 2026; Plutonio 0.7.0 sul PC, prove in `docs/phase-7-results.md`). **Fase 8 — multi-runtime e marketplace: conclusa** (D-30, 7 dicembre 2026; Plutonio 0.8.0 sul PC, prove in `docs/phase-8-results.md`). Blueprint `specs/phase-8-blueprint.md` approvato da Valerio il 7 dicembre 2026 (D-29): codice solo entro il suo perimetro (solo skill senza codice eseguibile verso Gemini CLI e Codex, plugin altrui solo esportati, raccolte firmate senza pubblicazione, automazioni ad app aperta con tetto); secondo programma per la prova vera: Gemini CLI, installato solo col sì scritto. Blueprint `specs/phase-7-blueprint.md` approvato da Valerio il 7 dicembre 2026 (D-27): codice solo entro il suo perimetro (tutto sul PC, modello locale scaricato solo col sì nell'app, domande a Claude solo con consenso del progetto, lezioni solo con approvazione). Blueprint `specs/phase-6-blueprint.md` approvato da Valerio il 7 dicembre 2026 (D-25): codice solo entro il suo perimetro (agenti senza comandi né rete, copia di lavoro, «Applica» con conferma). Restano in vigore i limiti della Fase 5: Plutonio cambia Claude Code solo con i comandi ufficiali `claude plugin`, solo per componenti approvati senza codice eseguibile, ambiti `user` e `local`.
D-08 decisa: il modello è il Claude Code già installato, con l'abbonamento di Valerio. Blueprint approvato (`specs/phase-4-blueprint.md`, D-21): Plutonio può avviare solo il comando `claude`, con le regole del §2 del blueprint (ADR-011). Restano in vigore i limiti delle fasi precedenti: rete solo verso GitHub (e, dalla Fase 7, verso Hugging Face per il solo modello locale, con conferma e impronte fissate), in sola lettura, solo nel modulo `plutonio-fetch`; nessun processo esterno oltre a `claude`; nessuna credenziale; nessuna esecuzione o installazione di ciò che si importa; nessun modello di intelligenza artificiale oltre al Claude Code di Valerio, solo nel Builder.

## Ruoli
- **Valerio** è il product owner. Non è uno sviluppatore: domande semplici, una per volta, solo per scelte funzionali, costi, accessi e rischi.
- **Claude** svolge il lavoro tecnico e propone le scelte tecniche motivate.

## Invarianti (non negoziabili)
1. Niente codice applicativo prima dell'approvazione del blueprint della fase.
2. Niente API, comandi, formati, stelle, licenze o capacità inventati: si verifica alla fonte e si annotano data e link.
3. Niente esecuzione o installazione di componenti di terze parti: prima import in sola lettura, versione fissata, licenza e rischio valutati.
4. Niente deploy, pubblicazioni, acquisti, attivazioni di piani, accessi ad account, invio di dati o operazioni distruttive senza consenso esplicito.
5. Niente segreti in prompt, repository, log o documenti.
6. Nessun compito è "completato" senza test eseguiti e prove consultabili; se non si è potuto testare, lo si dichiara.
7. I campi ignoti restano `unknown`; le inferenze sono marcate come tali.
8. Le stelle GitHub non sono mai un criterio di approvazione o di sicurezza.
9. Un errore isolato non diventa una regola permanente: proposta, verifica, approvazione.
10. Non si sovrascrivono file preesistenti senza ispezione e backup.

## Serve sempre il consenso di Valerio per
Installare software o modificare il sistema · eseguire codice di terzi fuori da una sandbox · usare credenziali, account o API a pagamento · aprire porte o avviare servizi persistenti · cancellare o sovrascrivere dati preesistenti · pubblicare, distribuire, fare deploy · modificare policy di sicurezza o concedere permessi.

## Metodo
- **BLAST:** Blueprint → Link → Architect → Stylize → Trigger.
- **A.N.T.:** Architecture (procedure in `execution/procedures/`), Navigation (routing), Tools (script piccoli, deterministici, testabili in `execution/scripts/`).
- **Data-first:** schema, input, output, errori, invarianti ed esempi validi e non validi prima dell'implementazione.

## Convenzioni
- Documenti in italiano; identificatori, nomi di campo e codice in inglese.
- Date in formato ISO; orari in UTC nei dati.
- Ogni affermazione su fonti esterne riporta la data di verifica.
- File temporanei in `.tmp/` (escluso da Git).
- Le decisioni si registrano in `memory/decisions.md` quando vengono approvate, con approvatore e data.
- Un requisito nuovo entra prima in `docs/requirements-matrix.md`, con test.

## Comandi verificati
Eseguiti e riusciti il 7 dicembre 2026 su Linux; `probe.sh` anche su Windows in Git Bash (dettagli in `docs/prototype-results.md`):
- `python3 execution/validation/validate_schemas.py` — esempi validi e non validi degli schemi JSON.
- `python3 prototype/import_trial/run_trial.py <corpus> --all` — prova di importazione in sola lettura.
- `python3 prototype/db_benchmark/bench.py <corpus>` — misure su SQLite.
- `bash prototype/adapter_probe/probe.sh` — comandi `claude plugin` in profilo isolato (`CLAUDE_CONFIG_DIR`).

- `cd app && cargo test` — prove del core, dell'importazione, della verifica e del Builder (eseguito il 7 dicembre 2026 su Linux, Rust 1.97, 285/285 alla tappa 8.7; 262/262 su Windows alla P8-17).
- `cd app && cargo build -p plutonio-devbridge && cd ui && npm ci && PLAYWRIGHT_PATH=<percorso di playwright> node e2e/run.mjs` — prova end-to-end delle schermate contro il core, con un GitHub finto locale e un `claude` finto per il Builder e per l'installatore (eseguito il 7 dicembre 2026 in cloud, 50/50 alla tappa 8.6; 55/55 l'8 dicembre 2026 con l'interfaccia semplificata R.UI).
- `cd app && cargo run --release -p plutonio-core --example audit_corpus -- <corpus> <rapporto.json>` — importa e verifica il corpus, senza rete (eseguito il 7 dicembre 2026 in cloud: 4.360 componenti in 3,8 s).
- `cd app && cargo run --release -p plutonio-core --example p3_15 -- <rapporto.json>` — verifica di una cartella di prova su dati temporanei (eseguito il 7 dicembre 2026 in cloud, 12/12).
- `python3 execution/scripts/list_dependencies.py` — rigenera `docs/dependencies.md`.
- 1.8.0 (13 dicembre 2026, Linux): `cargo test --workspace --exclude plutonio-desktop --no-fail-fast` 430/430 (T-134 nel core), e2e 68/68 (T-133…T-138: doppio clic, operazioni incompatibili, cambio pagina, fuori ordine/timeout/connessione persa, modifiche simultanee, quattro larghezze), schemi 269/269, `check_ui_text.py` 0 problemi.
- 1.7.0 (13 dicembre 2026, Linux): `cargo test --workspace --exclude plutonio-desktop --no-fail-fast` 420/420 (T-122 pulizia in blocco con Claude Code 2.1.346 vero; T-123…T-126 base firmata, inventario, ecosistema in cartella), e2e 61/61, schemi 269/269, `check_ui_text.py` 0 problemi.
- 1.6.4 (13 dicembre 2026, Linux): `cargo test --workspace --exclude plutonio-desktop --no-fail-fast` 417/417 (T-118 con Claude Code 2.1.346 vero: Exa e Firecrawl solo nel progetto), e2e 61/61, schemi 269/269, `check_ui_text.py` 0 problemi.
- 1.6.3 (13 dicembre 2026, Linux): `cargo test --workspace --exclude plutonio-desktop --no-fail-fast` 413/413 (T-114 con Claude Code 2.1.346 vero: HyperFrames solo nel progetto), e2e 61/61, schemi 269/269, `check_ui_text.py` 0 problemi.
- 1.6.2 (13 dicembre 2026, Linux): `cargo test --workspace --exclude plutonio-desktop --no-fail-fast` 407/407 (T-107 e T-109 con Claude Code 2.1.346 vero), e2e 61/61, schemi 269/269, `check_ui_text.py` 0 problemi.
- 1.6.1 (13 dicembre 2026, Linux): `cargo test --workspace --exclude plutonio-desktop --no-fail-fast` 401/401 (T-103/T-104 con Claude Code 2.1.346 vero: plugin altrui e connettore `playwright` solo in un progetto), e2e 61/61, schemi 269/269, `check_ui_text.py` 0 problemi.
- 1.6.0 (13 dicembre 2026, Linux): `cargo test --workspace --exclude plutonio-desktop --no-fail-fast` 395/395 (T-96 con Claude Code 2.1.346 vero: modulo acceso con `--scope local` dentro il progetto e spento fuori), e2e 61/61, schemi 268/268, `check_ui_text.py` 0 problemi; `node execution/scripts/r16_browser_probe.mjs --dir <cartella npm> --out <rapporto.json>` (prova a tre del browser).
- 1.5.0 (12 dicembre 2026, Linux): `cargo test --workspace --exclude plutonio-desktop` 380/380 (T-84 con Claude Code 2.1.346 vero: `plutonio-hooks` installato in profilo separato, H1 con `claude --init-only`), e2e 60/60, schemi 265/265, `check_ui_text.py` 0 problemi; `cargo test -p plutonio-hook` (custode S-01).
- 1.4.0 (12 dicembre 2026, Linux): `cargo test --workspace --exclude plutonio-desktop` 358/358 (T-79 con Claude Code 2.1.346 vero), e2e 59/59, schemi 262/262, `check_ui_text.py` 0 problemi; `cargo run -p plutonio-ecosystem --example bridge_preview -- <cartella>` (anteprima del plugin `plutonio` generato).
- 1.3.0 (12 dicembre 2026, Linux): `cargo test --workspace --exclude plutonio-desktop` 350/350 (T-72 con Claude Code 2.1.346 vero in profilo separato), e2e 59/59, schemi 262/262; `cargo run -p plutonio-ecosystem --example space_count -- <plugin-list.json> <cartella di Claude Code> <rapporto.json>` (conto dello spazio in sola lettura).
- 1.2.0 (12 dicembre 2026, Linux): `cargo test --workspace --exclude plutonio-desktop` 344/344, e2e 57/57, schemi 262/262; `python3 execution/scripts/apply_pin_report.py <pin-report.json>` (commit e licenze nella base), `cargo run -p plutonio-ecosystem --example routing_check -- <routing.json>`.
- 1.1.0 (12 dicembre 2026, Linux): `cd app && cargo test --workspace --exclude plutonio-desktop` (333/333, comprese T-47…T-59), e2e 57/57, `cargo run -p plutonio-core --example db_inspect -- <copia di plutonio.db>` (controllo in sola lettura di una copia), `plutonio-mcp --diagnose --data <cartella>` (diagnosi del connettore, sola lettura).

Build dell'app desktop: solo su Windows, con `execution/scripts/build_windows.ps1` (procedura in `execution/procedures/build-windows.md`). Prova e aggiornamento della Fase 3 sul PC: `execution/scripts/p3_15_windows.ps1`; della Fase 4: `execution/scripts/p4_18_windows.ps1` (prova vera, usa l'abbonamento) e `execution/scripts/p4_19_windows.ps1` (aggiornamento). Della Fase 5: `execution/scripts/p5_15_windows.ps1` (ciclo in un profilo separato) e `execution/scripts/p5_16_windows.ps1 -Step install|remove` (prima installazione vera nel Claude Code di Valerio); non usano l'abbonamento. Aggiornamento alla 0.5.0: `execution/scripts/p5_17_windows.ps1`. Della Fase 6: `execution/scripts/p6_00_windows.ps1` (prova breve dell'esecutore, usa l'abbonamento), `execution/scripts/p6_17_windows.ps1` (3 compiti veri su un progetto di prova, usa l'abbonamento) e `execution/scripts/p6_18_windows.ps1` (aggiornamento alla 0.6.0, dopo `build_windows.ps1`). Della Fase 7: `execution/scripts/p7_00_windows.ps1` (prova del modello locale), `execution/scripts/p7_17_windows.ps1` (prova vera del Second Brain: scarica il modello, usa l'abbonamento), `execution/scripts/p7_18_windows.ps1` (stessa prova a rete staccata) e `execution/scripts/p7_19_windows.ps1` (aggiornamento alla 0.7.0, dopo `build_windows.ps1`, che ora prende anche `onnxruntime.dll` con impronta controllata). Della Fase 8: `execution/scripts/p8_14_windows.ps1 -Step setup|test` (installa Gemini CLI 0.72.1, poi prova vera della skill in Gemini), `p8_15_windows.ps1` (raccolta firmata con chiave DPAPI), `p8_16_windows.ps1` e `-Offline` (automazioni, usa l'abbonamento; poi a rete staccata), `p8_17_windows.ps1` (aggiornamento alla 0.8.0, dopo `build_windows.ps1`), `clean_tmp_windows.ps1` (elenca; cancella solo i nomi dati con `-Delete`). Della Fase 9: `execution/scripts/p9_00_windows.ps1` (verifiche alla fonte, sola lettura) e `p9_08_windows.ps1` (aggiornamento alla 0.9.0 dopo `build_windows.ps1`, che ora mette nell'installatore anche `plutonio-mcp.exe`; controlla il connettore del Second Brain in sola lettura, non cambia Claude Code). Della 1.0: `execution/scripts/r1_e2e_windows.ps1` (R.2, collaudo unico: P5-15, P4-18, P6-17, P7-17, P8-15, P8-16 su dati e profilo separati, usa l'abbonamento, meno di 1 $) e `p9_08_windows.ps1` per l'aggiornamento alla versione del repository (R.5, 1.0.0). Della 1.1.0: `execution/scripts/r11_windows.ps1 -Step check` (diagnosi in sola lettura, prima di tutto), poi `build_windows.ps1`, `-Step update` (aggiornamento alla 1.1.0), «Ripara» e Pulizia nell'app, `-Step after` (MC-01, ER-04); non usano l'abbonamento. Della 1.2.0: `execution/scripts/r12_windows.ps1 -Step pin` (sola lettura su GitHub col token D-41, prova sui componenti in un archivio separato), poi `build_windows.ps1`, `-Step update`, «Ripara», `-Step after`. Della 1.3.0: `execution/scripts/r13_windows.ps1 -Step count` (conto in sola lettura), `build_windows.ps1`, `-Step update`, scelte di spegnimento nella Panoramica, `-Step after` (T-75). Della 1.5.0: `build_windows.ps1` (ora anche `plutonio-hook.exe`), `execution/scripts/r15_windows.ps1 -Step update`, «Ripara», `-Step v2` (scelta V-2), `-Step rtk` (scelta V-1, domande di `rtk init -g` a mano), riavvio di Claude Code e accettazioni nella scheda Hook, `-Step after` (T-92); `-Step measure` e `-Step session` sono le misure fatte prima del codice (la seconda usa l'abbonamento). Della 1.6.0: `execution/scripts/r16_windows.ps1 -Step browser` (T-99, prova a tre del browser in una cartella separata, senza modello) e `-Step trial` (T-100, Impeccable e security-guidance accesi solo nella cartella `K:\Claude AI\prova-moduli`), poi `build_windows.ps1`, `-Step update`, «Ripara», «Design e Web» acceso nel progetto di prova, `-Step after` (T-101); nessuno usa l'abbonamento. Della 1.6.1: `build_windows.ps1`, `execution/scripts/r161_windows.ps1 -Step update`, «Ripara», Sviluppo e Sicurezza accesi nel progetto di prova con Impeccable, security-guidance e il browser, `-Step after` (T-106); nessuno usa l'abbonamento. Della 1.6.2: `build_windows.ps1`, `execution/scripts/r162_windows.ps1 -Step update`, «Ripara», Marketing e SEO e Instagram Agent accesi nel progetto di prova, `-Step after` (T-111); nessuno usa l'abbonamento. Della 1.6.3: `build_windows.ps1`, `execution/scripts/r163_windows.ps1 -Step update`, «Ripara», Video e Audio acceso nel progetto di prova con HyperFrames e FFmpeg Skill, Animation Skills e Video Lens spenti per tutti, `-Step after` (T-116); nessuno usa l'abbonamento. Della 1.6.4: `build_windows.ps1`, `execution/scripts/r164_windows.ps1 -Step update`, «Ripara», Ricerca e Dati acceso nel progetto di prova con Exa e Firecrawl, `-Step after` (T-121); nessuno usa l'abbonamento. Della 1.8.0: `build_windows.ps1`, `execution/scripts/r18_windows.ps1 -Step update`, giro delle sezioni (e «Ripara» se la Panoramica lo propone), `-Step after` (T-139); nessuno usa l'abbonamento. Della 1.7.0: `build_windows.ps1`, `execution/scripts/r17_windows.ps1 -Step update`, «Ripara», `-Step base` (cartella da scegliere in «Aggiorna la base»), repository privato e chiave in «Più computer», «Crea un ecosistema nuovo», «Fai l'inventario», `-Step after` (T-128); su Vale-Lab prima di tutto `-Step check` (T-129, sola lettura, senza Rust); nessuno usa l'abbonamento. Della 1.4.0: `build_windows.ps1`, `execution/scripts/r14_windows.ps1 -Step update`, «Ripara» e «Spegni» per Ponytail nella Panoramica, `-Step after` (T-82); la prova guidata T-81 usa l'abbonamento e chiede un sì a parte. Solo con il sì scritto di Valerio; la modalità automatica di Claude Code sul PC li rifiuta, li lancia Valerio in PowerShell. Sul PC non si fanno commit né push: il codice si carica dal cloud.

## Mappa dei documenti
| Documento | Contenuto |
|---|---|
| `README.md` | Stato e indice |
| `docs/requirements-matrix.md` | Requisiti → modulo → fase → test |
| `docs/repository-research.csv` / `.md` | Ricerca dei repository |
| `docs/architecture-options.md` | Confronto delle scelte tecniche |
| `architecture/canonical-data-model.md` | Entità, relazioni, stati, invarianti |
| `architecture/security-model.md` | Threat model, confini di fiducia, permessi |
| `architecture/adapter-contract.md` | Contratto degli adapter e strategia per Claude Code |
| `specs/mvp-scope.md` | Dentro e fuori dall'MVP |
| `specs/acceptance-criteria.md` | Casi di test (T-28…T-42 per la Fase 9, T-47…T-60 per la 1.1.0) |
| `specs/phase-1-blueprint.md` | Blueprint della Fase 1 (approvato) |
| `specs/phase-2-blueprint.md` | Blueprint della Fase 2 (approvato, D-17) |
| `specs/phase-3-blueprint.md` | Blueprint della Fase 3, verifica dei componenti (approvato, D-19) |
| `specs/phase-4-blueprint.md` | Blueprint della Fase 4, Builder e Plugin Factory (approvato, D-21) |
| `docs/phase-1-results.md` | Prove eseguite della Fase 1, tappa per tappa |
| `docs/phase-2-results.md` | Prove eseguite della Fase 2, tappa per tappa |
| `docs/phase-3-results.md` | Prove eseguite della Fase 3, tappa per tappa |
| `architecture/audit-rules.md` | Regole della verifica, con fonti e taratura |
| `architecture/generation-rules.md` | Regole di generazione dei plugin (Fase 4), con fonti |
| `docs/phase-4-results.md` | Prove eseguite della Fase 4, tappa per tappa |
| `specs/phase-5-blueprint.md` | Blueprint della Fase 5, installazione sicura (approvato, D-23) |
| `docs/phase-5-results.md` | Prove eseguite della Fase 5, tappa per tappa, e riepilogo |
| `specs/phase-6-blueprint.md` | Blueprint della Fase 6, orchestratore (approvato, D-25) |
| `docs/phase-6-results.md` | Prove eseguite della Fase 6, tappa per tappa |
| `specs/phase-7-blueprint.md` | Blueprint della Fase 7, Second Brain (approvato, D-27) |
| `docs/phase-7-results.md` | Prove eseguite della Fase 7, tappa per tappa, e riepilogo |
| `docs/phase-8-results.md` | Prove eseguite della Fase 8, tappa per tappa |
| `specs/phase-8-blueprint.md` | Blueprint della Fase 8, altri programmi, raccolte firmate, automazioni (approvato, D-29) |
| `specs/release-1.0-blueprint.md` | Bozza della rifinitura verso la 1.0, dopo la Fase 8 (approvato, D-31) |
| `specs/ui-restyle-blueprint.md` | Interfaccia semplificata: menu a sei sezioni, panoramica con stato reale (approvato, D-42; prova pratica D-43) |
| `specs/phase-9-blueprint.md` | Blueprint della Fase 9: più computer, primo avvio guidato, base dell'ecosistema (approvato, D-33) |
| `docs/release-1.0-results.md` | Prove della rifinitura e della Fase 9, tappa per tappa (R.0 inventario) |
| `specs/release-1.1-blueprint.md` | Blueprint della 1.1.0 «Messa in sicurezza» (approvato, D-55…D-57) |
| `docs/release-1.1-results.md` | Prove della 1.1.0, incidente del 2026-12-12, scostamenti |
| `docs/release-1.2-results.md` | Prove della 1.2.0, lettura dei commit sul PC, scostamenti |
| `docs/release-1.5-results.md` | Prove della 1.5.0, scostamenti, passi sul PC |
| `docs/release-1.7-results.md` | Prove della 1.7.0, scostamenti, passi su NZXT e Vale-Lab |
| `docs/release-1.6.4-results.md` | Prove della 1.6.4, passi sul PC |
| `docs/release-1.6.3-results.md` | Prove della 1.6.3, passi sul PC |
| `docs/release-1.6.2-results.md` | Prove della 1.6.2, passi sul PC, scostamenti |
| `docs/release-1.6.1-results.md` | Prove della 1.6.1, passi sul PC, scostamenti |
| `docs/release-1.6-results.md` | Prove della 1.6.0, prove gratuite sul PC, scostamenti |
| `specs/release-1.8-blueprint.md` | Blueprint della 1.8.0 «Restyling completo, ottimizzazione e test» (approvato, D-68) |
| `docs/release-1.8-results.md` | Prove della 1.8.0, problemi corretti, passi su NZXT |
| `specs/release-1.7-blueprint.md` | Blueprint della 1.7.0 «Più computer, base aggiornabile, pulizia in blocco, guida» (approvato, D-67) |
| `specs/release-1.6.4-blueprint.md` | Blueprint della 1.6.4 «Modulo Ricerca e Dati» (approvato, D-66) |
| `specs/release-1.6.3-blueprint.md` | Blueprint della 1.6.3 «Modulo Video e Audio» (approvato, D-65) |
| `specs/release-1.6.2-blueprint.md` | Blueprint della 1.6.2 «Modulo Marketing e SEO» (approvato, D-64) |
| `specs/release-1.6.1-blueprint.md` | Blueprint della 1.6.1 «Moduli Sviluppo e Sicurezza» (approvato, D-63) |
| `specs/release-1.6-blueprint.md` | Blueprint della 1.6.0 «Moduli Avanzati», primo gruppo Design e Web (approvato, D-62) |
| `specs/release-1.5-blueprint.md` | Blueprint della 1.5.0 «Hook di Plutonio e registro degli hook» (approvato, D-61) |
| `specs/release-1.4-blueprint.md` | Blueprint della 1.4.0 «Nuovo plugin `plutonio`» (approvato, D-60) |
| `docs/release-1.3-results.md` | Prove della 1.3.0, scostamenti |
| `specs/release-1.3-blueprint.md` | Blueprint della 1.3.0 «Contatore dello spazio e snellimento» (approvato, D-59) |
| `specs/release-1.2-blueprint.md` | Blueprint della 1.2.0 «Dati della base e routing.json» (approvato, D-58) |
| `docs/dependencies.md` | Dipendenze dell'app, versioni e licenze |
| `app/` | Codice dell'applicazione (`core/` = crate Rust senza interfaccia) |
| `docs/prototype-results.md` | Risultati misurati del prototipo di Fase 0 |
| `architecture/schemas/` | Schemi JSON ed esempi validi e non validi |
| `prototype/` | Codice usa-e-getta di verifica (non fa parte dell'app) |
| `memory/decisions.md` | Registro delle decisioni e ADR |
| `memory/findings.md` | Risultati della ricerca con fonti |
| `memory/progress.md` | Fatto, in corso, bloccato, prossima azione |
| `memory/task_plan.md` | Piano delle attività |
