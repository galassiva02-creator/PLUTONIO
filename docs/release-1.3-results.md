# Plutonio 1.3.0 «Contatore dello spazio e snellimento» — prove

Blueprint: `specs/release-1.3-blueprint.md`, approvato da Valerio il 2026-12-12 13:59 UTC (D-59; V-1 elenco con caselle, V-2 niente `skillOverrides`). Lavoro fatto in cloud il **2026-12-12** sul ramo `claude/project-thread-kd3who`. Nessun `claude -p`, nessun uso dell'abbonamento; in Claude Code cambiano solo le voci che Valerio spegne, con `claude plugin disable/enable --scope user`.

## Riepilogo

| Prova | Comando | Esito (2026-12-12) |
|---|---|---|
| Prove Rust (escluso `plutonio-desktop`) | `cd app && cargo test --workspace --exclude plutonio-desktop --no-fail-fast` | **350/350** (prima: 345/345) |
| Schemi JSON | `python3 execution/validation/validate_schemas.py` | **262/262** (contratto IPC: 167 comandi) |
| Testi dell'interfaccia | `python3 execution/scripts/check_ui_text.py` | 0 problemi in 29 file |
| Prova nel browser | `node e2e/run.mjs` (come in CLAUDE.md) | **59/59** (nuove T-73, T-74) |
| Spegnere e riaccendere con il Claude Code vero | T-72 in `installer/tests/t72_toggle.rs`, Claude Code 2.1.346 in un profilo separato | ok: cambia solo `enabledPlugins`, 2 righe nel registro |
| Conto sul PC, aggiornamento, conto dopo | `r13_windows.ps1 -Step count`, `-Step update`, `-Step after` | **da fare** (T-75, col sì di Valerio) |

## Tappa per tappa

- **1.3.1** — D-59 in `memory/decisions.md`; FR-048…FR-050, NFR-19; casi T-69…T-75.
- **1.3.2 (T-69, T-70)** — `app/ecosystem/src/space.rs`: conto in sola lettura di ciò che Claude Code carica in ogni sessione (descrizioni delle skill con il taglio a 1.536 caratteri, numero di skill, agenti, hook SessionStart e UserPromptSubmit, CLAUDE.md e regole sempre caricati, comandi), con verde/giallo/rosso rispetto a una finestra di riferimento di 200.000 token (impostazione `space_reference_tokens`, anche 1.000.000). «Da dove viene il peso» per plugin, con origine (Plutonio, claude.ai, interno, altro, personali) e doppioni fra plugin. Fonti delle soglie: code.claude.com/docs/en/skills (verificato il 2026-12-12: elenco = 1% del contesto, taglio 1.536 caratteri).
- **1.3.3 (T-71)** — proposte di spegnimento, in quest'ordine: plugin pesanti mai usati negli ultimi 30 giorni (almeno 10% delle descrizioni e almeno 1.000 caratteri), doppioni, voci Specialistiche o Escluse. Mai proposti: voci Standard, il plugin `plutonio`, plugin interni, skill personali. I plugin che arrivano da claude.ai finiscono in «Da spegnere tu».
- **1.3.4 (T-72)** — `app/installer/src/toggle.rs`: `claude plugin disable/enable --scope user` solo per le voci scelte, con rifiuto di interni, claude.ai e nomi non validi; i plugin di Plutonio passano dal piano d'installazione con conferma. Ogni azione nel registro (`plugin.disabled` / `plugin.enabled`). Nessuna rimozione.
- **1.3.5 (T-73, T-74)** — Panoramica: scheda «Spazio in Claude Code» (stato, righe del conto, peso per plugin, «Moduli Avanzati: quanto aggiungerebbero», proposte con caselle e «Spegni i selezionati», «Spenti» con «Riaccendi»). Il controllo rapido riparte da solo quando la versione di Plutonio è cambiata, non solo dopo 60 minuti.
- **1.3.6** — versione 1.3.0; `execution/scripts/r13_windows.ps1` (`-Step count` sola lettura, `-Step update` conserva solo l'installatore precedente e copia `settings.json` prima, `-Step after` controlla che in Claude Code sia cambiato solo `enabledPlugins`); esempio `space_count`.

## Scostamenti dal blueprint

- **Moduli:** il raggruppamento per modulo è mostrato come peso di ogni modulo Avanzato nel contatore e come modulo di ogni voce in Quick Setup, non come schermata a parte.
- **Uso delle skill:** si conta dalle sessioni salvate da Claude Code negli ultimi 30 giorni (chiamate allo strumento Skill); se una skill è usata solo a mano con `/nome` può risultare non usata. Per questo la proposta resta una proposta: decide Valerio.
- **Comandi `disable/enable/details`:** verificati in Claude Code 2.1.346 in cloud; sul PC (2.1.339 al 12 dicembre) li controlla `r13 -Step count` prima di tutto.
