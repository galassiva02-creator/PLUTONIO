# Risultati della ricerca — PLUTONIO

**Data della ricerca:** 7 dicembre 2026, 09:41–10:15 UTC.
Ogni risultato indica fonte e metodo. "Verificato" = controllato oggi alla fonte. Ciò che non è stato controllato è dichiarato come tale.

## 1. Metodo e limiti

- **Metriche GitHub:** GitHub Search API (`search/repositories`), snapshot delle 09:42 UTC. Campi: stelle, fork, issue e PR aperte, licenza rilevata, ultimo push, data di creazione, archiviato, fork, ramo predefinito. Tutti i 37 repository elencati nel master esistono e nessuno è archiviato né è un fork.
- **Struttura dei file:** 14 repository prioritari (§27.5 del master) copiati in sola lettura (`git clone --depth 1`) in una cartella temporanea isolata e analizzati contando e leggendo file. **Nessuno script, hook o programma di questi repository è stato eseguito o installato.** La copia temporanea non fa parte del progetto.
- **Gli altri 23 repository** sono stati valutati solo sui metadati dell'API e sulla descrizione: tipo e rischio sono indicati come "da verificare".
- **Non fatto:** lettura completa di ogni singola skill; verifica delle release; risposta agli issue; analisi di sicurezza approfondita; confronto semantico dei duplicati. Sono compiti dell'auditor o di un approfondimento successivo.
- **Documentazione Claude Code:** lette cinque pagine ufficiali (`plugins`, `plugins/install`, `plugins/loading`, `plugins/components`, `plugins/security`). Non lette: `manifest-reference`, `cli-reference`, `marketplace-reference`, `hooks`, `skills`, `sub-agents`, `mcp`, `settings`. Vanno lette prima della Fase 4.

## 2. Risultati principali

### 2.1 Claude Code offre un percorso ufficiale di installazione automatizzabile
Comandi `claude plugin …` non interattivi, marketplace in cartella locale, tre ambiti (`user`, `project`, `local`), validazione con `claude plugin validate`, elenco in JSON con `claude plugin list --json`. **In pratica:** Plutonio può installare e rimuovere senza toccare i file interni di Claude Code. Dettagli in `architecture/adapter-contract.md`.

### 2.2 Un plugin installato può eseguire codice senza alcun contenimento
La documentazione ufficiale lo dice esplicitamente: hook, monitor, server MCP e LSP girano con i privilegi dell'utente, fuori dalla sandbox. **In pratica:** il controllo di Plutonio prima dell'installazione è l'unica barriera; per questo l'MVP non installa hook e MCP di terzi.

### 2.3 Il sistema dei plugin cambia in fretta
La documentazione cita funzioni introdotte in versioni molto vicine tra loro (v2.1.246, v2.1.273, v2.1.275, v2.1.281, v2.1.285, v2.1.292, v2.1.296, v2.1.310, v2.1.319, v2.1.324). Esistono componenti non previsti dal master (monitor, eseguibili, stili di output, temi, workflow, moduli, server LSP). **In pratica:** l'adapter deve rilevare la versione e dichiarare ciò che non supporta.

### 2.4 Le stelle del master sono confermate, e alcuni dati mancanti sono stati rilevati
I valori "circa" del master coincidono con l'API entro circa il 2%. Dati che il master indicava "da ricontrollare":

| Repository | Stelle | Licenza | Ultimo push |
|---|---:|---|---|
| emilkowalski/skills | 63.372 | MIT | 2026-12-02 |
| openai/whisper | 114.387 | MIT | 2026-08-31 |
| kajisho5/ffmpeg-skill | 14.854 | MIT | 2026-12-07 |
| PeterL1n/RobustVideoMatting | 9.690 | **GPL-3.0** | **2024-04-02** |
| kar2phi/video-lens | 151 | MIT | 2026-11-27 |
| heygen-com/hyperframes | 96.859 | Apache-2.0 | 2026-12-07 |
| wheresryan22/anatomy | 30.695 | MIT | 2026-10-18 |
| mohitagw15856/pm-claude-skills | 1.650 | MIT | 2026-12-07 |
| browser-use/video-use | 31.994 | MIT | 2026-10-08 |
| msitarzewski/agency-agents | 173.451 | MIT | 2026-12-03 |
| Nutlope/hallmark | 68.000 | MIT | 2026-11-11 |
| rtk-ai/rtk | 88.997 | Apache-2.0 | 2026-12-06 |
| cloudflare/security-audit-skill | 82.910 | MIT | 2026-09-14 |

Tabella completa in `docs/repository-research.csv`.

### 2.5 Licenze che richiedono attenzione
- `666ghj/MiroFish`: **AGPL-3.0** (già segnalato nel master).
- `PeterL1n/RobustVideoMatting`: **GPL-3.0** e fermo da aprile 2024 (non segnalato nel master).
- `remotion-dev/remotion`: licenza **non standard** (l'API restituisce `NOASSERTION`); le condizioni vanno lette prima di qualsiasi uso.
- `anthropics/skills` e `anthropics/claude-code`: **nessuna licenza rilevata a livello di repository**. In `anthropics/skills` ogni skill ha un proprio `LICENSE.txt`: la licenza va registrata per componente.
- `Graphify-Labs/graphify`: due file di licenza (`LICENSE` e `LICENSE-MIT`).

### 2.6 Dimensioni e contenuto reale dei repository prioritari

| Repository | Commit ispezionato | SKILL.md | Agent | Command | hooks.json | .mcp.json |
|---|---|---:|---:|---:|---:|---:|
| anthropics/claude-plugins-official | 669039194fe272fe458c3c112cb6441b6dcc25a2 | 62 | 48 | 33 | 8 | 15 |
| obra/superpowers | 22f0b463e7a5e579904dd6211a520321035526f7 | 15 | 0 | 0 | 1 | 0 |
| mattpocock/skills | 3744ea927a04433bce380acf70dcb4e7aa18c217 | 40 | 1 | 0 | 0 | 0 |
| affaan-m/ECC | 4adeee6732a12d1540f49a4d50a38ce8c97f9a53 | 1.089 | 311 | 454 | 5 | 1 |
| Graphify-Labs/graphify | da1245e367935c31d41d6ec99d9d9b6f6f213134 | 1 | 8 | 0 | 1 | 0 |
| DietrichGebert/ponytail | ebd8654c2c627f721eb8f9c0d1bd4090a29f9e10 | 12 (6 × 2 host) | 0 | 0 | 0 | 0 |
| garrytan/gstack | 6c9ffa552768cf8963dda3253400e7a617bd1455 | 75 | 0 | 1 | 1 | 0 |
| addyosmani/agent-skills | 57d90c8b288b6d87787e6451f24af6e095ef4488 | 26 | 5 | 10 | 0 | 0 |
| vercel-labs/skills | fc1cc73bceaeba2ffa1d1d8f8a0096663f504c6b | 5 | 0 | 0 | 0 | 0 |
| cloudflare/security-audit-skill | c1c8a8c1471069fb0e188eeaff69b8e8db6564a8 | 1 | 0 | 0 | 0 | 0 |
| nextlevelbuilder/ui-ux-pro-max-skill | 10228aa6ab781b803a3f3fe9e47c19344376d728 | 13 | 1 | 2 | 0 | 1 |
| Leonxlnx/taste-skill | 952435f63acece7d2fcb4b4d3c1786c1c43603e0 | 1 | 0 | 0 | 0 | 0 |
| pbakaus/impeccable | d94baf8aebc4a470f0e81cddcb0795d7bf4b76a8 | 27 | 35 | 1 | 5 | 0 |
| anthropics/skills | c82f95bc9d46711013adb11f692bcd915f559ce0 | 20 | 3 | 0 | 0 | 0 |

I conteggi sono per nome di file e percorso (per esempio `*/agents/*.md`): possono includere esempi, modelli e copie per altri host. Servono a dare l'ordine di grandezza, non sono un inventario definitivo.

### 2.7 Superfici eseguibili osservate
Vedi `architecture/security-model.md` §12. In sintesi: 6 dei 14 repository hanno hook che eseguono comandi; uno scarica un pacchetto a ogni evento; uno avvia server MCP senza versione fissata; nessuno ha script `preinstall` o `postinstall` nei `package.json`.

### 2.8 Sovrapposizioni evidenti (da confermare con l'auditor)
- **TDD e debugging:** `obra/superpowers` (`test-driven-development`, `systematic-debugging`), `mattpocock/skills` (`tdd`, `diagnosing-bugs`), `addyosmani/agent-skills` (`test-driven-development`, `debugging-and-error-recovery`).
- **Specifiche e piani:** `mattpocock/skills` (`to-spec`, `to-tickets`), `obra/superpowers` (`writing-plans`, `brainstorming`), `addyosmani/agent-skills` (`spec-driven-development`, `planning-and-task-breakdown`).
- **Code review:** presente in tutti e tre, più `garrytan/gstack`.
- **Design:** `impeccable`, `taste-skill`, `ui-ux-pro-max`, `hallmark`, `emilkowalski/skills` coprono aree vicine.

Sono ottimi casi di prova reali per i test T-04 (duplicato) e T-05 (conflitto).

### 2.9 Ambiente di Valerio
Inventario in sola lettura del 7 dicembre 2026: Windows 11 Pro 26H2 x64, i7-13700K, 32 GB RAM; git 2.56, Node 26, npm 11, Python 3.15, Claude Code 2.1.332, WebView2 158, Git Bash, PowerShell 5.1. Essendo Pro, Windows Sandbox è attivabile (non attiva, come WSL). Dal 7 dicembre 2026 sono installati anche Visual Studio Build Tools 2022 e Rust 1.100.1, con il consenso di Valerio. La configurazione reale di Claude Code non è stata letta né modificata.

### 2.10 Integrazioni ambigue
- **Hostinger:** esiste un server MCP documentato da Hostinger stesso (vedi `memory/decisions.md`, nota D-06). Non provato.
- **"SIGMA MCP":** resta da chiarire con Valerio (D-05). Non è stato assunto che sia Figma.
- **Antigravity:** confermato come runtime: `affaan-m/ECC` contiene una cartella `.antigravity-plugin/` con propri hook.
- **Playwright:** framework (101.990 stelle, Apache-2.0). Esiste anche come server MCP (`@playwright/mcp`, visto nel file `.mcp.json` di `ui-ux-pro-max`): sono due cose distinte da catalogare separatamente.

## 3. Incongruenze nel master
Elencate in `docs/requirements-matrix.md` §5: doppia sezione 3.3, ID delle decisioni duplicati tra §13 e §31, due roadmap, priorità di FR-018 e FR-020 rispetto all'MVP.

## 4. Fonti
- GitHub Search API, 7 dicembre 2026 09:42 UTC.
- https://code.claude.com/docs/en/plugins e sottopagine `install`, `loading`, `components`, `security`.
- https://learn.microsoft.com/en-us/windows/security/application-security/application-isolation/windows-sandbox/
- https://www.hostinger.com/support/11079316-hostinger-api-mcp-server/
- Repository elencati al §2.6, ai commit indicati.
- Formati di Claude Code e API di GitHub letti il 7 dicembre 2026 per la Fase 2: elenco, con ciò che resta da verificare, in `specs/phase-2-blueprint.md` §16.
- Fonti della Fase 3, lette il 7 dicembre 2026: https://code.claude.com/docs/en/hooks, `/skills`, `/mcp`, `/sub-agents` e https://www.apache.org/licenses/LICENSE-2.0 §4(d). Che cosa dicono e quali regole ne derivano: `architecture/audit-rules.md`. Correzione al blueprint: il `NOTICE` di Apache-2.0 va riportato se c'è, non «segnalato se manca».
