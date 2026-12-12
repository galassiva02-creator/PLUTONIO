# Regole di generazione dei plugin (Fase 4)

**Insieme:** `2026-12-07.1` · **Fonti lette il:** 7 dicembre 2026 · Blueprint: `specs/phase-4-blueprint.md` §3, §7 · Decisioni: D-21, ADR-011.

Plutonio costruisce i file del plugin; il modello fornisce solo testi dentro lo schema `generated-file-set` (nessun percorso, nessun file). Queste regole valgono per ogni pacchetto generato e si controllano **prima** di `claude plugin validate`.

## Fonti

| Codice | Pagina | Fatti usati |
|---|---|---|
| MANIFEST | https://code.claude.com/docs/en/plugins-reference | `name` unico campo obbligatorio, kebab-case, senza spazi, `@`, `:`, separatori di percorso; nomi riservati: inizio `claude-`, `anthropic-`, `anthropics-`, `cc-plugin-` (errore), `claude`/`anthropic` come parola intera altrove (avviso); `author` oggetto con `name` obbligatorio; `version` stringa non controllata come semver; `claude plugin validate --strict` trasforma gli avvisi in errori, e mancare `version`, `description` o `author` è un avviso; un `CLAUDE.md` nella radice non viene caricato e `validate` avvisa; `engines` richiede Claude Code 2.1.323 e fa rifiutare il manifest dalle versioni 2.0.15–2.1.75; percorsi relativi con `./`, dentro la radice; posizioni predefinite `skills/<nome>/SKILL.md`, `agents/*.md`, `commands/*.md` |
| SKILLS | https://code.claude.com/docs/en/skills | 20 campi d'intestazione, tutti facoltativi; `description` raccomandata; `description` + `when_to_use` troncati a 1.536 caratteri nell'elenco; nomi con caratteri invisibili, di controllo, di direzione o `<` `>` rifiutati; il campo `shell` regola i blocchi `` !`comando` `` e ` ```! `, che eseguono comandi; `hooks` e `allowed-tools` sono campi della skill |
| AGENTS | https://code.claude.com/docs/en/sub-agents | `name` e `description` obbligatori; `name` senza `:`, non inizia con `-`, massimo 256 caratteri; negli agent dei plugin `hooks`, `mcpServers`, `permissionMode` e `initialPrompt` sono ignorati; `agents/` letto in modo ricorsivo, le sottocartelle entrano nel nome |
| HEADLESS | https://code.claude.com/docs/en/headless e https://code.claude.com/docs/en/cli-reference | argomenti di `claude -p` usati dal lanciatore (ADR-011) |

## Regole

| ID | Regola | Fonte | Se violata |
|---|---|---|---|
| G-01 | Nome del plugin: `plutonio-` + nome in kebab-case, al massimo 64 caratteri; mai `claude`, `anthropic` o `anthropics` come parola | MANIFEST | il pacchetto non si costruisce |
| G-02 | `plugin.json` con `name`, `version` (`0.1.0` alla prima generazione), `description`, `author.name` = «Generato con Plutonio», `license` solo se nota; nessun `engines` | MANIFEST | errore di costruzione |
| G-03 | **Sostituita da D-54 (2026-12-12).** Nei pacchetti generati restano ammessi solo skill, agent e comandi: mai `hooks/`, `.mcp.json`, `.lsp.json`, `monitors/`, `bin/`, `workflows/`, `output-styles/`, `themes/`, script. Unica eccezione nominata: gli hook di Plutonio stanno solo nel plugin `plutonio-hooks` ed eseguono solo `plutonio-hook.exe` (forma exec, senza shell, elenco chiuso H1–H11), quando arriverà (1.5.0, blueprint a parte). Hook di terzi solo dal registro degli hook, accettati da Valerio per plugin; mai hook che concedono permessi, scaricano o aggiornano, o chiamano modelli. Fino al registro (D-56): i plugin di terzi con hook, connettori o programmi non si installano in automatico, restano «in attesa»; col consenso la copia rifiuta le stesse parti (`check_copied_granted`) | D-54, D-56; `specs/release-1.1-blueprint.md` §5.3 | errore di costruzione; con il consenso: «in attesa» |
| G-04 | Intestazione delle skill: solo `name`, `description`, `when_to_use`, `license`, `metadata` | SKILLS | campo scartato e segnalato |
| G-05 | Corpo di skill, agent e comandi: vietati `` !`…` `` e i blocchi ` ```! ` (eseguono comandi al caricamento) | SKILLS | errore di costruzione |
| G-06 | `description` + `when_to_use` ≤ 1.536 caratteri | SKILLS | testo accorciato e segnalato |
| G-07 | Intestazione degli agent: solo `name`, `description`, `tools` (al massimo `Read`, `Grep`, `Glob`), `model` | AGENTS | campo scartato e segnalato |
| G-08 | Nomi di skill, agent e comandi in kebab-case, senza `:`, unici nel pacchetto | SKILLS, AGENTS | errore di costruzione |
| G-09 | Nessun `CLAUDE.md` nella radice; il README si chiama `README.md` | MANIFEST | errore di costruzione |
| G-10 | Componenti riusati: copiati com'erano al commit fissato, solo se approvati, non in conflitto e con licenza che permette la ridistribuzione; con Apache-2.0 si copia anche `NOTICE` | blueprint §3; regole L di `architecture/audit-rules.md` | esclusi con motivo nel piano |
| G-11 | `plutonio.json` elenca ogni file con hash e provenienza (`original`, `derived`, `generated`) | master §3.2.3 | errore di costruzione |
| G-12 | Il testo generato passa le regole S della Fase 3 (segreti, istruzioni pericolose) come un componente importato | audit-rules | il pacchetto risulta «non riuscito» o «con limiti» |
| G-13 | Verifica ufficiale: `claude plugin validate --strict <cartella>`; senza Claude Code l'esito è «non verificato» | MANIFEST | esito riportato tale e quale |
| G-14 | **Plugin `plutonio` generato dal ponte (D-60, 1.4.0).** Le regole G-04…G-08 valgono per i pacchetti del Builder; per il plugin `plutonio`: orchestratore con nucleo ≤ 3.000 caratteri e descrizione ≤ 300; tabelle `references/<settore>.md` ≤ 2.500; agenti con `name`, `description` (≤ 200), `tools`, `model: inherit` e `skills:` (solo skill presenti sul PC); `pianificatore` e `revisore` solo `Read`, `Grep`, `Glob` (+ strumenti di sola lettura di `plutonio-brain` per il pianificatore); gli specialisti Standard possono avere `Edit`, `Write`, `Bash`, `PowerShell`, `WebSearch`, `WebFetch` e strumenti di connettori della base presenti; nessun agente ha `Skill`; nessun nome proprio nei testi | `specs/release-1.4-blueprint.md` §3 | errore di generazione |
