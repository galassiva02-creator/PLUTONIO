# Plutonio 1.6.0 «Moduli Avanzati» (primo gruppo: Design e Web) — prove

Blueprint: `specs/release-1.6-blueprint.md`, approvato da Valerio il 2026-12-12 23:21 UTC (D-62, scelte V-1 e V-2 consigliate). Lavoro in cloud tra il 2026-12-12 e il 2026-12-13 sul ramo `claude/project-thread-kd3who`. Nessun `claude -p`, nessun uso dell'abbonamento.

## Riepilogo

| Prova | Comando | Esito |
|---|---|---|
| Prove Rust (escluso `plutonio-desktop`) | `cd app && cargo test --workspace --exclude plutonio-desktop --no-fail-fast` | **395/395** (prima: 380/380) |
| Prove dell'interfaccia | `cd app/ui && PLAYWRIGHT_PATH=… node e2e/run.mjs` | **61/61** (nuova T-98 scheda Moduli) |
| Schemi JSON | `python3 execution/validation/validate_schemas.py` | **268/268** (nuovo `modules.schema.json`; `hooks-registry` 1.1.0; IPC 180 comandi) |
| Testi dell'interfaccia | `python3 execution/scripts/check_ui_text.py` | 0 problemi |
| T-93 hook avanzati | `cargo test -p plutonio-hook --test advanced`; `t84_hooks_plugin::t93_…` | H6–H11 scritti, spenti di serie, fuori da `hooks.json` finché spenti; `claude plugin validate` ok |
| T-94/T-95 plugin di modulo | `cargo test -p plutonio-ecosystem --test t94_modules` | peso dichiarato = misurato (387 caratteri, una skill); `validate --strict` ok; licenze `unknown`, script e immagini rifiutati |
| T-96/T-97 accensione per progetto | `cargo test -p plutonio-ecosystem --test t96_modules_scope`, Claude Code 2.1.346 vero in profilo separato | installato spento in ambito utente; `--scope local` dalla cartella del progetto: acceso dentro, spento fuori; copia di `settings.local.json`; `.gitignore` intatto; cartelle non registrate rifiutate; hook dello Standard invariati |
| T-99 prova a tre del browser (PC, 2026-12-12 23:58 UTC) | `r16_windows.ps1 -Step browser` | **7/7.** Playwright MCP 0.0.87: avvio 206 ms, 25 strumenti, 21.838 caratteri, pagina letta. Chrome DevTools MCP 1.16.0 (statistiche spente): 165 ms, 37 strumenti, 36.604 caratteri, letta. agent-browser 0.45.0: 119 ms, guida 18.292 caratteri, letta. **Scelto Playwright MCP** (primo che passa tutto). Claude Code invariato |
| T-100 Impeccable e security-guidance per progetto (PC, 23:59 UTC) | `r16_windows.ps1 -Step trial` | **14/14.** Accesi con `--scope local` solo in `K:\Claude AI\prova-moduli`; un hook d'avvio ciascuno dentro, nessuno fuori; avvio di `claude --init-only` 2,3 s dentro contro 1,1 s fuori (+1,2 s solo nei progetti dove si accendono); rispenti; `settings.json` personale invariato |
| T-101 sul PC (2026-12-13 00:33 UTC) | build, `r16 -Step update` 15/15, «Ripara», progetto «Prova moduli» (`K:\Claude AI\prova-moduli`), «Design e Web» acceso lì da Valerio, `r16 -Step after` | **16/16.** plutonio-mod-design-web 1.6.1 valido e solo testo, acceso nel progetto e spento fuori e per tutto Claude Code; H6–H11 fuori da `hooks.json`; plugin `plutonio` 1.4.12 acceso, orchestratore 2.948 caratteri; `settings.json` cambiato solo nelle chiavi ammesse; dati integri (4 progetti). **1.6.0 chiusa su NZXT** |

## Tappa per tappa

- **1.6.1** — D-62; FR-059…FR-062, NFR-22; T-93…T-101; `CLAUDE.md`.
- **1.6.2 (T-93)** — H6 fine lavoro con controlli aperti, H7 inizio/fine degli agenti (marcatori del revisore), H8 promemoria qualità dopo le modifiche, H9 notifiche (solo il tipo), H10 cambi di configurazione (solo il nome), H11 programma mancante dopo un errore di comando. Registro con `package: avanzato`, `default_enabled: false`; nuovi eventi nello schema; sezione «Hook avanzati» chiusa nella scheda Hook.
- **1.6.3 (T-94, T-95)** — `ecosystem/seed/modules.json` (7 moduli; `design-web` completo, gli altri arrivano con le 1.6.x); generatore `ecosystem/src/modules.rs`: plugin `plutonio-mod-<id>` con specialista e kit, testi riconfezionati con intestazione di provenienza e `LICENSES.md`, solo licenze ammesse, solo `.md`/`.txt`, al più 1.500 caratteri nell'elenco.
- **1.6.4 (T-96, T-97, T-98)** — `installer/src/modules_plugin.rs` (installazione spenta, accensione per tutto Claude Code o per un progetto registrato, copie, registro); comandi `setup_modules_status/set`, `install_module_status/deploy/toggle`; scheda «Moduli» nella Panoramica con contatore e consiglio «per progetto» oltre 8.000 caratteri; riga del modulo nella tabella del settore del plugin `plutonio`.
- **1.6.5 (T-99, T-100)** — `execution/scripts/r16_browser_probe.mjs` e `r16_windows.ps1 -Step browser|trial`.
- **1.6.6** — versione 1.6.0; `r16 -Step update|after` (T-101).

## Scostamenti dal blueprint

- **Nomi degli specialisti:** `plutonio-mod-design-web:designer`, non `plutonio:designer`: lo specialista sta nel plugin del modulo, così si spegne con lui.
- **Tabella del settore:** nomina lo specialista del modulo in modo fisso («se è disponibile…»), invece di cambiare `routing.json` a ogni accensione: Claude lo usa solo dove il modulo è acceso.
- **Hook avanzati:** spenti significa fuori da `hooks.json`; accenderne uno vale dopo «Ripara». Il plugin degli hook resta sulla linea 1.5.N (cambia solo il numero finale), come `plutonio` resta 1.4.N.
- **Browser:** la prova sceglie Playwright MCP. Il collegamento come connettore del modulo (caso A, un sì) arriva con una 1.6.x, al primo bisogno vero; la prova con Claude al lavoro resta nella Misura (V-2).
- **Impeccable e security-guidance per progetto:** provati su Windows (T-100). L'interruttore per progetto nell'app per plugin che non sono di Plutonio arriva con una 1.6.x; nel frattempo restano spenti dappertutto.
- **Voci Avanzate della base con `rollout` 1.6.0** (shadcn, react-best-practices, modern-web-guidance, expo, exa, Playwright MCP, Chrome DevTools MCP, firecrawl, crawl4ai, trailofbits, getsentry): con la versione 1.6.0 sarebbero entrate in «Ripara». Nuovo blocco `module` (`core/src/consent.rs`, prova `core/tests/module_gate.rs`): arrivano solo con i moduli; quelle già installate restano dove sono. Trovato dalla prova T-57 dopo il cambio di versione.
- **Da sistemare (piccolo):** dopo «Ripara» la Panoramica conta ancora come intervento la voce `vercel-react-best-practices` bloccata dal blocco `module` («Ripara (1)», «non riuscito»): le voci nei moduli non devono contare come problemi. Il menu a tendina dei progetti nella scheda Moduli non si usa da computer use in sottofondo: l'accensione l'ha fatta Valerio.
- **canvas-design:** non riconfezionata (licenza `unknown`); resta un plugin intero, a richiesta.
