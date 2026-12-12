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
| Conto sul PC, aggiornamento, conto dopo | `r13_windows.ps1 -Step count`, `-Step update`, `-Step after` | count **8/8**, update **11/11**, after 5/6 (vedi sotto, T-75) |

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

## Sul PC (NZXT, 2026-12-12)

- PR 12 unita in main (721df78, sì di Valerio 14:31 UTC). `r13 -Step count` si fermava in PowerShell 5.1 per `$prevVer:` (lettura come unità): corretto in PR 13 (6b49a8a, sì 14:34 UTC), controllato col parser di PowerShell 7.5.4.
- `r13 -Step count` **8/8**: Claude Code 2.1.339 ha `disable`, `enable`, `details`; stato rosso, 242.546 caratteri, 675 skill, 7 hook all'avvio, 26 proposte; Claude Code invariato.
- `build_windows.ps1` + `r13 -Step update` **11/11**: Plutonio 1.3.0, schema 9, 9.829 componenti e 3 progetti, registro 2.826 → 2.826, installatore 1.2.1 in `rollback`.
- Scelta di Valerio (14:45 UTC): spegnere le 24 proposte di Plutonio e **disinstallare quelle che non servono al pacchetto Avanzato** (richiesta esplicita, fuori dal perimetro «nessuna rimozione» della 1.3.0). «Spegni i selezionati»: **23/24** (`plutonio-remotion-upgrade` senza riga d'installazione in Plutonio, quindi non spento). Disinstallati da «Installati» (Rimuovi con anteprima): **20** plugin. Restano installati e spenti `plutonio-canvas-design` (AVANZATO, design-web) e `plutonio-onetake` (scelta precedente di Valerio di tenerlo). `ecc@ecc` e `plutonio-remotion-upgrade` tolti da Valerio con `claude plugin uninstall … --scope user`.
- `r13 -Step after` **5/6**: 124.581 caratteri (−49%), 299 skill (−56%), 20 agenti (da 97), 10 comandi (da 109), 5 hook all'avvio; dati intatti (3.063 eventi). Il controllo «cambiato solo `enabledPlugins`» è rosso per un effetto atteso della disinstallazione: in `settings.json` sparisce anche `pluginConfigs["ecc@ecc"]` (lettura dei soli nomi delle voci cambiate, nessun valore letto).
- Restano rossi: descrizioni (limite prudente 8.000), 299 skill, 5 hook all'avvio. Le proposte rimaste sono `small-business@synced` e `skills-main@synced` (da spegnere da Valerio su claude.ai) e `marketing-skills@plutonio-local`.

## Da correggere (proposta per la versione successiva)

- Spegnere/disinstallare un plugin `plutonio-local` senza riga d'installazione (caso `plutonio-remotion-upgrade`).
- Disinstallare dall'app i plugin di altri marketplace (caso ECC: oggi «Altro in Claude Code» li elenca senza pulsante).
- `r13 -Step after`: accettare la scomparsa di `pluginConfigs` dei plugin disinstallati.
- Dopo «Rimuovi» la tabella «Installati» si riordina: il pulsante sotto il mouse cambia voce.
