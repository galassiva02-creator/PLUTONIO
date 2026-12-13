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
