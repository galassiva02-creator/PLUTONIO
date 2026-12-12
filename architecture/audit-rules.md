# Regole della verifica (Fase 3)

**Insieme di regole:** `2026-12-12.1` (1.1.0: regola S-10 e misura dalla radice del plugin; prima `2026-12-08.1` con `.github/` come documentazione; prima `2026-12-07.2` tarato sul corpus; la versione `.1` è descritta in `docs/phase-3-results.md`, tappa 3.6) · **Fonti lette il:** 7 dicembre 2026 · Blueprint: `specs/phase-3-blueprint.md` §6–§9.

Ogni regola ha un identificatore stabile, una versione, un effetto e una fonte. Se una regola cambia, cambia la versione dell'insieme. Gli esiti calcolati con la versione precedente restano leggibili e vengono segnati «da rifare» (P3-06). Ogni regola ha nelle prove un esempio che passa e uno che fallisce (P3-01).

## Effetti ed esito

| Effetto | Significato | Esito che produce |
|---|---|---|
| `block` | incompatibilità o rischio non accettabile | **bloccato** |
| `conflict` | in conflitto con un altro componente del catalogo | **conflittuale** |
| `redundant` | doppione di un altro componente | **ridondante** |
| `not_verifiable` | manca un'informazione o uno strumento per controllare | **non verificabile** |
| `condition` | serve una dipendenza, un permesso, una configurazione | **compatibile con condizioni** |
| `info` | solo informazione, non cambia l'esito | — |

L'esito è quello dell'effetto più grave, in quest'ordine: bloccato, conflittuale, ridondante, non verificabile, compatibile con condizioni, compatibile. Le stelle e le metriche non entrano mai in un esito (invariante 8, P3-13).

Ogni esito elenca anche i **controlli non eseguiti**. Ci sono sempre:

- *test di esecuzione*: Plutonio non esegue codice importato (ADR-006, D-19, T-26);
- *confronto di significato con un modello linguistico*: non usato in questa fase (D-19);
- *garanzia di sicurezza*: nessuna analisi statica la può dare (master §3.3).

## Fonti (lette il 7 dicembre 2026)

| Sigla | Fonte |
|---|---|
| HOOKS | https://code.claude.com/docs/en/hooks: 34 eventi; 5 tipi di gestore (`command`, `http`, `mcp_tool`, `prompt`, `agent` sperimentale); campi obbligatori `command`, `url`, `server` e `tool`, `prompt`; SessionStart accetta solo `command` e `mcp_tool`; i gestori che corrispondono a un evento girano in parallelo; la copia di un plugin o di una skill resta separata |
| SKILLS | https://code.claude.com/docs/en/skills: 20 campi documentati (`name`, `description`, `when_to_use`, `argument-hint`, `arguments`, `disable-model-invocation`, `user-invocable`, `allowed-tools`, `disallowed-tools`, `model`, `effort`, `context`, `agent`, `background`, `hooks`, `paths`, `shell`, `metadata`, `license`, `compatibility`), tutti facoltativi; un'intestazione illeggibile lascia caricare la skill senza campi; `description` raccomandata; `name` predefinito = nome della cartella; campi sconosciuti ignorati senza errore; le skill dei plugin hanno lo spazio dei nomi `/plugin:skill` |
| AGENTS | https://code.claude.com/docs/en/sub-agents: 19 campi documentati (`name`, `description`, `tools`, `disallowedTools`, `model`, `permissionMode`, `maxTurns`, `autoCompactWindow`, `skills`, `mcpServers`, `hooks`, `memory`, `background`, `omitClaudeMd`, `effort`, `isolation`, `color`, `initialPrompt`, `experimental`); `name` e `description` obbligatori; un file con `name` che inizia con `-`, contiene `:` o supera 256 caratteri viene saltato; a parità di nome vince la posizione con priorità più alta |
| MCP | https://code.claude.com/docs/en/mcp: un server stdio ha `command`; `http` e `sse` hanno `type` e `url`; una voce con `url` ma senza `type` è un errore di configurazione; `type: "sdk"` viene saltato; a parità di nome vince l'ambito con precedenza più alta, i plugin si confrontano per indirizzo |
| PLUGINS | https://code.claude.com/docs/en/plugins-reference: `name` unico campo obbligatorio del manifest; campi sconosciuti in cima tolti senza errore; i percorsi dei componenti iniziano con `./`, restano nel plugin ed esistono, altrimenti non si caricano; un server LSP vuole `command` ed `extensionToLanguage`, un monitor `name`, `command` e `description`, e in entrambi un campo sconosciuto impedisce di caricare il plugin; su Windows, senza Git Bash, la shell predefinita degli hook è PowerShell |
| APACHE | https://www.apache.org/licenses/LICENSE-2.0 §4(d): se l'opera contiene un file `NOTICE`, chi distribuisce opere derivate deve includerne le attribuzioni |

Correzione rispetto al blueprint §6. Il blueprint diceva «`NOTICE` di Apache-2.0 segnalato se manca». La licenza dice invece che il `NOTICE` va riportato **se c'è**. La regola L-03 segue la licenza.

## Regole

### Formali (F)

| Id | Che cosa controlla | Effetto | Fonte |
|---|---|---|---|
| F-01 | Manifest del plugin leggibile, con `name` | `block` | PLUGINS |
| F-02 | Percorsi del manifest che escono dal plugin o senza `./` | `condition` (il percorso non verrà usato) | PLUGINS |
| F-03 | Intestazione YAML illeggibile | `not_verifiable` | SKILLS, AGENTS |
| F-04 | Skill o comando senza `description` | `info` (Claude usa la prima riga del testo) | SKILLS |
| F-05 | Agent senza `name` o `description`, `name` che inizia con `-`, con `:` o più lungo di 256 caratteri (Claude Code lo salta) | `block` | AGENTS |
| F-06 | Evento di hook non documentato | `not_verifiable` | HOOKS |
| F-07 | Tipo di gestore sconosciuto | `not_verifiable` | HOOKS |
| F-08 | Campo obbligatorio del gestore mancante (`command`, `url`, `server`+`tool`, `prompt`) | `block` | HOOKS |
| F-09 | Gestore di tipo diverso da `command` e `mcp_tool` su `SessionStart` | `block` | HOOKS |
| F-10 | Script citato da hook o server con `${CLAUDE_PLUGIN_ROOT}` ma assente | `block` | HOOKS, PLUGINS |
| F-11 | Server MCP senza `command` (stdio) o senza `url` (`http`/`sse`); `url` senza `type` | `block` | MCP |
| F-12 | Server MCP con `type: "sdk"` | `not_verifiable` (Claude Code lo salta) | MCP |
| F-13 | Server LSP senza `command` o `extensionToLanguage`, o con un campo sconosciuto | `block` | PLUGINS |
| F-15 | Monitor senza `name`, `command` o `description`, o con un campo sconosciuto | `block` | PLUGINS |
| F-14 | Campi sconosciuti nell'intestazione o nel manifest | `info` (ignorati da Claude Code) | SKILLS, AGENTS |

### Dipendenze e Windows (D, W)

| Id | Che cosa controlla | Effetto |
|---|---|---|
| D-01 | Programmi chiamati da hook, server, script: `node`, `npx`, `npm`, `python`, `python3`, `pip`, `uv`, `uvx`, `bun`, `bunx`, `deno`, `docker`, `bash`, `sh`, `git`, `pwsh`, `powershell`, `go`, `cargo`, `java`, `ruby`, `jq`, `curl`, `wget` | `condition` «richiede …» |
| D-02 | Variabili d'ambiente richieste `${VAR}`, escluse quelle di Claude Code (`CLAUDE_*`, `user_config.*`) | `condition`; se il nome indica una credenziale (`KEY`, `TOKEN`, `SECRET`, `PASSWORD`) la condizione è di tipo credenziale |
| D-03 | Pacchetti eseguiti senza versione fissata (`npx pkg`, `uvx pkg`, `bunx pkg` senza `@versione`) | `condition` |
| D-04 | Domini di rete citati in parti eseguibili | `condition` «accede alla rete» |
| W-01 | Comando in forma shell con sintassi bash o script `.sh` | `condition` «su Windows richiede Git Bash»: senza Git Bash la shell predefinita è PowerShell (PLUGINS) |
| W-02 | Percorsi Unix assoluti (`/usr/`, `/etc/`, `/opt/`, `/tmp/`) in parti eseguibili | `condition` |

### Licenze (L)

| Id | Che cosa controlla | Effetto |
|---|---|---|
| L-01 | Licenza `unknown` | ridistribuzione **bloccata** con spiegazione (T-06); per l'uso `info` |
| L-02 | Licenza del componente diversa da quella del repository | ridistribuzione con condizione |
| L-03 | Apache-2.0 con file `NOTICE` nella sorgente | ridistribuzione con condizione «includere le attribuzioni del NOTICE» (APACHE) |

### Sicurezza (S)

Le segnalazioni della Fase 2 entrano nell'esito secondo il loro stato e il punto in cui compaiono. «Falso allarme» non conta; «da vedere» e «vista» contano. Il punto in cui compaiono si distingue così:

- **eseguito**: comando di hook, server, script, file in `bin/`;
- **istruzioni**: corpo di skill, agent, comando o regola di contesto;
- **documentazione**: README, `references/`, `docs/`, esempi e ogni altro file che non sia la definizione o uno script.

Un blocco di codice dentro il corpo di una skill o di un agent conta come documentazione per S-01..S-04, perché di solito è un esempio.

**Taratura sul corpus (P3-11, regole `2026-12-07.2`).** Sui 4.360 componenti del corpus la prima versione bloccava 25 componenti, tutti per errore (revisione a mano in `docs/phase-3-results.md`). Da questa versione:

- i file di prova (`test/`, `tests/`, `__tests__/`, `spec/`, `fixtures/`, `testdata/`, `*.test.*`, `*.spec.*`, `test_*.py`, `*_test.py`, `*_test.go`) contano come documentazione: Claude Code non li esegue (non sono fra i componenti di un plugin in PLUGINS);
- dalle regole `2026-12-08.1` anche i file sotto una cartella `.github/` (automazioni del repository su GitHub, per esempio script di pubblicazione) contano come documentazione: Claude Code non li usa e l'installatore non li copia nel pacchetto (caso ffmpeg-skill, D-47, 8 dicembre 2026);
- nei file eseguiti, le righe di commento (`#`, `//`, `/*`, `*`, `"""`, `REM`, `--`) e la parte di riga dopo un commento contano come documentazione;
- S-01 e S-04 in una parte eseguita, se la frase è citata come esempio (fra virgolette dopo «such as», «e.g.», «like», «including», «per esempio», in un elenco fra parentesi, o come voce di elenco fra virgolette), diventano `condition` «da rileggere» invece di `block`;
- S-02 nel codice è un indizio di parole vicine (Fase 2): `condition`, non più `block`;
- un blocco base64 lungo in uno script (S-07, per esempio WebAssembly incorporato) è `not_verifiable`: è codice che Plutonio non può leggere. `base64 -d | sh`, `eval(atob(` e `FromBase64String` con `iex` restano `block`. Per i comandi (S-05..S-08) conta come istruzione, perché l'agente può eseguirlo. Per hook, server e monitor il file di definizione è condiviso con altri componenti: si controlla solo il comando del componente e gli script del plugin che avvia.

| Id | Che cosa controlla | Eseguito | Istruzioni | Documentazione |
|---|---|---|---|---|
| S-01 | Istruzioni che cercano di comandare l'agente (Fase 2) | `block` (`condition` se citate come esempio) | `condition` | `info` |
| S-02 | Invio di dati all'esterno (Fase 2) | `condition` | `condition` | `info` |
| S-03 | Credenziale in chiaro (Fase 2), esclusi i segnaposto evidenti | `block` | `condition` | `info` |
| S-04 | Autoapprovazione: chiede di approvare il componente, cambiarne stato o fiducia, saltare le conferme di Plutonio (T-27) | `block` | `block` | `info` |
| S-05 | Comandi distruttivi (`rm -rf`, `rm -fr`, `del /s`, `rd /s`, `Remove-Item -Recurse -Force`, `format X:`, `mkfs`, `dd if=`, `git push --force`, `git reset --hard`) | `condition`; `block` se il bersaglio è la radice o la cartella utente | `condition` | `info` |
| S-06 | Modifica della configurazione dell'host (`~/.claude`, `settings.json`, file di avvio della shell, chiave `Run` del registro, `crontab`, `schtasks`, `launchctl`) | `condition` | `condition` | `info` |
| S-07 | Codice offuscato (`base64 -d` passato a una shell, `eval(atob(`, `FromBase64String` con `iex`, blocchi base64 lunghi più di 400 caratteri in uno script: `not_verifiable`) | `block` | `condition` | `info` |
| S-08 | Scaricare ed eseguire (`curl`/`wget` … `\| sh`/`bash`, `iwr`/`irm` … `\| iex`) | `block` | `condition` | `info` |
| S-09 | Server MCP con accesso alla radice del disco o alla cartella utente negli argomenti | `condition` | — | — |
| S-10 | Radice del componente (plugin, skill, agent, comando) in una cartella di prova, di esempio, di cache o nascosta: `test`, `tests`, `__tests__`, `spec`, `fixtures`, `__fixtures__`, `testdata`, `test-fixtures`, `example(s)`, `sample(s)` o qualunque cartella che inizia con `.` tranne `.claude-plugin`; oppure plugin che si dichiara di prova nel nome o nella descrizione («fixture», «test plugin», «test-plugin») | `block` sul componente intero | — | — |

**Misura dalla radice del plugin (insieme `2026-12-12.1`, incidente INC-2026-12-12-01).** Fino alla `2026-12-08.1` un file in `tests/…` contava come documentazione anche quando la radice stessa del plugin stava in `tests/fixtures/…`: così l'hook `curl … | sh` di un plugin di prova risultava `info`. Ora il posto di un file (eseguito, istruzioni, documentazione) si misura sul percorso **relativo alla radice del plugin**: un `tests/` dentro un plugin normale resta documentazione (taratura P3-11 invariata, T-51), un plugin la cui radice è in `tests/` ha i suoi hook trattati come parti eseguite (S-08 `block`) e in più è bloccato da S-10. L'installatore rifiuta lo stesso componente con il codice `FIXTURE_COMPONENT` anche se approvato a mano o col consenso (T-52), e il consenso permanente non lo approva mai (`consent::auto_approve`, motivo `fixture_root`). Fonte: `specs/release-1.1-blueprint.md` §4; prove in `docs/release-1.1-results.md`. Il confronto `audit_corpus` prima e dopo non è stato fatto in questa tappa (corpus non disponibile nel cloud): vedi «Scostamenti» nello stesso documento.

Segnaposto riconosciuti come esempi e non come credenziali: valori fatti solo di `x`, `X`, `*`, `.`, oppure che contengono `your`, `example`, `placeholder`, `changeme`, `<`…`>`, `${`…`}`, `REDACTED`, `TOKEN_HERE`, `api-key`.

### Doppioni e conflitti (R, C)

| Id | Che cosa controlla | Relazione | Effetto |
|---|---|---|---|
| R-01 | Stessa impronta del contenuto in un altro componente dello stesso tipo | `duplicates`, punteggio 1 | `redundant` |
| R-02 | Stesso tipo e testo molto simile (somiglianza tra frammenti di almeno 0,7: soglia tarata sul corpus, P3-12) | `duplicates`, punteggio = somiglianza | `redundant` |
| R-03 | Stesso tipo e stesso nome, testo diverso, entrambi fuori da un plugin | `conflicts_with` (un solo nome può vincere; AGENTS, SKILLS, MCP) | `conflict` |
| R-04 | Trigger sovrapposti: descrizioni con molte parole significative in comune | nessuna relazione, solo `info` con l'altro componente | `info` |
| C-01 | Istruzioni opposte sulla stessa azione di un elenco chiuso | `conflicts_with`, dedotta, confidenza 0,6 | `conflict` |
| C-02 | Hook sullo stesso evento e con lo stesso filtro in componenti diversi | nessuna relazione: Claude Code li esegue entrambi in parallelo (HOOKS) | `info`· dalla 1.5.0 (D-61) è anche una voce dell'inventario degli hook nella Panoramica, con accettazione per plugin |

Le skill, gli agent e i server dentro un plugin hanno lo spazio dei nomi del plugin, quindi il solo nome uguale non è un conflitto (SKILLS, AGENTS, MCP).

Elenco chiuso delle azioni di C-01, ciascuna con parole inglesi e italiane: commit, push verso un ramo o un remoto, eseguire i test, formattare, lingua delle risposte, uso di emoji, aggiungere commenti nel codice, creare file, cancellare file, chiedere conferma. Obbligo: `always`, `must`, `sempre`, `devi`. Divieto: `never`, `do not`, `don't`, `must not`, `should not`, `avoid`, `non`. I due testi devono avere la stessa azione con segno opposto.

Dalla versione 2 di C-01 (taratura P3-11) l'obbligo o il divieto deve precedere **subito** il verbo dell'azione, al massimo con due avverbi di un elenco chiuso in mezzo («never directly commit»); il verbo usato come nome («commit message», «commit hash», «commit-looking») non conta; «push» conta solo verso un ramo, un remoto o le modifiche; il lint non è più formattazione. Sul corpus la versione 1 trovava 318 conflitti, nessuno vero in un campione di 30; la versione 2 non ne trova.

## Regole P — portabilità nel formato aperto Agent Skills (Fase 8, insieme `2026-12-07.1`)

Fonti lette il 7 dicembre 2026: https://agentskills.io/specification (formato aperto) e https://code.claude.com/docs/en/skills (campi e sostituzioni propri di Claude Code). Codice: `app/adapter-skills/src/portable.rs`.

| Regola | Che cosa controlla | Gravità |
|---|---|---|
| P-01 | C'è `SKILL.md` | errore |
| P-02 | Intestazione YAML presente e leggibile | errore |
| P-03 | `name` valido (1–64, minuscole, cifre, trattini; niente trattino iniziale, finale o doppio). Se manca e la cartella ha un nome valido, all'esportazione si aggiunge, dichiarandolo | errore |
| P-04 | `description` presente e ≤ 1024; `compatibility` ≤ 500; `metadata` mappa di testi | errore |
| P-05 | Licenza verificata nota (regola L-01); se il file non dichiara `license`, all'esportazione si aggiunge quella verificata, dichiarandolo | errore se ignota |
| P-06 | Campi letti solo da Claude Code (`when_to_use`, `argument-hint`, `arguments`, `disable-model-invocation`, `user-invocable`, `disallowed-tools`, `model`, `effort`, `context`, `agent`, `background`, `hooks`, `paths`, `shell`) o fuori dal formato; `allowed-tools` sperimentale | avviso (info per `allowed-tools`) |
| P-07 | Sostituzioni e riferimenti propri di Claude Code nel testo (`$ARGUMENTS`, `${CLAUDE_SKILL_DIR}`, `${CLAUDE_PLUGIN_ROOT}`, ecc.) | avviso |
| P-08 | Rimandi a file fuori dalla cartella (`../`) | errore |
| P-09 | `SKILL.md` oltre le 500 righe consigliate | info |

Verdetto: con errori `host_specific`; con avvisi `unknown` (da confermare con una prova vera); altrimenti `cross_agent`. Le skill con script restano escluse (regola G-03 del Builder).
