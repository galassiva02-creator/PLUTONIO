# Contratto degli adapter e adapter Claude Code — PLUTONIO

**Versione:** 0.1 · **Data:** 7 dicembre 2026 · **Stato:** proposta di discovery, da approvare.
**Fonte:** master v0.3 §4.4, §21.1, §22; documentazione ufficiale Claude Code (`code.claude.com/docs/en/plugins` e sottopagine `install`, `loading`, `components`, `security`), letta il 7 dicembre 2026; ispezione in sola lettura di `anthropics/claude-plugins-official` al commit `669039194fe2`.

> **Avvertenza di validità.** Il sistema dei plugin di Claude Code cambia spesso: la documentazione cita requisiti di versione molto recenti (per esempio v2.1.275, v2.1.292, v2.1.324). Tutto ciò che segue vale per la documentazione letta oggi. L'adapter deve rilevare la versione installata e dichiarare `unsupported` ciò che quella versione non offre. **Aggiornamento del 7 dicembre 2026:** il ciclo completo (validazione, marketplace locale, installazione, elenco, disattivazione, aggiornamento, disinstallazione) è stato eseguito con successo su Linux con Claude Code 2.1.337 in un profilo isolato: vedi `docs/prototype-results.md` §4 e `prototype/adapter_probe/`. Resta da ripetere su Windows.

## 1. Contratto generico

Ogni adapter dichiara le proprie capacità e implementa queste operazioni. Ognuna restituisce un risultato strutturato; nessuna "finge" un successo.

| Operazione | Modifica qualcosa? | Scopo |
|---|---|---|
| `describe()` | No | Host, versione dell'adapter, tipi di componente gestiti, stato di ogni operazione (`supported`, `experimental`, `unsupported`) |
| `detect_runtime()` | No | Presenza, versione ed eseguibile dell'host |
| `inspect_environment(scope)` | No | Percorsi di configurazione e impostazioni rilevanti, solo negli ambiti autorizzati |
| `list_installed_components()` | No | Inventario di ciò che l'host ha installato, con provenienza quando rilevabile |
| `validate_component(dir)` | No | Validazione nel formato dell'host |
| `plan_install(package, scope)` | No | Piano con operazioni, anteprima, approvazioni richieste, hash |
| `stage_install(plan)` | Solo nell'area di staging | Preparazione dei file |
| `apply_install(plan, approval)` | **Sì** | Applicazione del piano approvato |
| `health_check(installation)` | No | Verifica che l'host riconosca il componente |
| `plan_update()` / `apply_update()` | No / **Sì** | Confronto tra versioni e aggiornamento |
| `plan_disable()` / `apply_disable()` / `apply_enable()` | No / **Sì** | Disattivazione e riattivazione senza rimuovere |
| `plan_remove()` / `apply_remove()` | No / **Sì** | Rimozione dei soli file posseduti da Plutonio |
| `rollback(installation)` | **Sì** | Ripristino dal backup |

### Forma del risultato

```json
{
  "operation": "plan_install",
  "status": "ok | unsupported | not_verified | failed",
  "adapter": {"host": "claude-code", "adapter_version": "0.1.0", "runtime_version": "…"},
  "data": {},
  "evidence": [{"kind": "command_output | file_hash | file_listing", "ref": "…"}],
  "errors": [{"code": "RUNTIME_NOT_FOUND", "message": "…", "recoverable": true}],
  "log_ref": "…",
  "started_at": "…", "finished_at": "…"
}
```

- `not_verified` è uno stato a sé: l'operazione non ha potuto controllare l'esito (per esempio manca il comando di validazione). Non equivale a `ok`.
- I log sono mascherati prima di essere salvati.

### Errori tipizzati (elenco iniziale)

`RUNTIME_NOT_FOUND`, `RUNTIME_VERSION_UNSUPPORTED`, `CONSENT_MISSING`, `PATH_NOT_AUTHORIZED`, `VALIDATION_FAILED`, `COMPONENT_NOT_APPROVED`, `PLAN_HASH_MISMATCH`, `BACKUP_FAILED`, `APPLY_FAILED`, `HEALTH_CHECK_FAILED`, `OWNED_FILE_MODIFIED`, `ROLLBACK_INCOMPLETE`, `BLOCKED_BY_MANAGED_POLICY`, `UNSUPPORTED_COMPONENT_TYPE`.

### Regole valide per ogni adapter

1. Le operazioni che modificano richiedono un'`Approval` il cui hash coincide con quello del piano.
2. Nessuna scrittura fuori dai percorsi elencati nel piano.
3. Backup verificato prima di `apply_*`.
4. Ogni operazione scrive nell'audit log.
5. Preferire sempre il meccanismo ufficiale dell'host alla scrittura diretta di file.

## 2. Che cosa è un plugin Claude Code (fatti verificati)

- Un plugin è una cartella di componenti, di norma con manifest in `.claude-plugin/plugin.json`. Nel manifest è obbligatorio solo `name`; `version` e `description` sono facoltativi. Claude Code carica un plugin anche senza manifest.
- Componenti e percorsi predefiniti:

| Componente | Percorso predefinito | Chiave nel manifest | Esegue codice? |
|---|---|---|---|
| Skill | `skills/<nome>/SKILL.md` | `skills` (aggiunge) | No (istruzioni) |
| Command (formato precedente, sostituito dalle skill) | `commands/<file>.md` | `commands` (sostituisce) | No |
| Agent | `agents/<file>.md` | `agents` (sostituisce) | No |
| Hook | `hooks/hooks.json` | `hooks` (si sommano) | **Sì** |
| Server MCP | `.mcp.json` | `mcpServers` | **Sì** (processo locale) o remoto |
| Server LSP | `.lsp.json` | `lspServers` | **Sì** |
| Monitor | `monitors/monitors.json` | `experimental.monitors` | **Sì**, in background, fuori sandbox |
| Eseguibili | `bin/` | — | **Sì**, aggiunti al `PATH` |
| Stili di output | `output-styles/<nome>.md` | `outputStyles` | No |
| Temi | `themes/<slug>.json` | `experimental.themes` | No |
| Workflow | `workflows/*.js` | — | Script di orchestrazione |
| Modulo di hook ("mod") | elencato in `hooks/hooks.json` sotto `modules` | — | **Sì**, JavaScript dentro Claude Code |

- Variabili disponibili: `${CLAUDE_PLUGIN_ROOT}` (cartella della versione installata, cambia a ogni aggiornamento), `${CLAUDE_PLUGIN_DATA}` (dati persistenti), `${CLAUDE_PROJECT_DIR}`.
- Un `CLAUDE.md` nella radice di un plugin **non** viene caricato: le istruzioni vanno scritte come skill.
- Nomi: skill `/<plugin>:<skill>`; agent `<plugin>:<nome>`; strumenti MCP `mcp__plugin_<plugin>_<server>__<tool>`.
- Skill, agent, hook e MCP funzionano anche da soli, senza plugin. Una skill in `~/.claude/skills/` è disponibile in tutti i progetti; una in `.claude/skills/` nel progetto.

## 3. Come Claude Code installa e carica (fatti verificati)

- **Ambiti:** `user` (`enabledPlugins` in `~/.claude/settings.json`), `project` (`.claude/settings.json`, condiviso), `local` (`.claude/settings.local.json`). Precedenza: local su project su user; le impostazioni gestite dall'organizzazione prevalgono su tutto.
- **Marketplace:** cartella o repository con `.claude-plugin/marketplace.json`. Può essere una **cartella locale**. I plugin elencati con percorso relativo in un marketplace locale sono caricati **sul posto**, senza copia in cache.
- **Registri interni** in `~/.claude/plugins/`: `installed_plugins.json`, `known_marketplaces.json`, `cache/<marketplace>/<plugin>/<versione>/`, `data/<id>/`. Sono file di Claude Code.
- **Comandi da terminale** (non interattivi):
  - `claude plugin marketplace add <sorgente>` · `list` · `update <nome>` · `remove <nome>`
  - `claude plugin install <plugin>@<marketplace> [--scope user|project|local]`
  - `claude plugin enable | disable | uninstall <plugin>@<marketplace> [--scope …]`
  - `claude plugin update <plugin>@<marketplace>`
  - `claude plugin list [--json]` · `claude plugin details <nome>`
  - `claude plugin validate .`
  - `claude --plugin-dir <cartella>` per caricare un plugin in una sola sessione, senza installarlo
- **Attivazione:** i plugin installati da terminale si caricano al successivo avvio di Claude Code o con `/reload-plugins` nella sessione aperta.
- **Rimuovere un marketplace disinstalla tutti i plugin installati da esso.**
- **Versione:** se il manifest fissa `version`, gli utenti restano su quella copia finché la stringa non cambia.
- **Disinstallazione:** i file in cache restano 14 giorni; i dati persistenti sono cancellati salvo `--keep-data`.

## 4. Strategia dell'adapter Claude Code

**Principio: Plutonio non scrive nei registri interni di Claude Code.** Usa un proprio marketplace locale e i comandi ufficiali.

```
Plutonio (cartella dati propria)
└── marketplace/
    ├── .claude-plugin/marketplace.json      ← generato dal modello canonico
    └── plugins/
        └── <pacchetto>/                     ← generato dall'adapter
            ├── .claude-plugin/plugin.json
            └── skills/ agents/ commands/ …
```

| Operazione | Come viene realizzata | Stato previsto |
|---|---|---|
| `detect_runtime` | Ricerca dell'eseguibile `claude` e lettura della versione | supported (da provare su Windows) |
| `inspect_environment` | Lettura di `~/.claude/settings.json`, `.claude/settings.json`, `.claude/settings.local.json`; i registri interni solo in lettura, per diagnosi | supported |
| `list_installed_components` | `claude plugin list --json`; più l'elenco delle cartelle in `~/.claude/skills/` e `.claude/skills/` | supported; provenienza `unknown` per ciò che non è stato installato da Plutonio |
| `validate_component` | Validazione con gli schemi di Plutonio, poi `claude plugin validate .` | supported; `not_verified` se il comando non è disponibile. Nota: la documentazione dice che un `.lsp.json` non valido supera comunque `validate` |
| `plan_install` | Calcolo dei file da generare nel marketplace di Plutonio e dei comandi da eseguire; anteprima delle righe che Claude Code aggiungerà a `enabledPlugins` | supported |
| `stage_install` | Generazione del plugin in una cartella di staging di Plutonio; validazione; opzionalmente prova con `--plugin-dir` | supported |
| `apply_install` | Copia nel marketplace di Plutonio; `claude plugin marketplace add <percorso>` (una sola volta); `claude plugin install <nome>@plutonio --scope <ambito>` | supported |
| `health_check` | `claude plugin list --json` (presenza, versione, stato) e `claude plugin details <nome>` (inventario dei componenti confrontato con l'atteso) | supported. Limite: verifica che il plugin sia registrato e completo, non che Claude *usi* davvero la skill |
| `apply_disable` / `apply_enable` | `claude plugin disable | enable` | supported |
| `plan_update` / `apply_update` | Nuova versione nel marketplace di Plutonio con `version` incrementata; `claude plugin update` | supported |
| `apply_remove` | `claude plugin uninstall … --scope <ambito>`; rimozione della cartella dal marketplace di Plutonio se gli hash coincidono | supported |
| `rollback` | Ripristino della versione precedente nel marketplace e reinstallazione; ripristino dei file di impostazioni dal backup solo se il comando ufficiale non basta | supported, con il limite degli effetti esterni |
| Skill singola senza plugin | Scrittura in `~/.claude/skills/<nome>/` o `.claude/skills/<nome>/`, con manifest dei file posseduti | supported; alternativa più semplice quando non serve un pacchetto |
| Agent singolo senza plugin | Da verificare sulla pagina ufficiale dei subagent (non letta oggi) | da verificare |
| Server MCP | Solo riconoscimento e descrizione nell'MVP | **unsupported nell'MVP** (per scelta di sicurezza) |
| Hook, monitor, `bin/`, moduli | Solo riconoscimento e descrizione nell'MVP | **unsupported nell'MVP** (per scelta di sicurezza) |
| Plugin sincronizzati da claude.ai (`@synced`) | Solo lettura | unsupported per scrittura |
| Impostazioni gestite dall'organizzazione | Rilevamento; se bloccano l'operazione, errore `BLOCKED_BY_MANAGED_POLICY` | supported (solo rilevamento) |

### Vantaggi di questa strategia

- Usa solo meccanismi documentati: se Claude Code cambia i propri file interni, Plutonio non si rompe.
- La rimozione è sicura: Plutonio cancella solo dentro la propria cartella, e Claude Code toglie le proprie voci.
- Il marketplace locale non ha aggiornamento automatico (è il comportamento predefinito per i marketplace non ufficiali): nulla cambia senza un'azione di Plutonio.
- Il pacchetto è sempre ricostruibile dal modello canonico (§3.2.3 del master).

### Rischi e punti da provare in Fase 4

1. Comportamento reale dei comandi su Windows (percorsi con spazi, barre, PowerShell).
2. `claude plugin install` da terminale aggiunge il marketplace alle impostazioni utente: va mostrato nell'anteprima.
3. Per un plugin di marketplace locale caricato sul posto, le modifiche ai file hanno effetto al riavvio anche senza cambiare versione: la cartella nel marketplace va trattata come immutabile dopo l'installazione, con verifica degli hash.
4. Uno stesso nome di plugin proveniente da due origini crea conflitti (regole di precedenza documentate): Plutonio deve usare nomi univoci e controllare le collisioni prima di installare.
5. Profilo isolato per i test (T-09): **verificato** il 7 dicembre 2026. Con `CLAUDE_CONFIG_DIR` puntata a una cartella temporanea, tutte le scritture (impostazioni, registri, cache) restano lì e il profilo reale non cambia.
7. **Correzione:** anche da un marketplace locale il plugin viene copiato in `plugins/cache/<marketplace>/<plugin>/<versione>/`; `list --json` riporta sia `installPath` (cache) sia `readFromFolder` (origine). L'aggiornamento avviene cambiando `version` nel manifest ed eseguendo `claude plugin update`.
8. `claude plugin validate` è permissivo (ADR-008): serve una validazione propria più severa.
6. Requisiti minimi di versione di Claude Code per ogni comando usato.

## 5. Riferimento di formato: `plugin-dev`

Il plugin ufficiale `plugin-dev` (in `anthropics/claude-plugins-official`, versione 0.1.2 nel manifest) contiene 7 skill (`plugin-structure`, `skill-development`, `agent-development`, `command-development`, `hook-development`, `mcp-integration`, `plugin-settings`), 3 agent (`plugin-validator`, `agent-creator`, `skill-reviewer`) e 1 command (`create-plugin`). È il riferimento da studiare a fondo in Fase 4 per le regole di generazione. Il marketplace ufficiale contiene anche un campo `renames` (plugin rinominati o rimossi): l'adapter deve gestire i cambi di nome nel tempo.

## 6. Futuri adapter

Il contratto del §1 non contiene nulla di specifico di Claude Code. Per un nuovo host servono: tabella dei tipi di componente gestiti, mappa dei percorsi, meccanismo ufficiale di installazione, comando o metodo di verifica. Esempi reali di differenze trovate oggi: `affaan-m/ECC` e `pbakaus/impeccable` contengono file `hooks.json` distinti per Cursor (eventi `sessionStart`, `postToolUse`, in minuscolo) e per Claude Code o Codex (`SessionStart`, `PostToolUse`): gli eventi degli hook non sono portabili tra host e vanno modellati per adapter.
