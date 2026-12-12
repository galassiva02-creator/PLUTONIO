# Plutonio 1.4.0 «Nuovo plugin `plutonio`» — prove

Blueprint: `specs/release-1.4-blueprint.md`, approvato da Valerio il 2026-12-12 16:08 UTC (D-60, scelte V-1…V-4 consigliate). Lavoro in cloud il **2026-12-12** sul ramo `claude/project-thread-kd3who`. Nessun `claude -p`, nessun uso dell'abbonamento.

## Riepilogo

| Prova | Comando | Esito (2026-12-12) |
|---|---|---|
| Prove Rust (escluso `plutonio-desktop`) | `cd app && cargo test --workspace --exclude plutonio-desktop --no-fail-fast` | **356/356** alla tappa 1.4.4 (354/354 alla 1.4.2; prima: 350/350) |
| Schemi JSON | `python3 execution/validation/validate_schemas.py` | **262/262** |
| T-79 con Claude Code vero | `cargo test -p plutonio-ecosystem --test t79_real_claude`, Claude Code 2.1.346 in un profilo separato | ok: `validate --strict` passa; installato e acceso; 1 skill, 6 agenti, 0 hook, 0 connettori; costo fisso stimato da Claude Code **~298 token** a sessione (orchestratore ~50, ogni agente ~40) |
| Anteprima dei testi generati | `cd app && cargo run -p plutonio-ecosystem --example bridge_preview -- <cartella>` | nucleo 2.653 caratteri, tabelle 346–1.573, agenti 944–1.246, regola 909 |

## Tappa per tappa

- **1.4.1** — D-60 in `memory/decisions.md`; FR-051…FR-054, NFR-20; casi T-76…T-82; regola G-14 in `architecture/generation-rules.md`.
- **1.4.2 (T-76, T-77, T-78)** — `app/ecosystem/src/bridge.rs`, generatore nuovo:
  - `skills/orchestratore/SKILL.md`: nucleo dalle bozze di `06-architettura-orchestratore.md` §7.1 (regole fisse con le 4 condizioni d'arresto, classifica, corsia rapida Q1–Q6 con la regola del dubbio, lavoro completo in 6 passi, quando non serve nulla, se manca qualcosa). Sotto i 3.000 caratteri anche con tutte le voci della base pronte.
  - `skills/orchestratore/references/<settore>.md` da `routing.json` (`routing::current`, stessa tabella che la 1.2.0 scrive nei dati): specialisti del settore, prove minime, righe con i soli componenti pronti; oltre i 2.500 caratteri le righe in più si tolgono e lo si dice. `references/generale.md`: sempre attivi, connettori, programmi.
  - Sei agenti (`pianificatore`, `revisore` al posto di `controllore`, `sviluppatore`, `frontend`, `ricercatore`, `debugger`), tutti `model: inherit`, nessuno con `Skill`; `skills:` scritto solo per le skill che Claude può aprire su questo computer (plugin accesi e skill personali, escluse quelle solo a comando), accettando la stessa skill con un altro prefisso; quelle che mancano finiscono nell'elenco `missing` (anche in `bridge/state.json`) per la Panoramica.
  - Regola `rules/plutonio.md` corta (909 caratteri) con le 4 condizioni d'arresto.
  - Nessun nome proprio nei testi generati (anche la riga di Graphify nella tabella: «proponi di crearla»).
  - Versione del plugin `1.4.N`, cresce solo quando cambia il contenuto; la cartella si riscrive da zero, quindi `controllore.md` sparisce.
  - `routing-template.json` e `routing.schema.json`: specialisti dei settori (codice → sviluppatore, debugger; design e siti → frontend) e i sei agenti ammessi.
  - Prove: T-76, T-77, T-78 in `bridge.rs`; `ecosystem/tests/bridge14.rs` (versione e riscrittura su database vero, regole di Ponytail solo con licenza MIT). T-66 aggiornata per la sola frase senza nome proprio.

- **1.4.3 (T-79)** — percorso dedicato: `generate` salva l'impronta di ogni file scritto; `bridge::self_check` accetta il plugin importato solo se i file sono **esattamente** quelli (stessi percorsi, stesse impronte), tutti fra i percorsi ammessi (manifesto, nucleo, `references/*.md`, `agents/*.md`) e il manifesto ha solo `name`, `version`, `description`, `author`. Un file cambiato o aggiunto dopo la generazione (per esempio un hook) ferma l'installazione. Il controllo sta prima dell'approvazione automatica nel passo del ponte. Prove: `ecosystem/tests/bridge14.rs` (`self_check_accepts_only_the_generated_files`) e `ecosystem/tests/t79_real_claude.rs`.

- **1.4.4** — Standard completato e Panoramica:
  - `web-design-guidelines`: nella scheda `vercel-labs/agent-skills` è nominata la sola skill `skills/web-design-guidelines` (percorso letto nel catalogo della prova `r12 -Step pin` del 2026-12-12 sul PC); le altre 8 skill e gli script del repository restano fuori (D-54).
  - Context7: campo `connector` nella base (remoto `https://mcp.context7.com/mcp`, senza chiave; fonti: README di upstash/context7 e context7.com/docs/resources/all-clients, lette il 2026-12-12). A Upstash vanno solo il nome della libreria e la domanda (parametri dei due strumenti `resolve-library-id` e `query-docs`). Gli agenti `sviluppatore`, `frontend` e `ricercatore` ricevono `mcp__context7__resolve-library-id, mcp__context7__query-docs` solo quando il connettore è registrato.
  - «Prepara tutto» e «Ripara» rigenerano di nuovo `routing.json`, la regola e il plugin `plutonio` (fine del limite D-55). «Ripara» importa e installa, oltre ai connettori, le sole voci della base che entrano con questa versione (`rollout` = 1.4.0: `web-design-guidelines`, Context7), così lo Standard si completa con un solo avvio.
  - Panoramica, area Orchestratore: due prove, «nell'app» (la prova pratica di prima) e il controllo «in Claude Code» (plugin installato alla versione dell'ultima generazione 1.4, cartella completa: nucleo entro 3.000 caratteri, tabelle, sei agenti), senza avviare Claude. Regola mancante, plugin spento o vecchio: «Ripara» li sistema da sola. Skill che mancano agli agenti: segnalate.
  - Prove: `ecosystem/tests/prepare_all.rs` e `health.rs` aggiornate al ponte di nuovo attivo; nuova verifica degli strumenti di Context7 in T-78.

- **1.4.5 (T-80)** — correzioni nate dal PC il 2026-12-12:
  - Plugin `@plutonio-local` senza installazione in Plutonio («orfani», caso `remotion-upgrade`): «Spegni»/«Riaccendi» passano dai comandi diretti `claude plugin disable|enable` (`toggle::check_in`); il riquadro «Altro in Claude Code» li elenca, quindi «Togli da Claude Code» li toglie con il sì. Il plugin `plutonio` mai.
  - Plugin di altri elenchi con ambito non dichiarato (caso ECC): se la cartella del plugin sta dentro il profilo di Claude Code l'ambito è `user`, e il pulsante «Togli da Claude Code» compare.
  - Tabella «Installati» stabile: l'ordine resta quello del primo caricamento e una riga rimossa resta al suo posto, in grigio con «Tolto» e senza pulsanti, finché non si cambia schermata.
  - Prove: `installer/tests/t80_fixes.rs` (2/2), T-72 invariata, e2e P5-14 con la riga «Tolto».

- **1.4.6** — versione 1.4.0 in tutti i pacchetti; prova e2e della data di arrivo spostata su una voce della 1.6.0 (`shadcn-ui/ui`). Prove: `cargo test --workspace --exclude plutonio-desktop` 358/358, e2e 59/59, schemi 262/262, testi 0 problemi. Script `execution/scripts/r14_windows.ps1` (`-Step update`, `-Step after` = T-82), controllato con il parser di PowerShell 7 (0 errori); va provato sul PC.

- **1.4.7 (sul PC, 2026-12-12)** — `r14 -Step update` 11/11; «Ripara»: orchestratore «funziona» (prova nell'app e controllo in Claude Code), Standard 49/59, Context7 e web-design-guidelines installati. `r14 -Step after`: 15/16, unico rosso un difetto dello script (PowerShell 5.1 passa l'array di `claude plugin list --json` come un solo oggetto), corretto. Dall'elenco letto a mano: `plutonio@plutonio-local` 1.4.10 acceso; `ponytail@plutonio-local` 5.3.3 installato e acceso (da spegnere, V-2).
- **T-82 superata (sul PC, 2026-12-12 18:40 UTC, commit ac1e437)** — `r14 -Step after` 17/17 dopo la correzione: `plutonio` 1.4.10 acceso e valido, nucleo 2.675 caratteri, 5 tabelle, 6 agenti, regola 921 caratteri, regole di Ponytail negli agenti, `ponytail` spento con «Disattiva» in Installati (5/5 controlli), Context7 registrato, `settings.json` cambiato solo per ponytail e web-design-guidelines, dati integri. Contatore: 123.368 caratteri, 294 skill (ancora «rosso»: lo snellimento vero arriva con gli hook della 1.5.0 e i moduli). Resta T-81 (prova guidata, abbonamento).
- **T-81 superata (sul PC, 2026-12-12 18:45–18:50 UTC, Claude Code dell'app desktop, Opus 5.5, cartella vuota `K:\Claude AI\prova-orchestratore`)** — 1) domanda generale: risposta diretta senza orchestratore né «Usati» (come dice la regola); 2) pagina con contatore: `plutonio:orchestratore` aperto da solo, «Corsia rapida: un file, un settore (design-siti)», prova nel browser, «Usati: …»; un secondo giro sui colori è partito da un controllo di design di un altro plugin (hook non di Plutonio, da guardare nella 1.5.0); 3) documento: orchestratore aperto da solo, corsia rapida, «Usati: …». Limite: nessuna richiesta ha preso la strada lunga (Full Workflow), quindi pianificatore, specialisti e revisore non sono stati visti al lavoro: da misurare con lavori veri (Misura, dopo la 1.7.0).

## Scostamenti dal blueprint

- **Ponytail (V-2):** le regole si prendono dalla cartella del plugin `ponytail` già installato (anche spento), insieme al file `LICENSE` del repository, che si copia intero negli agenti come chiede la licenza MIT. Se manca la skill o la licenza MIT, gli agenti si scrivono senza le regole. Dal cloud il repository non è leggibile, quindi il testo vero si vede solo sul PC.
- **Context7:** nomi degli strumenti presi dal README del 2026-12-12; se sul PC Claude Code li registra con nomi diversi, T-82 lo mostra.
- **Ponytail spento (V-2):** si fa sul PC dopo l'aggiornamento, con «Spegni» nella Panoramica.
- **Percorso dedicato:** il controllo d'impronte si **aggiunge** alla verifica normale invece di sostituirla, perché l'approvazione si registra su un esito di verifica. Oggi la verifica normale non trova nulla da bloccare nel plugin (solo Markdown); quando il plugin avrà hook propri (1.5.0) si deciderà se la verifica dei terzi va saltata per lui.
