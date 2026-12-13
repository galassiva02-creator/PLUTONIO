# Plutonio 1.6.1 — Moduli `Sviluppo` e `Sicurezza`: prove

Blueprint `specs/release-1.6.1-blueprint.md`, approvato da Valerio il 2026-12-13 00:38 UTC (D-63, scelte V-1 e V-2 consigliate).

## Che cosa è stato fatto (in cloud, 2026-12-13)

- **Moduli `Sviluppo` e `Sicurezza`** in `app/ecosystem/seed/modules.json`: specialisti `sviluppatore-esperto` (Read, Glob, Grep, Edit, Write, Bash, PowerShell) e `revisore-sicurezza` (solo Read, Glob, Grep); kit `kit-sviluppo` (supabase-postgres-best-practices, find-bugs, claude-settings-audit) e `kit-sicurezza` (differential-review, sharp-edges, security-review). Il testo `security-review` porta la sua licenza propria (CC BY-SA 4.0, materiale OWASP) anche se il repository è Apache-2.0; `LICENSES.md` aggiunge «Condividi allo stesso modo» quando un testo è CC BY-SA.
- **Base:** `supabase/agent-skills` entra con `rollout` 1.6.1 nel modulo Sviluppo. Le voci dei moduli (blocco `module`) ora hanno l'azione `import`: «Prepara tutto» e «Ripara» prendono i loro testi nel catalogo in sola lettura, perché il kit li trovi; l'installazione resta bloccata.
- **Plugin altrui per progetto** (`installer/src/modules_plugin.rs`): `set_foreign_enabled` accende o spegne con `claude plugin enable|disable --scope local`, dalla cartella di un progetto registrato e con copia di `settings.local.json`, **solo** `impeccable` e `security-guidance` (elenco fisso uguale ai campi `per_project` del seed) e solo se già installati.
- **Connettore per progetto:** `set_connector_local` collega o scollega `playwright` con `claude mcp add|remove --scope local -- npx -y @playwright/mcp@0.0.87 --isolated` (su Windows `cmd /c npx …`), con copia di `.claude.json` intero prima (non letto). Comandi nuovi del modello `McpAddLocal` (programma solo `npx` o `cmd`) e `McpRemoveLocal`.
- **Comandi nuovi** (IPC 184): `install_module_foreign_status`, `install_module_foreign_toggle`, `install_module_connector`, `setup_modules_extra` (solo se il modulo è acceso in quel progetto; spegnere il modulo nel progetto spegne anche plugin altrui e connettore lì).
- **Scheda Moduli:** per ogni progetto dove un modulo è acceso, pulsanti «Accendi impeccable qui», «Accendi security-guidance qui», «Collega il browser qui».
- **Correzione della Panoramica:** le voci dei moduli non contano più nel pacchetto standard né tra gli interventi; «Ripara» le segna «Nei moduli» (saltate), non «non riuscito».
- **Tabella del settore `codice`:** righe per `plutonio-mod-sviluppo:sviluppatore-esperto` e `plutonio-mod-sicurezza:revisore-sicurezza`.
- Versione 1.6.1; script `execution/scripts/r161_windows.ps1 -Step update|after` (T-106).

## Prove eseguite (Linux, 2026-12-13)

| Prova | Esito |
|---|---|
| `cargo test --workspace --exclude plutonio-desktop --no-fail-fast` | 401/401 |
| T-102 kit di Sviluppo e Sicurezza (`ecosystem/tests/t102_kits.rs`), con `claude plugin validate --strict` vero | superata |
| T-103 e T-104 con Claude Code 2.1.346 vero in profilo separato (`ecosystem/tests/t103_per_project.rs`): plugin altrui acceso solo nel progetto, connettore solo in `projects[<progetto>]`, rifiuti per nomi non nominati, plugin non installati e cartelle non registrate, copie | superate |
| T-105 Panoramica (`ecosystem/tests/health.rs`): voci dei moduli fuori dal conto e dagli interventi; testi presi nel catalogo; Playwright non aggiunto per tutto Claude Code | superata |
| e2e (`ui/e2e/run.mjs`) | 61/61 |
| Schemi (`validate_schemas.py`) | 269/269 |
| `check_ui_text.py` | 0 problemi |

Nessuna prova ha usato l'abbonamento; il connettore del browser non è stato avviato (si guarda solo la configurazione).

## Sul PC (da fare, in quest'ordine)

1. `git pull` su `main` dopo l'unione, `build_windows.ps1`, Plutonio chiuso, `r161_windows.ps1 -Step update`.
2. «Ripara» (prende i testi dei moduli nel catalogo).
3. Nel progetto «Prova moduli» (`K:\Claude AI\prova-moduli`): accendere Sviluppo e Sicurezza; poi «Accendi impeccable qui», «Accendi security-guidance qui», «Collega il browser qui».
4. `r161_windows.ps1 -Step after` (T-106).

## Scostamenti

- Il blueprint non diceva come i testi dei moduli arrivano nel catalogo: fino alla 1.6.0 le voci dei moduli non si prendevano mai (azione `none`), quindi il kit poteva restare vuoto. Ora si prendono in sola lettura con «Prepara tutto» e «Ripara» (D-40: lettura della base), senza installarle.

## Sul PC, primo giro (2026-12-13 01:00–01:25 UTC)

- `build_windows.ps1`: app e installatore 1.6.1 ok; rossa solo la prova T-104 (chiave del progetto in `.claude.json` con barre in avanti su Windows) → prova corretta (8c3f891).
- `r161 -Step update` 14/14; «Ripara» premuto; Impeccable e browser accesi in «Prova moduli»; Sviluppo e Sicurezza accesi da Valerio.
- L'antivirus ha messo in quarantena un file del catalogo: `getsentry/skills` `skill-scanner/references/dangerous-code-patterns.md` (elenco di esempi in Markdown, mai eseguito, fuori dai kit). Falso positivo; resta in quarantena.
- `r161 -Step after`: 2 rossi.
  1. **kit-sicurezza senza differential-review e sharp-edges.** Le cartelle di Trail of Bits hanno anche `agents/openai.yaml` (scheda per Codex) e `assets/*.svg` (logo): il riconfezionatore rifiutava l'intera skill. Il blueprint li dava per «solo testo»: era sbagliato. Correzione: quei due tipi di file di sola presentazione si saltano e non si copiano (`modules::display_only`); ogni altro file non di testo resta rifiutato (prova `t102_scheda_codex_e_logo_ignorati`).
  2. **security-guidance «non installato».** Su NZXT è `security-guidance@plutonio-local` (installato da Plutonio, D-44): sia `foreign_installed` sia lo script escludevano quel marketplace. Corretti (2468951 e script).
- Prove in cloud dopo le correzioni: 402/402.

## Sul PC, secondo giro (2026-12-13 01:32–01:42 UTC) — T-106 superata

- PR 19 unita in main (a0344b4). `build_windows.ps1` tutto verde (prove comprese), `r161 -Step update` ok.
- «Accendi security-guidance qui» ora funziona (security-guidance@plutonio-local). Valerio ha riacceso Sicurezza in «Prova moduli» per rigenerare il kit (plugin `plutonio-mod-sicurezza` 1.6.2: la versione del plugin sale a ogni rigenerazione).
- `r161 -Step after` **29/29**: kit-sicurezza con differential-review, sharp-edges, security-review; Impeccable, security-guidance e browser accesi solo in `K:\Claude AI\prova-moduli`; nessuna voce dei moduli tra gli interventi; settings.json cambiato solo nelle chiavi ammesse; `--init-only` 2,5 s; dati integri (10.211 componenti, 4 progetti).
- **1.6.1 conclusa su NZXT.**
