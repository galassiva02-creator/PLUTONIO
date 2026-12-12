# Plutonio 1.2.0 «Dati della base e `routing.json`» — prove

Blueprint: `specs/release-1.2-blueprint.md`, approvato da Valerio il 2026-12-12 11:30 UTC (D-58, scelta V-1 `rollout`). Lavoro fatto in cloud il **2026-12-12** sul ramo `claude/project-thread-kd3who`; sul PC solo la lettura `r12_windows.ps1 -Step pin` (sì di Valerio, 11:52 UTC). Nessun `claude -p`, nessun uso dell'abbonamento, nessun cambiamento in Claude Code.

## Riepilogo

| Prova | Comando | Esito (2026-12-12) |
|---|---|---|
| Prove Rust (escluso `plutonio-desktop`) | `cd app && cargo test --workspace --exclude plutonio-desktop` | **344/344** (prima: 334/334) |
| Schemi JSON | `python3 execution/validation/validate_schemas.py` | **262/262** (nuovi: base 2.0, `routing`, `base-manifest`) |
| Base vera contro lo schema 2.0 | `jsonschema` sulla base | 0 errori, 130 voci |
| Testi dell'interfaccia | `python3 execution/scripts/check_ui_text.py` | 0 problemi in 28 file |
| Prova nel browser | `node e2e/run.mjs` (come in CLAUDE.md) | **57/57** (nuove verifiche in T-42: livello, commit, licenza, «Arriva con Plutonio 1.4.0») |
| Lettura dei commit sul PC | `r12_windows.ps1 -Step pin` | **8/8** controlli, 61 voci, 146 richieste a GitHub, 9,5 min, Claude Code invariato |
| Aggiornamento sul PC | `r12_windows.ps1 -Step update`, «Ripara», `-Step after` | **da fare** (T-68, col sì di Valerio) |

## Tappa per tappa

- **1.2.1** — D-58 in `memory/decisions.md`; FR-045…FR-047, NFR-18; casi T-61…T-68.
- **1.2.2 (T-61)** — schema `ecosystem-base` 2.0: `sector`, `level`, `module`, `executes`, `weight`, `license_use`, `telemetry`, `trust_tier`, `rollout`, commit solo interi o `unknown`. Livelli presi dal catalogo (`execution/scripts/extract_catalog.py` → `execution/data/catalog-levels.csv`, 146 righe) più le scelte di Valerio (`execution/data/base-levels.csv`); `execution/scripts/upgrade_ecosystem_base.py` porta la base da 60 a **130 voci** (70 nuove, Standard con `rollout` 1.4.0, Avanzato 1.6.0). Il file JSON della base è ora la fonte; `build_ecosystem_base.py` resta per la storia.
- **1.2.3** — `app/ecosystem/examples/base_pin.rs` e `r12_windows.ps1 -Step pin`: licenza, ramo e commit intero da GitHub col token di sola lettura (D-41); importazione e verifica di plugin e skill in un archivio nuovo (i dati veri non si aprono); peso e parti eseguibili.
- **1.2.4** — `execution/scripts/apply_pin_report.py`, copia ridotta del rapporto in `execution/data/pin-report-2026-12-12.json`: **30 commit fissati**, 1 licenza (trailofbits, CC-BY-SA-4.0), 45 pesi e parti eseguibili misurati. Restano **senza licenza** e quindi non si installano né si aggiornano (S-08): `anthropics/skills`, `anthropics/skills/canvas-design`, `remotion-dev/skills`. Sei repository hanno parti bloccate dalla verifica (gstack, claude-plugins-official, taste-skill, hyperframes, trailofbits, getsentry): come sempre conta solo ciò che la scheda nomina, il resto non si installa.
- **1.2.5 (T-62, T-63)** — `core/src/consent.rs` `entry_gate`: `rollout` successivo, S-08 (plugin e skill senza commit intero o con licenza sconosciuta) e livelli `SPECIALISTICO`/`ESCLUSO` fuori dalla configurazione standard. Vale in `align::plan` (azione `none`, campo `gate`), nell'approvazione automatica e nell'installatore anche a mano (`S08_NOT_PINNED`, `ROLLOUT_LATER`, `NOT_STANDARD`). **Le voci già installate o già presenti in Claude Code non si toccano.**
- **1.2.6 (T-64, T-65, T-66)** — `app/ecosystem/seed/routing-template.json` (la tabella D-52/D-53 tradotta una volta: 4 settori, 34 righe, 7 sempre attivi) e `app/ecosystem/src/routing.rs` (14 controlli di forma, controllo dei nomi, generatore). «Prepara tutto» e «Ripara» scrivono `routing.json` nella cartella dei dati. Il testo del ponte è **identico byte per byte** in 64 casi (T-66).
- **1.2.7 (T-67)** — `app/dist/src/base_manifest.rs` e schema `base-manifest`: firma Ed25519 con dominio proprio; rifiutati firma cambiata, file cambiato, file in più o in meno, chiave diversa. Solo formato: il canale è della 1.7.0.
- **1.2.8** — Quick Setup: colonna «Livello e versione» (livello, modulo, commit di 7 cifre con quello intero al passaggio del mouse, licenza, «Arriva con Plutonio X»); lo stato mostra il motivo del blocco.
- **1.2.9** — versione 1.2.0; `r12_windows.ps1 -Step update|after`; esempio `routing_check`.

## Scostamenti dal blueprint

- **Livelli fuori dallo standard (1.2.4):** il blueprint dice che le voci diventate Specialistiche o Escluse e già installate restano. Per coerenza, quelle **non** installate non entrano più con «Prepara tutto» (stato «Solo da consultare», motivo scritto). Non cambia nulla su NZXT, dove le voci sono già installate.
- **Pesi:** misurati sull'intero repository al commit; per le schede che nominano solo alcuni componenti il numero è un massimo. Il conto vero di ciò che Claude Code carica arriva con la 1.3.0.
- **Archivio di prova:** `base_pin` usa un archivio nuovo invece di una copia dei dati: è più prudente (i dati veri non si aprono) e la verifica è la stessa.

## 1.2.10 — Sul PC (2026-12-12) e correzione 1.2.1

- PR 10 unita in main (f2deddf, sì di Valerio sulla scheda, 12:39 UTC).
- NZXT: `build_windows.ps1` e `r12_windows.ps1 -Step update` **11/11** (12:46 UTC): Plutonio 1.2.0 installato, schema 9, 9.829 componenti e 3 progetti conservati, registro intatto (2.662 eventi), Claude Code invariato, installatore 1.1.1 in `.tmp\r12\rollback`.
- **Scostamento:** la Panoramica dopo l'aggiornamento non mostrava «Ripara» (nessun problema «sistemabile da solo»), quindi `routing.json` non veniva scritto: «Ripara» lo scrive, ma il controllo non sapeva che mancava. Correzione **1.2.1**: `routing::state` (manca / da un'altra base / valido) e problema «Tabella «quando usare cosa» da aggiornare» con `auto_fix` nell'area Orchestratore; prova `t68_routing_missing_or_stale_is_fixed_by_repair`. `r12 -Step update` conserva ora qualsiasi installatore precedente. Prove: cargo 345/345, e2e 57/57.
- 1.2.1 su NZXT (13:45 UTC): `build_windows.ps1` + `r12 -Step update` **11/11** (commit f8b046b; installatore 1.2.1, schema 9, dati conservati, registro 2.716 eventi, Claude Code invariato).
- Panoramica: «Ripara (1)» compare per la tabella da creare; premuto con computer use (13:54 UTC), nessuna installazione.
- `r12 -Step after` **9/9** (T-68): `routing.json` presente e valido (4 settori, 23 righe pronte, 4 sempre attivi), generato dalla base di questa versione; impronte di Claude Code (impostazioni, plugin, marketplace, regola assente, plugin «plutonio») invariate; copia dei dati integra (9.829 componenti). **1.2.0 chiusa sul PC.**
- Note per la 1.3.0: (1) dopo un aggiornamento la Panoramica mostra per al massimo un'ora l'ultimo controllo della versione precedente (si rifà solo se più vecchio di 60 minuti): rifarlo quando cambia la versione; (2) `r12 -Step update` copia in `rollback` anche installatori molto vecchi (0.1.0…): tenere solo il precedente.
