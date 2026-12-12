# Plutonio 1.5.0 «Hook di Plutonio e registro degli hook» — prove

Blueprint: `specs/release-1.5-blueprint.md`, approvato da Valerio il 2026-12-12 19:41 UTC (D-61, scelte V-1 RTK sì e V-2 consigliata). Lavoro in cloud il **2026-12-12** sul ramo `claude/project-thread-kd3who`. Nessun `claude -p`, nessun uso dell'abbonamento.

## Riepilogo

| Prova | Comando | Esito (2026-12-12) |
|---|---|---|
| Prove Rust (escluso `plutonio-desktop`) | `cd app && cargo test --workspace --exclude plutonio-desktop` | **380/380** (prima: 358/358) |
| Prove dell'interfaccia | `cd app/ui && PLAYWRIGHT_PATH=… node e2e/run.mjs` | **60/60** (nuova T-89 scheda Hook) |
| Schemi JSON | `python3 execution/validation/validate_schemas.py` | **265/265** (nuovo `hooks-registry.schema.json`, campo `lanes.full.grilling`) |
| Testi dell'interfaccia | `python3 execution/scripts/check_ui_text.py` | 0 problemi |
| T-84 con Claude Code vero | `cargo test -p plutonio-ecosystem --test t84_hooks_plugin`, Claude Code 2.1.346 in un profilo separato | `validate --strict` ok; installato; `claude plugin details` mostra 6 hook, «harness-only», ~0 token; `claude --init-only` fa partire H1; aggiornamento 1.5.1→1.5.2 e rimozione ok |
| Misure sul PC (prima del codice) | `r15_windows.ps1 -Step measure` e `-Step session` (sì di Valerio) | 7/7 e 8/8: hook `.exe` 29 ms contro PowerShell 494 ms; campo `tool_input.skill`; filtri `if` con `//` e `~/` funzionano; 17 hook da 48 plugin all'avvio |

## Tappa per tappa

- **1.5.1** — D-61; FR-055…FR-058, NFR-21; T-83…T-92; `security-model.md` (sezione 1.5.0), `audit-rules.md` (C-02 come voce d'inventario), `CLAUDE.md`.
- **1.5.2 (T-83, T-85, T-86, T-88)** — crate `app/hook` (`plutonio-hook.exe`): sola dipendenza `serde_json`, niente rete né processi, mai `allow`, esce sempre con 0. H1 avvio (≤ 1.200 caratteri), H2 custode (file di Plutonio → `ask`; comandi «scarica ed esegui» o cancellazione della cartella dati → `deny`; cancellazioni ricorsive, riscritture della storia, nomi di file di Plutonio → `ask`), H3 memoria nella compattazione (≤ 600 caratteri, scade dopo 7 giorni), H4 registro d'uso (solo nomi), H5 indizio (≤ 300 caratteri, tace se il segnale non è netto o se si ripete). Registro in `hooks-log/AAAA-MM-GG.jsonl` (30 giorni). S-01: 29/29 casi pericolosi, falsi allarmi ≤ 2% su 200 comandi normali, mai `allow` su 1.000 ingressi a caso.
- **1.5.3 (T-84, T-87)** — `ecosystem/seed/hooks-registry.json` (H1–H5 con i 14 campi + `timeout_s`, `async`, `on_failure`) e schema; generatore `ecosystem/src/hooks.rs` (`hooks-context.json` dai dati di `routing.json`; plugin `plutonio-hooks` 1.5.N, solo manifesto e `hooks/hooks.json` senza BOM, forma exec `command` + `args`); percorso dedicato nell'installatore (`installer/src/hooks_plugin.rs`: controllo dei file, `validate --strict`, prova in un profilo separato, copia di `settings.json`, installazione o aggiornamento); passo nuovo in «Ripara»; disinstallazione insieme a Plutonio (`desktop/windows/hooks.nsh`, non durante gli aggiornamenti); `build_windows.ps1` compila e mette `plutonio-hook.exe` nell'installatore.
- **1.5.4 (T-89, T-90)** — inventario degli hook di terzi (`hooks::inventory`: evento, filtro, tipo, che cosa esegue come scritto, impronta; stati `plutonio`, `accettato`, `cambiato`, `da_decidere`, `spento`); «Accetta» vale solo per l'impronta vista; «Spegni» usa lo spegnimento della 1.3.0. Regole di permesso (`ecosystem/src/permissions.rs`): `deny` su `Read`/`Edit` di `~/.ssh/**` e `~/.aws/**`, `ask` su `Bash(git push *)` e `PowerShell(git push *)` (sintassi verificata il 2026-12-12 su code.claude.com/docs/en/permissions); si aggiungono solo quelle che mancano, dopo una copia; il ripristino rimette la copia identica oppure, se il file è cambiato dopo, toglie solo le regole di Plutonio; file illeggibile = non si tocca. «Ripara» le aggiunge. Scheda «Hook» nella Panoramica (`ui/src/screens/HooksCard.tsx`): «All'avvio: N hook, di cui M di Plutonio», interruttore e ultimo esito di H1–H5, hook degli altri plugin con «Accetta»/«Spegni», regole di permesso. IPC 175 comandi.
- **1.5.5 (T-91)** — `lanes.full.grilling` (`mattpocock-skills:grilling`, al più 5 domande, quando: più di 5 passi o su richiesta) nello schema, nel modello e nella validazione; il nucleo dell'orchestratore apre la skill nella sessione principale, una domanda per volta, «vai» salta; se la skill manca (anche con un altro prefisso), resta il ripiego di 3 domande. Nucleo entro 3.000 caratteri.
- **1.5.6** — versione 1.5.0; `r15_windows.ps1 -Step update|v2|rtk|after` (T-92).

## Scostamenti dal blueprint

- **Voci della base con hook:** restano «in attesa» come nella 1.1.0. L'accettazione per plugin della 1.5.0 vale per i plugin **già installati** (inventario); installare dalla base una voce con parti eseguibili richiederebbe di allargare l'installatore sicuro, che oggi le rifiuta (D-56). Nessuna voce dello Standard ne ha bisogno ora; se servirà, si propone a parte.
- **H2 sui file di Plutonio chiede conferma (`ask`), non nega:** il blueprint §8 (T-92) parlava di «nega»; il livello «medio» approvato (risposta 11) chiede conferma. Lo script controlla `ask` sul file della regola e `deny` sulla cancellazione della cartella dati.
- **RTK e V-2 sul PC con lo script** (`-Step rtk`, `-Step v2`), lanciato da Valerio, invece che da un pulsante dell'app: `rtk init -g` fa domande (telemetria, proxy) a cui si risponde a mano. L'hook di RTK compare nella scheda Hook come «settings.json personale» e si accetta lì.
- **Peso dei singoli hook** (millisecondi all'avvio) non nella scheda: si legge dalle misure `r15 -Step measure`; da aggiungere dopo la Misura se serve.

## Sul PC (NZXT, 2026-12-12 22:12–23:12 UTC)

- `build_windows.ps1` a 0a5b6df: verde (installatore 1.5.0, 14,6 MB; passo `hook` ok). Al primo giro la prova `p5_09_lifecycle_real_claude_code` (Claude Code vero in profilo separato) si è fermata senza uscita; fermata con Ctrl+C, al secondo giro tutte le prove sono passate (240 s). Da tenere d'occhio.
- `r15 -Step update` **16/16**: 1.5.0 installata, `plutonio-hook.exe` 1.5.0 risponde, schema 9, 9.848 componenti e 3 progetti conservati, Claude Code invariato; installatore 1.4.0 conservato in `.tmp\r15\rollback`.
- «Ripara» (premuto da me): `plutonio-hooks` 1.5.1 installato, regole di permesso aggiunte. Scheda Hook: 28 hook all'avvio, 11 di Plutonio, 5 plugin da decidere.
- `r15 -Step v2` 7/7: superpowers e gstack disinstallati, security-guidance e impeccable spenti.
- `r15 -Step rtk` 7/7: RTK 1.3.0 da winget, `rtk init -g` (hook `rtk hook claude` su PreToolUse Bash, `RTK.md` e riga `@RTK.md` nel `CLAUDE.md` personale), telemetria e lettura delegata rifiutate, proxy non offerto.
- Scheda Hook (da me, su scelta di Valerio): graphify **accettato**, RTK («settings.json personale») **accettato**; nulla più da decidere. Limite: l'elenco «Che cosa eseguono» non si apre dal controllo in sottofondo, quindi i comandi di graphify non sono stati letti prima di accettare.
- `r15 -Step after` (T-92) **19/20**: plutonio-hooks 1.5.1 valido e acceso, `hooks.json` senza BOM, H1 con `claude --init-only` in **2 ms**, custode `ask` sul file della regola e `deny` sulla cancellazione della cartella dati, silenzio su `git status`, regole di permesso presenti, V-2 applicata, RTK presente, nucleo dell'orchestratore 2.948 caratteri con `grilling`, dati integri. L'unico rosso era un falso allarme: `extraKnownMarketplaces` con gli **stessi 5 nomi in ordine diverso** (riscritto dopo `rtk init` e il riavvio di Claude Code). Lo script ora confronta ignorando l'ordine delle chiavi e stampa i nomi delle chiavi cambiate. **T-92 superata.**

## Passi sul PC (ordine usato)

1. `git pull`, `build_windows.ps1`, chiudere Plutonio, `r15_windows.ps1 -Step update`.
2. «Ripara» in Plutonio (lo premo io): genera e installa `plutonio-hooks`, aggiunge le regole di permesso.
3. `r15 -Step v2` (superpowers e gstack tolti, security-guidance e impeccable spenti) e `r15 -Step rtk`.
4. Chiudere e riaprire Claude Code; nella scheda Hook accettare RTK e decidere gli altri hook rimasti.
5. `r15 -Step after` (T-92).
