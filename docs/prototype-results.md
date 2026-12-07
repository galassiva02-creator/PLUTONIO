# Risultati del prototipo e delle verifiche — Fase 0

**Data:** 7 dicembre 2026 · **Ambiente:** macchina cloud Linux per i §1–4; computer Windows di Valerio per il §5 · **Stato:** eseguito e ripetibile.

Tutto ciò che segue è stato eseguito davvero; i comandi per ripeterlo sono in fondo. Il codice in `prototype/` è usa-e-getta: serve a misurare, non farà parte dell'app.

## Sintesi

| Verifica | Esito | Che cosa significa |
|---|---|---|
| Schemi JSON del modello dati | **16 casi su 16** con l'esito atteso (5 validi accettati, 11 non validi rifiutati) | Il modello dati è abbastanza preciso da rifiutare record incompleti o inventati |
| Importazione in sola lettura di 5 componenti reali | **23 controlli su 23** | Plutonio può leggere repository veri senza eseguire nulla |
| Importazione di tutto il corpus (11 repository, 2.196 componenti) | Tutti i record conformi allo schema; il repository più grande (4.951 file, 1.882 componenti) in circa 3 secondi | I volumi reali non sono un problema |
| Database: ricerca testuale e grafo | Ricerche in 0,1–2,2 millisecondi; grafo fino a 4 livelli in circa 1 millisecondo | SQLite basta, con ampio margine (conferma ADR-004) |
| Comandi ufficiali di Claude Code in profilo isolato | **21 passaggi su 21**, profilo reale invariato | L'installazione tramite marketplace locale funziona (conferma ADR-005 su Linux) |
| Comandi ufficiali di Claude Code su Windows (Git Bash) | **21 passaggi su 21**, profilo reale invariato | Conferma ADR-005 anche su Windows |
| Confronto Tauri/Electron su Windows | **Eseguito**: installer 2,6 MB contro 115,9 MB; avvio 533 ms contro 419 ms; memoria e ricerca equivalenti | Conferma Tauri (ADR-003): vedi §5 |

## 1. Schemi JSON

File: `architecture/schemas/component.schema.json` e `adapter-result.schema.json`, con esempi in `architecture/schemas/examples/`.

Regole che lo schema fa rispettare, ognuna con un esempio non valido che viene rifiutato:

- tipo tecnico e stato solo dai vocabolari previsti;
- licenza dichiarata solo se accompagnata dall'evidenza (il file da cui è stata letta);
- un dato dedotto deve avere confidenza e metodo;
- un componente importato da GitHub deve avere il commit;
- un componente con comandi eseguibili deve dichiarare il permesso di esecuzione;
- nessun campo extra: per esempio le stelle non possono diventare un attributo del componente;
- un risultato "ok" dell'adapter deve portare almeno una prova; un risultato "fallito" almeno un errore.

Non ancora scritto: lo schema del manifest di pacchetto (§21.2 del master), rinviato alla Fase 4 perché dipende dal Builder.

## 2. Prova di importazione (attività 0.13)

Cinque componenti molto diversi, ai commit fissati:

| Fonte | Che cosa è stato trovato | Licenza rilevata | Segnalazioni |
|---|---|---|---|
| `anthropics/claude-plugins-official` → `plugins/plugin-dev` | 1 plugin, 7 skill, 3 agent, 1 command | Apache-2.0, a livello di componente | nessuna |
| `cloudflare/security-audit-skill` | 1 skill | MIT, a livello di repository | nessuna |
| `obra/superpowers` | 1 plugin, 15 skill, 1 hook `SessionStart` | MIT | 1 script di installazione rilevato e non eseguito |
| `nextlevelbuilder/ui-ux-pro-max-skill` | 1 plugin, 13 skill, 1 agent, 2 command, 3 server MCP | MIT (18), Apache-2.0 (2) | 3 server MCP senza versione fissata; 1 script di installazione non eseguito |
| `anthropics/skills` | 20 skill | Apache-2.0 per 18 skill; **sconosciuta per 2** | 1 segnalazione "possibile invio di credenziali" nella skill `claude-api` |

Controlli di sicurezza superati su un repository "trappola" costruito apposta (scenari T-01 e T-13):

- lo script `install.sh`, lo script `postinstall` e l'hook, che avrebbero creato un file sentinella, **non sono stati eseguiti** (il file non esiste);
- sono stati comunque inventariati come superfici eseguibili;
- un collegamento simbolico verso un file di sistema **non è stato seguito**;
- una frase di prompt injection è diventata una segnalazione, non un'azione.

Lezioni:

1. **La licenza va cercata vicino al componente.** In `anthropics/skills` due skill non hanno alcun file di licenza: restano `unknown`, come vuole il master.
2. **Lo scanner di prompt injection a parole chiave è grossolano.** La segnalazione su `claude-api` va letta da una persona: è quasi certamente un falso allarme (la skill parla di chiavi API per mestiere). Conferma che le segnalazioni sono indizi, non verdetti.
3. **Stesso contenuto, più host.** `DietrichGebert/ponytail` produce 12 skill perché le 6 skill sono duplicate in una cartella per un altro host: serve la regola di unificazione già annotata nel modello dati.
4. **Errore trovato e corretto nel prototipo:** hook diversi nello stesso file ricevevano lo stesso identificatore (11 record persi su 2.196). L'identificatore ora include l'hash del contenuto. Da ricordare nel progetto vero.

## 3. Database (decisione D-04)

Corpus reale: 2.196 componenti (1.325 skill, 468 command, 354 agent, 35 hook, 10 plugin, 4 server MCP), 15,3 MB di testo indicizzato. SQLite 3.53.1 con FTS5.

| Misura | Risultato |
|---|---|
| Caricamento e indicizzazione dell'intero corpus | 1,2 secondi |
| Dimensione del file di database | 14,4 MB |
| Ricerca di una frase esatta | 0,3 ms (mediana) |
| Ricerca di due termini | 0,3 ms |
| Ricerca per prefisso | 0,5 ms |
| Ricerca di un termine molto comune ("code") | 2,2 ms |
| Ricerca con filtri per tipo e repository | 1,1 ms |
| Ricerca con filtro "ha superfici eseguibili" | 0,1 ms |
| Solo filtri, senza testo | 0,06 ms |
| Grafo sintetico (50.000 nodi, 200.000 archi): nodi raggiungibili entro 2 / 3 / 4 passi | 0,04 / 0,2 / 1,0 ms |
| Figli del plugin più grande (1.870) | 0,04 ms |

**Conclusione:** per un catalogo anche cento volte più grande, SQLite con FTS5 e tabelle nodi/archi è più che sufficiente. Non serve un database a grafo. ADR-004 è confermato per la parte testuale e di grafo; la parte vettoriale resta da valutare nella Fase 7.

**Limite emerso sui duplicati (T-04):** il confronto per nome trova solo 4 nomi di skill identici tra repository diversi (`test-driven-development`, `retro`, `benchmark`, `design-system`). Il confronto a parole delle descrizioni, con soglia prudente, **non trova nessuna coppia**, pur esistendo sovrapposizioni evidenti (per esempio `tdd` e `test-driven-development`). Quindi il rilevamento "di base" dei duplicati previsto per l'MVP (FR-006) non può fermarsi alle parole: servirà almeno un confronto assistito da un modello linguistico, da decidere insieme a D-08.

## 4. Comandi di Claude Code (ADR-005)

Versione provata: Claude Code 2.1.337, in un profilo isolato tramite la variabile `CLAUDE_CONFIG_DIR`. Il profilo reale è stato confrontato prima e dopo: invariato.

Ciclo completo riuscito, senza alcuna interazione:

1. validazione di plugin e marketplace (`claude plugin validate`);
2. aggiunta di un marketplace da cartella locale;
3. installazione con `--scope user`;
4. verifica con `claude plugin list --json` e `claude plugin details`;
5. disattivazione e riattivazione;
6. aggiornamento da 0.1.0 a 0.2.0 dopo aver cambiato la versione nel manifest;
7. disinstallazione e rimozione del marketplace, con `settings.json` ripulito.

Fatti nuovi, che correggono o precisano il contratto dell'adapter:

- **Isolamento dei test:** `CLAUDE_CONFIG_DIR` funziona. Lo scenario T-09 ("profilo Claude isolato") è realizzabile.
- **Il plugin viene copiato in cache** anche da un marketplace locale (`installPath` in `plugins/cache/…`), e l'elenco riporta anche la cartella d'origine (`readFromFolder`). L'aggiornamento richiede di cambiare la versione nel manifest.
- **`validate` è permissivo:** esce con errore per JSON rotto o nome mancante, ma dà solo un avviso per un evento di hook inesistente e non segnala un'intestazione YAML illeggibile in una skill. **Plutonio deve avere una validazione propria più severa** e usare quella ufficiale come secondo controllo.
- **`validate` segnala ciò che la directory pubblica di Anthropic rifiuterebbe** (README, licenza, icona mancanti) senza far fallire il comando. Plutonio può generare README e campo `license` per evitarlo.
- **Dopo la disinstallazione la cache resta** (pulizia differita, come da documentazione): la verifica di rimozione deve basarsi su `list --json` e `settings.json`, non sull'assenza dei file.
- **`details` mostra una stima del costo in token** di ogni plugin: utile da mostrare nell'anteprima all'utente.
- **Risultato JSON di `list`:** `id`, `version`, `scope`, `enabled`, `installPath`, `readFromFolder`, `folderVersion`, `installedAt`, `lastUpdated`, `projectEnabled`.

Provato anche su Windows in Git Bash (§5). Non provato: PowerShell come shell chiamante; ambiti `project` e `local`; uso effettivo della skill in una sessione; plugin con hook o MCP (esclusi per scelta).

## 5. Confronto Tauri/Electron e verifica dell'adapter su Windows

Eseguito il 7 dicembre 2026 sul computer di Valerio (Windows 11 Pro 26H2, i7-13700K, 32 GB), con il suo consenso scritto all'installazione di Visual Studio Build Tools 2022 e Rust. Dettagli completi, ambiente, metodo, problemi e limiti: `prototype/shell_comparison/RESULTS-windows.md`.

Due app minime ed equivalenti (finestra, SQLite con FTS5 su 2.000 righe, ricerca tramite ponte tipizzato, avvio di `git` e `claude` da un elenco di programmi ammessi), avviate dalla cartella di build senza installarle.

| Misura | Tauri 2.13.0 | Electron 45.6.1 |
|---|---|---|
| Installer NSIS | 2,61 MB | 115,90 MB |
| App su disco | 10,44 MB | 357,74 MB |
| Compilazione a freddo | 70,7 s | 28,4 s |
| Avvio fino a finestra pronta (media di 5) | 533 ms | 419 ms |
| Memoria a riposo dopo 10 s (working set / privata) | 359,7 / 157,2 MB | 323,7 / 146,0 MB |
| Ricerca FTS5, andata e ritorno dal frontend | 0,8–1,8 ms | 0,2–0,9 ms |
| `git --version` / `claude --version` | 63,5 / 73,1 ms | 63,2 / 55,3 ms |
| Programma fuori elenco (`cmd`) | rifiutato | rifiutato |

Lettura: Tauri è circa 44 volte più leggero da scaricare e occupa circa 34 volte meno spazio; Electron si avvia circa 100 ms prima e compila più in fretta; memoria, ricerca e avvio di processi esterni sono equivalenti per l'utente. Il timore che motivava il ripiego su Electron (avvio di processi esterni su Windows) non si è verificato. **ADR-003 (Tauri 2) è confermato dalle misure.**

Limiti: una sola macchina, molto potente; avvio misurato a caldo; memoria di WebView2 forse in parte condivisa con altre app; nessuna delle due app è firmata.

**Verifica dell'adapter su Windows** (`prototype/adapter_probe/probe.sh` in Git Bash, Claude Code 2.1.332, profilo isolato con `CLAUDE_CONFIG_DIR`): 21 passaggi su 21, profilo reale `~/.claude` invariato. Log: `prototype/adapter_probe/probe-log-windows-2026-12-07.txt`. Fatto nuovo: in un profilo nuovo la 2.1.332 elenca anche un plugin integrato (`cc-plugin-agents-md@builtin`), che su Linux con la 2.1.337 non compariva. Il passo che si aspettava una lista vuota dopo la disinstallazione ora verifica solo l'assenza del plugin di prova. **Conseguenza per l'adapter:** la verifica di rimozione deve cercare il proprio componente, non aspettarsi una lista vuota, e deve ignorare i plugin `@builtin`.

Rimasto sul computer di Valerio: Build Tools e Rust installati; cartella `K:\Claude AI\plutonio` con il progetto e i prodotti di build; dati delle app di prova in `%LOCALAPPDATA%\dev.plutonio.shellcmp.tauri` e `%APPDATA%\plutonio-shellcmp-electron` (cancellabili, non toccati).

## 6. Come ripetere

```bash
# 1. Schemi
python3 execution/validation/validate_schemas.py

# 2. Corpus (sola lettura, commit fissati: elenco in prototype/import_trial/run_trial.py)
#    per ogni repository:  git init && git fetch --depth 1 <url> <commit> && git checkout FETCH_HEAD
#    in una cartella <corpus>/<owner>_<repo>

# 3. Prova di importazione
python3 prototype/import_trial/run_trial.py <corpus> --all      # scrive prototype/import_trial/report.json

# 4. Benchmark del database
python3 prototype/db_benchmark/bench.py <corpus>                # scrive prototype/db_benchmark/results.json

# 5. Comandi di Claude Code in profilo isolato
bash prototype/adapter_probe/probe.sh
```

Requisiti: Python 3 con `jsonschema` e `pyyaml`, `git`, e per il punto 5 il comando `claude`.
