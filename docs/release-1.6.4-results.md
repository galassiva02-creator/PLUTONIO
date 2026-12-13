# Prove della 1.6.4 — Modulo `Ricerca e Dati`

Blueprint `specs/release-1.6.4-blueprint.md` (approvato il 2026-12-13 14:42 UTC, D-66, V-1 e V-2 consigliate).

## In cloud (2026-12-13, Linux, Claude Code 2.1.346)

- `cargo test --workspace --exclude plutonio-desktop --no-fail-fast`: **417/417**. Nuove in `t117_ricerca`: T-117 modulo con il solo specialista (`validate --strict` vero), T-118 comando `claude mcp add --transport http --scope local` (solo https, niente credenziali) e connettori `exa` e `firecrawl` scritti solo nel progetto con l'indirizzo fissato, senza intestazioni, assenti fuori e in ambito utente, tolti allo spegnimento (Claude Code vero in profilo separato, nessuna chiamata ai servizi), T-120 voci della base mai con «Ripara», Crawl4AI senza pulsante.
- e2e **61/61** (T-98: peso di Ricerca e Dati, riga «Connettori solo nel progetto» con Exa e Firecrawl; il modulo «in arrivo» ora è Automazioni).
- Schemi **269/269**; `check_ui_text.py` 0 problemi; `r164_windows.ps1` senza errori di sintassi (pwsh).

## Che cosa è cambiato

- Seed: modulo `ricerca-dati` (plugin `plutonio-mod-ricerca-dati`, specialista `ricerca` con Read, Glob, Grep, Write, WebFetch, WebSearch, nessun kit), connettori `exa` e `firecrawl`, riga nella tabella del settore `codice`.
- Comando nuovo `McpAddHttpLocal` (`claude mcp add --transport http --scope local <nome> <indirizzo>`).
- Installatore: `MODULE_REMOTE_CONNECTORS` con i due soli indirizzi (`https://mcp.exa.ai/mcp`, `https://mcp.firecrawl.dev/v2/mcp`); `set_connector_local` collega connettori a comando (Playwright) o remoti, sempre con copia di `.claude.json` prima.
- Base: Exa e Firecrawl con `rollout` 1.6.4, commit verificati il 2026-12-13 (`bbe98d3`, `f344209`); Crawl4AI resta solo scheda.
- Interfaccia: nella scheda del modulo, riga «Connettori solo nel progetto».

## Sul PC (da fare, in quest'ordine)

1. `git pull`, `build_windows.ps1`, Plutonio chiuso, `r164_windows.ps1 -Step update`.
2. «Ripara».
3. Nel progetto «Prova moduli»: accendere `Ricerca e Dati` (menu a tendina, Valerio), poi «Accendi exa qui» e «Accendi firecrawl qui».
4. `r164_windows.ps1 -Step after` (T-121).

## Sul PC NZXT (2026-12-13)

- PR 23 unita in main (`e56444f`, sì di Valerio sulla scheda). `build_windows.ps1` verde; `r164 -Step update` **14/14** (Plutonio 1.6.4, schema 9, 10.211 componenti e 4 progetti conservati, registro intatto, Claude Code invariato).
- «Ripara» premuto da Claude (computer use) dopo il controllo rapido.
- `Ricerca e Dati` acceso da Valerio in «Prova moduli» (menu a tendina); Exa e Firecrawl collegati da Claude con i pulsanti del modulo.
- `r164 -Step after` **17/18** (T-121): modulo valido con il solo specialista senza comandi, acceso solo nella cartella di prova; Exa e Firecrawl solo nel progetto di prova, mai per tutto Claude Code né in altri progetti; Graphify invariato; `settings.json` cambiato solo nelle chiavi ammesse; `--init-only` 2,6 s; dati integri.

### Scostamenti

1. **Rosso del controllo «nessuna voce dei moduli tra gli interventi della Panoramica»: HyperFrames e FFmpeg Skill.** Non viene dalla 1.6.4: dalla 1.6.3 i due plugin sono installati, spenti per tutti e accesi solo nel progetto. Per le voci già installate il piano non mette il blocco `module`, e la Panoramica le contava fra i componenti standard «da completare» (installate ma non «pronte»). Nella 1.6.3 il controllo era passato perché la Panoramica mostrava ancora il controllo rapido di prima. Corretto in `ecosystem/src/health.rs`: le voci Avanzate con `rollout` ≥ 1.6.0 non contano mai nel Pacchetto standard. «Ripara» non le toccava già (in riparazione fa solo connettori e testi del catalogo). La correzione arriva sul PC con la prossima versione; T-121 si considera superata con questo scostamento scritto.
2. **Scritta dei pulsanti dei connettori.** Per Exa e Firecrawl i pulsanti dicevano «Collega il browser qui» (testo fisso della 1.6.1), pur collegando il connettore giusto. Corretto in `ModulesCard.tsx`: «Collega Exa qui», «Collega Firecrawl qui»; per Playwright resta «Collega il browser qui».
