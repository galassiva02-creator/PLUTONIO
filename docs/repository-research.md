# Ricerca dei repository — PLUTONIO

**Snapshot:** 7 dicembre 2026, 09:42 UTC · **Fonte delle metriche:** GitHub Search API · **Dati completi:** [`repository-research.csv`](repository-research.csv)

Le stelle sono un dato dinamico e **non** un giudizio di qualità o sicurezza. Le colonne "decisione proposta" sono raccomandazioni di discovery: nessun repository è stato approvato, installato o eseguito.

**Livello di analisi.** *Ispezionato* = struttura dei file letta in sola lettura al commit indicato (14 repository). *Solo metadati* = valutato su API e descrizione; tipo e rischio da verificare (23 repository).

## 1. Repository ispezionati

| Repository | Stelle | Licenza | Ultimo push | Commit | Tipo tecnico | Ruolo | Rischi osservati | Valore per Plutonio | Decisione proposta |
|---|---:|---|---|---|---|---|---|---|---|
| [mattpocock/skills](https://github.com/mattpocock/skills) | 341.581 | MIT | 2026-12-07 | `3744ea9` | plugin + skill pack (40 SKILL.md, 1 agent) | trasversale (engineering), in parte host-specific | basso (solo istruzioni + script di setup opzionali) | ALTO: to-spec, to-tickets, grill-with-docs, wayfinder, domain-modeling come modello di workflow | Studiare; candidato import pilota |
| [obra/superpowers](https://github.com/obra/superpowers) | 334.143 | MIT | 2026-11-28 | `22f0b46` | plugin (15 skill) + hook SessionStart | meta/harness + trasversale | medio (hook SessionStart esegue script) | ALTO: brainstorming, writing-plans, TDD, verification-before-completion | Studiare; import pilota con hook disattivato |
| [affaan-m/ECC](https://github.com/affaan-m/ECC) | 317.908 | MIT | 2026-12-07 | `4adeee6` | harness multi-host: 1089 SKILL.md, 311 agent, 454 command, 5 hooks.json, .mcp.json, install.sh/.ps1 | meta/harness + trasversale + dominio | ALTO (hook su ogni tool call, installer, superficie enorme) | MEDIO-ALTO come riferimento (memoria, AgentShield, schemi); NON installare in blocco | Solo studio selettivo; nessuna installazione |
| [DietrichGebert/ponytail](https://github.com/DietrichGebert/ponytail) | 206.227 | MIT | 2026-11-22 | `ebd8654` | plugin (6 skill, duplicate per OpenClaw) | meta/principi di engineering | basso | MEDIO: YAGNI e audit del debito | Studiare; candidato catalogo |
| [Graphify-Labs/graphify](https://github.com/Graphify-Labs/graphify) | 157.977 | Apache-2.0 | 2026-12-06 | `da1245e` | tool Python + 1 skill + 8 agent + hook | knowledge tooling / harness | medio-alto (hook con download pacchetto a versione fissata; nome pacchetto `graphifyy` coerente con pyproject.toml) | ALTO come riferimento per knowledge graph; licenza Apache-2.0 + file LICENSE-MIT (doppia) | Studio; esecuzione solo in sandbox |
| [garrytan/gstack](https://github.com/garrytan/gstack) | 142.764 | MIT | 2026-12-07 | `6c9ffa5` | plugin (75 SKILL.md) + hook SessionStart + molto codice TS | trasversale (review/QA/guardie) | medio (hook + molti script) | ALTO: /review, /qa, guardia comandi distruttivi | Studiare selettivamente |
| [addyosmani/agent-skills](https://github.com/addyosmani/agent-skills) | 123.172 | MIT | 2026-12-03 | `57d90c8` | plugin (26 skill, 5 agent, 10 command) | trasversale (engineering lifecycle) | basso | ALTO: spec-driven, planning, security-and-hardening, ADR | Studiare; candidato import pilota |
| [anthropics/claude-plugins-official](https://github.com/anthropics/claude-plugins-official) | 49.343 | Apache-2.0 | 2026-12-07 | `6690391` | marketplace ufficiale: 57 plugin.json, 62 skill, 48 agent, 33 command, 8 hooks.json, 15 .mcp.json | host-specific (Claude Code) | variabile; fonte ufficiale ma non automaticamente sicura | MASSIMO: plugin-dev (7 skill, 3 agent, 1 command), schema marketplace, campo `renames` | Riferimento primario adapter |
| [vercel-labs/skills](https://github.com/vercel-labs/skills) | 42.632 | MIT | 2026-12-07 | `fc1cc73` | CLI TypeScript (`npx skills`) + 5 skill | tool cross-agent di distribuzione | basso-medio (CLI che scrive in directory degli agenti) | ALTO: mapping percorsi per host, lockfile, hash | Studiare codice; non delegare la sicurezza |
| [cloudflare/security-audit-skill](https://github.com/cloudflare/security-audit-skill) | 82.910 | MIT | 2026-09-14 | `c1c8a8c` | 1 skill | dominio sicurezza | basso (solo istruzioni); ultimo push 2026-09-14 | ALTO come modello di audit multi-fase con validatore indipendente | Studiare; candidato catalogo |
| [nextlevelbuilder/ui-ux-pro-max-skill](https://github.com/nextlevelbuilder/ui-ux-pro-max-skill) | 160.121 | MIT | 2026-12-07 | `10228aa` | plugin (13 skill, 1 agent, 2 command) + .mcp.json + 165 .py | dominio UI/UX | medio (MCP non pinnati) | ALTO per fase Stylize | Studiare; MCP da pinnare prima di qualunque uso |
| [Leonxlnx/taste-skill](https://github.com/Leonxlnx/taste-skill) | 126.556 | MIT | 2026-12-04 | `952435f` | 1 skill + marketplace.json + install.sh | dominio design / direzione artistica | basso-medio (install.sh da non eseguire) | MEDIO-ALTO per Stylize | Studiare |
| [pbakaus/impeccable](https://github.com/pbakaus/impeccable) | 123.228 | Apache-2.0 | 2026-12-07 | `d94baf8` | plugin (27 SKILL.md, 35 agent) + hook SessionStart/PostToolUse/Stop + varianti Cursor/Codex | dominio design + hook | medio (hook su ogni tool call) | ALTO come revisore visuale separato | Studiare; hook da valutare a parte |
| [anthropics/skills](https://github.com/anthropics/skills) | 205.312 | non rilevata | 2026-12-04 | `c82f95b` | 20 skill + marketplace.json + spec | trasversale + dominio (documenti, design) | basso; licenza NON a livello repo: LICENSE.txt per singola skill | ALTO: skill-creator, mcp-builder, spec Agent Skills | Riferimento; licenza da verificare per skill |

## 2. Repository valutati solo sui metadati

| Repository | Stelle | Licenza | Ultimo push | Tipo (da descrizione) | Note e rischi | Decisione proposta |
|---|---:|---|---|---|---|---|
| [anthropics/claude-code](https://github.com/anthropics/claude-code) | 158.386 | non rilevata | 2026-12-06 | repository pubblico del runtime | n/d; licenza non rilevata dall'API | Riferimento |
| [msitarzewski/agency-agents](https://github.com/msitarzewski/agency-agents) | 173.451 | MIT | 2026-12-03 | raccolta di agent (da ispezionare) | da verificare | In valutazione |
| [Nutlope/hallmark](https://github.com/Nutlope/hallmark) | 68.000 | MIT | 2026-11-11 | skill di design anti-"AI slop" (da descrizione) | da verificare | In valutazione (probabile ridondanza) |
| [rtk-ai/rtk](https://github.com/rtk-ai/rtk) | 88.997 | Apache-2.0 | 2026-12-06 | tool/CLI Rust (proxy riduzione token) | medio (proxy che intercetta comandi) | In valutazione |
| [666ghj/MiroFish](https://github.com/666ghj/MiroFish) | 87.770 | AGPL-3.0 | 2026-10-16 | applicazione/engine multi-agente | LICENZA AGPL-3.0: nessuna incorporazione di codice senza revisione legale; ultimo push 2026-10-16 | Solo ispirazione |
| [emilkowalski/skills](https://github.com/emilkowalski/skills) | 63.372 | MIT | 2026-12-02 | skill pack design/animazioni | basso presunto | In valutazione |
| [wheresryan22/anatomy](https://github.com/wheresryan22/anatomy) | 30.695 | MIT | 2026-10-18 | skill illustrazioni isometriche | da verificare | Catalogo futuro |
| [howardhsieh/agent-security-skills](https://github.com/howardhsieh/agent-security-skills) | 3 | Apache-2.0 | 2026-10-12 | skill pack + hook di sicurezza | da verificare; repo recente con 3 stelle: valutare solo sul merito tecnico | In valutazione |
| [microsoft/playwright](https://github.com/microsoft/playwright) | 101.990 | Apache-2.0 | 2026-12-06 | framework di test/automazione | basso | Adottare come tool di test |
| [coreyhaines31/marketingskills](https://github.com/coreyhaines31/marketingskills) | 64.871 | MIT | 2026-12-06 | skill pack marketing | da verificare | Catalogo iniziale |
| [mohitagw15856/pm-claude-skills](https://github.com/mohitagw15856/pm-claude-skills) | 1.650 | MIT | 2026-12-07 | skill pack molto ampio (1.310 skill dichiarate) | da verificare; volume alto = rischio ridondanza | In valutazione |
| [openai/whisper](https://github.com/openai/whisper) | 114.387 | MIT | 2026-08-31 | modello/tool di trascrizione | basso; ultimo push 2026-08-31 | Catalogo come tool |
| [remotion-dev/remotion](https://github.com/remotion-dev/remotion) | 78.125 | NOASSERTION | 2026-12-07 | framework video React | LICENZA non standard (NOASSERTION): licenza Remotion propria, verificare condizioni d'uso commerciale | Catalogo come framework; licenza da leggere |
| [PeterL1n/RobustVideoMatting](https://github.com/PeterL1n/RobustVideoMatting) | 9.690 | GPL-3.0 | 2024-04-02 | modello/codice video matting | LICENZA GPL-3.0 (copyleft); ultimo push 2024-04-02: non mantenuto | Solo riferimento; segnalare non mantenuto |
| [kajisho5/ffmpeg-skill](https://github.com/kajisho5/ffmpeg-skill) | 14.854 | MIT | 2026-12-07 | skill + MCP server (41 tool FFmpeg dichiarati) | medio (MCP che esegue processi) | Catalogo futuro |
| [kar2phi/video-lens](https://github.com/kar2phi/video-lens) | 151 | MIT | 2026-11-27 | skill analisi video YouTube | da verificare | Catalogo futuro |
| [browser-use/video-use](https://github.com/browser-use/video-use) | 31.994 | MIT | 2026-10-08 | tool di video editing con agenti (identita' confermata: repo esistente, 32k stelle) | da verificare; ultimo push 2026-10-08 | Catalogo futuro |
| [browser-use/browser-use](https://github.com/browser-use/browser-use) | 122.936 | MIT | 2026-12-07 | framework browser agent | alto se usato (browser reale, rete) | Catalogo come framework |
| [heygen-com/hyperframes](https://github.com/heygen-com/hyperframes) | 96.859 | Apache-2.0 | 2026-12-07 | framework/editor video HTML->MP4 | da verificare | Catalogo futuro |
| [supabase/agent-skills](https://github.com/supabase/agent-skills) | 3.202 | MIT | 2026-12-02 | skill pack database | basso presunto | Catalogo iniziale |
| [n8n-io/skills](https://github.com/n8n-io/skills) | 654 | Apache-2.0 | 2026-12-05 | skill pack automazione (usa MCP n8n) | medio (dipende da servizio esterno) | Catalogo futuro |
| [tauri-apps/tauri](https://github.com/tauri-apps/tauri) | 113.662 | Apache-2.0 | 2026-12-06 | framework desktop | n/a | Vedi architecture-options |
| [electron/electron](https://github.com/electron/electron) | 124.350 | MIT | 2026-12-07 | framework desktop | n/a | Vedi architecture-options |

## 3. Voci del master che non sono repository

| Voce | Che cos'è | Stato |
|---|---|---|
| ElevenLabs | Servizio esterno di voce e audio | Non analizzato: richiede account, costi e termini da verificare |
| Wispr Flow | Servizio/app di dettatura | Non analizzato |
| Figma MCP | Server MCP ufficiale di Figma (indicato dal master) | In attesa del chiarimento su "SIGMA MCP" (D-05) |
| Hostinger | Esiste un server MCP documentato da Hostinger (`@hostinger/mcp`, `https://mcp.hostinger.com`) | Verificata l'esistenza sulla pagina di assistenza Hostinger; non provato (D-06) |
| Google Antigravity | Runtime/ambiente di sviluppo AI | Confermato come host: ECC contiene una cartella `.antigravity-plugin/` |
| Playwright | Framework di test; esiste anche un server MCP distinto (`@playwright/mcp`) | Da catalogare come due voci separate |

## 4. Candidati per la prima prova di importazione (3–5 componenti molto diversi)

Proposta, da eseguire dopo l'approvazione e con il parser del prototipo:

1. **`anthropics/claude-plugins-official` → `plugins/plugin-dev`**: plugin ufficiale con skill, agent e command; caso "host-specific" di riferimento.
2. **`cloudflare/security-audit-skill`**: una sola skill, senza codice; caso minimo "cross-agent".
3. **`obra/superpowers`**: plugin con hook `SessionStart`; caso "contiene una superficie eseguibile".
4. **`nextlevelbuilder/ui-ux-pro-max-skill`**: skill, script Python e `.mcp.json` con pacchetti non fissati; caso "misto con MCP".
5. **`anthropics/skills`**: licenza per singola skill; caso "licenza non uniforme".

`affaan-m/ECC` è escluso dalla prima prova per dimensione (oltre 1.800 componenti); è il caso di prova per i volumi, in un secondo momento.

## 5. Limiti di questa ricerca

- Non sono state lette tutte le singole skill, né le release, né gli issue.
- I conteggi dei componenti derivano da nomi di file e percorsi, e possono includere esempi e copie per altri host.
- Il ruolo funzionale è una classificazione manuale a livello di repository; quella per singola skill spetta al classificatore di Plutonio.
- Per i 23 repository "solo metadati" il tipo tecnico deriva dalla descrizione dell'autore, non da una verifica.
