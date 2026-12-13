# Prove della 1.6.2 — Modulo `Marketing e SEO`

Blueprint `specs/release-1.6.2-blueprint.md` (approvato il 2026-12-13 01:57 UTC, D-64, V-1 e V-2 consigliate).

## In cloud (2026-12-13, Linux, Claude Code 2.1.346)

- `cargo test --workspace --exclude plutonio-desktop --no-fail-fast`: **407/407**. Nuove: `t107_marketing` (T-107 kit con `validate --strict` vero; T-108 programma non nominato e JSON fuori da `evals/` rifiutati; T-109 seed, installatore e base nominano lo stesso Instagram Agent al commit `d03c56b`, blocco `module`; T-109 con Claude Code vero in profilo separato: spento per tutto Claude Code, acceso solo nel progetto; T-110 avviso dei doppioni).
- e2e **61/61** (T-98 ora controlla anche il peso di Marketing e SEO; il modulo «in arrivo» è Video e Audio, 1.6.3).
- Schemi **269/269**; `check_ui_text.py` 0 problemi; `r162_windows.ps1` senza errori di sintassi (pwsh).

## Che cosa è cambiato

- Seed: modulo `marketing-seo` (plugin `plutonio-mod-marketing-seo`, specialista `marketing-seo`, kit `kit-marketing` con sei guide), `per_project` Instagram Agent con `install: true`, `doubles: ["marketing"]`.
- Riconfezionatore: `evals/*.json` saltati; campo `drop` per togliere un programma nominato (oggi `ai-seo/scripts/check-ai-crawlers.mjs`) con una nota nel testo.
- Installatore: `FOREIGN_INSTALLABLE` (Instagram Agent, commit fissato): l'unica eccezione alla regola D-56 sui programmi e al blocco `module`, solo se approvato da Valerio; la scheda Moduli lo installa la prima volta che lo si accende in un progetto e lo spegne subito per tutto Claude Code.
- Base: Marketing Skills e Instagram Agent con `rollout` 1.6.2 (Ripara li importa nel catalogo, non li installa).
- Strumenti dello specialista: WebFetch e WebSearch ammessi (sola lettura), come nel blueprint approvato.

## Sul PC (da fare, in quest'ordine)

1. `git pull`, `build_windows.ps1`, Plutonio chiuso, `r162_windows.ps1 -Step update`.
2. «Ripara» (importa le guide e Instagram Agent nel catalogo).
3. Nel progetto «Prova moduli»: accendere `Marketing e SEO` (menu a tendina, Valerio), poi «Accendi instagram-agent qui».
4. `r162_windows.ps1 -Step after` (T-111).
5. Facoltativo, quando vuoi: spegnere su claude.ai il plugin `marketing` (V-2).

## Sul PC (NZXT, 13 dicembre 2026)

- Build verde (commit 4980371), installatore 1.6.2. Il primo lancio di `r162 -Step update` è fallito: lo script aveva due BOM all'inizio e PowerShell 5.1 non lo leggeva; corretto (32ba1ad), poi update 14/14.
- «Ripara» premuto; Valerio ha acceso «Marketing e SEO» in «Prova moduli»; «Accendi instagram-agent qui» premuto da Claude.
- `r162 -Step after` 1° giro: 15/18. Scostamenti:
  1. **Instagram Agent era già installato** (`instagram-agent@plutonio-local` 1.0.0, dalla base della 1.0) e **acceso per tutto Claude Code**: Plutonio non lo ha reinstallato (giusto) ma non lo ha spento in ambito utente. Spento a mano dalla scheda Installati (Disattiva). Corretto: `set_extra` lo spegne in ambito utente se è acceso e il modulo lo vuole per progetto (test `t109_gia_installato_acceso_si_spegne_per_tutti`).
  2. **Guida ai-seo senza la nota**: Ripara ha importato marketingskills a un commit più recente (b985a4d), in cui la guida non cita più `scripts/check-ai-crawlers.mjs`; la nota non serve. Il controllo di r162 ora la chiede solo se la guida cita il programma.
  3. Trovato anche `marketing-skills@plutonio-local` 2.14.47 (tutto marketingskills, 52 skill) installato dalla 1.0 e acceso per tutto Claude Code: doppione del kit; spegnerlo è una scelta di Valerio (D-59).
- Dopo lo spegnimento per tutti, 2° giro 17/18: Instagram Agent risultava spento anche nel progetto. Claude Code lo vedeva già acceso in ambito utente e non aveva segnato l'accensione locale; spento e riacceso dai Moduli, si è sistemato. La correzione di `set_extra` spegne prima l'ambito utente e poi accende nel progetto. Valerio ha scelto di spegnere `marketing-skills@plutonio-local` per tutti (scheda, 02:37 UTC), fatto da Installati.
- **`r162 -Step after` 3° giro: 18/18 (T-111 superata, 02:40 UTC).**
