# Risultati della Fase 4 — Builder conversazionale e Plugin Factory

Blueprint: `specs/phase-4-blueprint.md` (approvato, D-21). Ogni tappa riporta che cosa è stato provato, dove, con quale esito e che cosa resta da provare.

## Tappa 4.0 — fonti, prove preliminari, schemi, migrazione

### Fonti rilette (7 dicembre 2026)

Pagine ufficiali di Claude Code su manifest dei plugin, skill, subagent, modalità non interattiva e riga di comando. Fatti e regole che ne derivano in `architecture/generation-rules.md`. Differenze rispetto a quanto annotato nelle fasi precedenti:

- `claude plugin validate --strict` trasforma gli avvisi in errori: lo si usa per i pacchetti generati (G-13). Mancare `version`, `description` o `author` è un avviso.
- Nomi di plugin riservati (`claude-…`, `anthropic-…` e simili): errore di `validate` (G-01).
- Le skill possono eseguire comandi al caricamento con `` !`…` `` e ` ```! `: vietati nei testi generati (G-05).
- Negli agent dei plugin `hooks`, `mcpServers`, `permissionMode` e `initialPrompt` sono ignorati.

### Prova in cloud: gli hook dell'utente partono con `claude -p`? (P4-00a)

**Dove:** cloud, Claude Code 2.1.337, profilo separato (`CLAUDE_CONFIG_DIR` in una cartella temporanea), ambiente vuoto, `ANTHROPIC_BASE_URL` verso un indirizzo locale chiuso, nessun accesso: nessuna richiesta al modello è partita (`duration_api_ms` 0, risultato «Not logged in»).
**Come:** nel `settings.json` del profilo due hook dell'utente (`SessionStart`, `UserPromptSubmit`) che scrivono un file; `claude -p` lanciato in una cartella vuota con gli argomenti del blueprint §2 (`--tools ""`, `--disallowedTools "mcp__*"`, `--permission-mode dontAsk`, `--strict-mcp-config`, `--disable-slash-commands`, `--system-prompt-file`, `--no-session-persistence`, `--output-format json`, `--model sonnet`).

| Variante | Hook partiti |
|---|---|
| argomenti del blueprint | **sì**: `SessionStart` e `UserPromptSubmit` |
| + `--setting-sources ""` | no |
| + `--setting-sources project` | no |
| + `--restricted` | no |

**Esito:** con i soli argomenti del blueprint gli hook dell'utente partono. Con `--setting-sources ""` non partono. Il lanciatore userà quindi anche `--setting-sources ""` (aggiunto ad ADR-011). La cartella di lavoro e la cartella `HOME` sono rimaste vuote.
**Resta da provare sul PC, con l'abbonamento:** che con `--setting-sources ""` l'accesso dell'abbonamento funzioni ancora, e che `--json-schema` accetti gli schemi del Builder.

### Schemi e migrazione

- Cinque schemi nuovi in `architecture/schemas/`: `builder-question`, `build-spec`, `build-plan`, `generated-file-set`, `model-call`, con 8 esempi validi e 13 non validi. `python3 execution/validation/validate_schemas.py`: **104/104**.
- Migrazione `0004_builder.sql`: tabelle `builder_session`, `builder_turn`, `build_spec`, `build_plan`, `generated_package`, `model_call`, `builder_setting`; specifiche e piani immutabili; un pacchetto non verificato non entra nel catalogo; massimo 5 domande per sessione.
- `cd app && cargo test`: **124/124** (121 precedenti + 3 nuove in `core/tests/builder_store.rs`, fra cui il passaggio dallo schema 3 allo schema 4 con i dati conservati).

### Ancora da fare nella tappa 4.0

- Prova sul PC con Claude Code e l'abbonamento di Valerio (serve il suo sì scritto): versione installata, `claude auth status`, `claude -p` con gli argomenti di ADR-011 e `--setting-sources ""`, `--json-schema` con gli schemi del Builder, standard input e UTF-8 su Windows; registrazione di alcune risposte vere da usare nelle prove in cloud.
