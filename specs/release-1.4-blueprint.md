# Blueprint di Plutonio 1.4.0 — Nuovo plugin `plutonio`

**Versione:** 0.1 · **Data:** 2026-12-12 · **Stato:** APPROVATO da Valerio il 2026-12-12 16:08 UTC (D-60), con le scelte consigliate V-1…V-4.
**Origine:** passo 3 del piano `nuova-architettura/12-piano-di-implementazione.md` («Passo 3 — Nuovo plugin `plutonio`»), approvato il 2026-12-12 (risposta 6). Valgono D-40 (caso A: un sì per ogni connettore nuovo; caso B: un sì per ogni rimozione), D-54, D-55 (fino a questa versione «Ripara» non toccava orchestratore né regola), D-56 (plugin con hook «in attesa» fino al registro degli hook della 1.5.0), D-58, D-59.
**Materiale letto (2026-12-12):** `12-piano-di-implementazione.md` passo 3; `06-architettura-orchestratore.md` §4, §5, §7, §8; `11-piano-di-test.md` (SK-04, AG-01, TK-04, HK-05); il codice di `app/ecosystem/src/bridge.rs` (plugin 1.0.9: orchestratore di circa 17.000–20.000 caratteri, agenti `pianificatore` e `controllore`); gli esiti della 1.3.0 su NZXT (`docs/release-1.3-results.md`: 299 skill, 124.581 caratteri dopo lo snellimento).

> Questo documento **progetta**: niente di quanto descritto qui è implementato o provato. Sigle: **[Fatto]** = letto alla fonte o nel codice, con la data; **[INF]** = inferenza da verificare; **[Proposta]** = scelta che aspetta il sì.

## 1. Che cosa si ottiene con la 1.4.0

1. **Una porta d'ingresso corta.** La skill `plutonio:orchestratore` passa da circa 17.000–20.000 caratteri a un nucleo di **al massimo 3.000** e una descrizione di **al massimo 300**. Classifica la richiesta (settore, complessità, rischio), sceglie **Quick Lane** (risposta o piccola modifica) o **Full Workflow** (piano, specialisti, revisione), legge **una sola** tabella del settore e chiude con la riga «Usati».
2. **Tabelle per settore generate da `routing.json`.** Un file `references/<settore>.md` per settore (al massimo 2.500 caratteri ciascuno), con i soli componenti pronti su questo PC. Una sola fonte: la tabella che la 1.2.0 scrive già.
3. **Agenti che lavorano davvero.** `plutonio:pianificatore` (sola lettura, solo nel Full, senza copia delle tabelle), `plutonio:revisore` (l'attuale `controllore` rinominato, contesto pulito, legge l'esito delle prove) e **quattro specialisti dello Standard**: `sviluppatore`, `frontend`, `ricercatore`, `debugger`. Ciascuno ha 1–3 skill **precaricate** nel campo `skills:` e niente strumento `Skill`, quindi usa sempre quelle e solo quelle.
4. **La regola corta** `~/.claude/rules/plutonio.md` (al massimo 1.500 caratteri) torna a essere scritta, con la scrittura prudente già esistente. Il nome «Valerio» esce dai testi generati, così valgono su ogni computer.
5. **Standard completato** con un solo avvio, senza doppioni (§4).
6. **La Panoramica prova l'orchestratore giusto.** Oggi la «prova pratica» prova quello dell'app. Proverà entrambi e dirà quale.
7. **Le quattro correzioni viste sul PC il 12 dicembre** (§6).

**Fuori dalla 1.4.0:** gli hook (`plutonio-hooks` H1–H5 e registro d'uso H4: 1.5.0), i plugin di modulo e gli specialisti Avanzati (`designer`, `marketing-seo`, `video`: 1.6.0), il canale firmato della base (1.7.0), l'orchestratore dell'app che legge `routing.json` (punto 3b del piano, §9 V-4).

## 2. Fonti verificate

| Fatto | Fonte |
|---|---|
| Un agente con il campo `skills:` riceve il testo intero di quelle skill all'avvio; senza `Skill` in `tools` non può aprirne altre; una skill elencata che manca viene saltata con un avviso nel registro di debug | code.claude.com/docs/en/sub-agents, verificato il 2026-12-12 (`06` §4.4) [Fatto] |
| Le skill con `disable-model-invocation: true` non si possono precaricare né aprire da Claude: restano comandi `/nome` | stessa pagina, verificato il 2026-12-12 (`06` §4.4) [Fatto] |
| L'elenco delle skill ha lo spazio dell'1% della finestra di contesto; descrizioni tagliate a 1.536 caratteri | code.claude.com/docs/en/skills, verificato il 2026-12-12 (blueprint 1.3.0 §2) [Fatto] |
| `${CLAUDE_SKILL_DIR}` punta alla cartella della skill, quindi la skill può leggere i suoi `references/` | code.claude.com/docs/en/skills, verificato il 2026-12-12 (`06` §5.1) [Fatto] |
| Su NZXT `mattpocock-skills` e `frontend-design` arrivano già da claude.ai (`@synced`); `typescript-lsp`, `document-skills`, `ponytail` sono già installati da Plutonio; `ponytail` ha 3 hook (SessionStart, SubagentStart, UserPromptSubmit) | `after-count-plugin-list.json` di `r13` e base 2.0 (`base_pin` del 2026-12-12) [Fatto] |
| `web-design-guidelines` sta in `vercel-labs/agent-skills` (MIT, commit 18e8440, `rollout` 1.4.0); Context7 è nella base come connettore (`upstash/context7`, MIT, `rollout` 1.4.0) | `app/core/seed/ecosystem-base.json` [Fatto] |
| I nomi esatti degli strumenti di Context7 (`mcp__context7__…`) | **unknown** finché il connettore non è registrato: il generatore li scrive solo se il connettore esiste |

## 3. Il plugin generato [Proposta]

```
plutonio/
  .claude-plugin/plugin.json      versione 1.4.N
  skills/orchestratore/SKILL.md   nucleo ≤ 3.000 caratteri, descrizione ≤ 300
  skills/orchestratore/references/<settore>.md   uno per settore con voci pronte, ≤ 2.500 caratteri
  agents/pianificatore.md         Read, Glob, Grep + plutonio-brain (cerca, leggi, lezioni)
  agents/revisore.md              Read, Glob, Grep; skills: mattpocock-skills:code-review (se presente)
  agents/sviluppatore.md          Read, Glob, Grep, Edit, Write, Bash, PowerShell (+ context7 se c'è)
  agents/frontend.md              come sopra
  agents/ricercatore.md           Read, Glob, Grep, WebSearch, WebFetch, plutonio-brain (+ context7)
  agents/debugger.md              Read, Glob, Grep, Bash, PowerShell, Edit, Write
```

| Agente | Skill precaricate (solo se presenti sul PC) |
|---|---|
| `sviluppatore` | `mattpocock-skills:tdd`, `mattpocock-skills:codebase-design` + regole Ponytail come testo |
| `frontend` | `frontend-design:frontend-design`, `web-design-guidelines` + regole Ponytail come testo |
| `ricercatore` | `mattpocock-skills:research` |
| `debugger` | `mattpocock-skills:diagnosing-bugs`, `mattpocock-skills:tdd` |
| `revisore` | `mattpocock-skills:code-review` |
| `pianificatore` | nessuna |

- **Testi** dalle bozze di `06` §7, con le 4 condizioni d'arresto (distruttivo, sicurezza, effetti esterni, piano sbagliato) e i criteri Q1–Q6 per la Quick Lane. Tutti con `model: inherit`. Descrizioni degli agenti al massimo 200 caratteri.
- **Il generatore controlla prima** che ogni skill elencata esista (plugin acceso o skill personale): se manca, non la scrive e lo dice nella Panoramica. Così un agente non parte mai senza il suo testo senza che tu lo sappia.
- **Ponytail** (MIT, 2.721 caratteri di regole): il testo delle regole entra negli agenti che scrivono codice, con la nota di licenza, senza il plugin e i suoi hook (§9 V-2).
- **Regola corta**: dice che esiste l'orchestratore, quando aprirlo e le 4 condizioni d'arresto. Niente nomi propri.
- **Percorso dedicato nell'installatore** per i plugin che Plutonio genera da sé: si controllano forma, impronte e assenza di codice eseguibile, invece di farli passare dalla verifica pensata per i componenti di terzi (`01-audit-plutonio.md` §6.6 punto 10).
- «Ripara» e «Prepara tutto» tornano a rigenerare plugin e regola quando la base o i componenti pronti cambiano (fine del limite D-55).

## 4. Completamento dello Standard [Proposta]

| Voce | Che cosa fa la 1.4.0 su NZXT |
|---|---|
| `mattpocock-skills` (11 skill apribili da Claude) | **Niente da installare**: arriva già da claude.ai. Gli agenti la usano con lo stesso nome. Se un giorno la spegni su claude.ai, Plutonio lo vede e propone di installarla dalla base |
| `frontend-design` | Come sopra: arriva da claude.ai |
| `web-design-guidelines` | **Si installa** dalla base (`vercel-labs/agent-skills`, solo quella skill), in automatico (D-40, voce della base al commit fissato, senza parti eseguibili nella skill) |
| `typescript-lsp` + programma | Già installati: nessun cambiamento |
| `document-skills` (Word, PDF, Excel, PowerPoint) | Già installato da Plutonio e claude.ai non lo porta: resta. LibreOffice non serve per ora |
| Context7 | **Connettore nuovo, caso A: serve il tuo sì** (§9 V-1) |
| RTK | **Rimandato alla 1.5.0**: ha hook, quindi resta «in attesa» per D-56 finché non c'è il registro degli hook [scostamento dal piano] |
| Git e Node | Già presenti su NZXT: nessuna installazione |

## 5. Prova della Panoramica [Proposta]

La «prova pratica dell'orchestratore» diventa due righe: **«nell'app»** (quella di oggi, Fase 6) e **«in Claude Code»** (controlla che il plugin `plutonio` sia installato e acceso, che la skill sia nell'elenco senza essere tagliata, che le tabelle esistano e che gli agenti passino `claude plugin validate`). La prova «in Claude Code» non avvia Claude e non usa l'abbonamento: la prova vera con le tue richieste è la prova guidata (§7, T-81).

## 6. Correzioni dal PC (12 dicembre)

1. **Plugin di Plutonio senza riga d'installazione** (caso `plutonio-remotion-upgrade`): «Spegni» e «Rimuovi» lo riconoscono dal nome `@plutonio-local` e usano il comando ufficiale, scrivendo il registro.
2. **Plugin di altri marketplace** (caso ECC): «Altro in Claude Code» mostra anche per loro «Togli da Claude Code» (caso B, un sì per voce, con anteprima), con `claude plugin uninstall --scope user`.
3. **`r14 -Step after`** accetta che, disinstallando un plugin, sparisca anche la sua voce in `pluginConfigs`.
4. **Tabella «Installati»**: dopo una rimozione non si riordina sotto il mouse; la riga tolta resta grigia con «Tolto» fino al cambio di schermata.

## 7. Prove (casi di accettazione T-76…T-82)

| Caso | Che cosa prova | Dove |
|---|---|---|
| T-76 (TK-04) | Nucleo dell'orchestratore ≤ 3.000 caratteri, descrizione ≤ 300, ogni tabella ≤ 2.500, regola ≤ 1.500; nessun «Valerio» nei testi generati | cargo |
| T-77 (SK-04) | `skills:` di ogni agente coerente con `routing.json` e con ciò che c'è sul PC; skill mancante non scritta e segnalata | cargo |
| T-78 (AG-01) | Intestazioni degli agenti: pianificatore e revisore solo `Read, Glob, Grep` (+ plutonio-brain per il pianificatore); nessun agente con `Skill`; descrizioni ≤ 200 | cargo |
| T-79 (HK-05 per `plutonio`) | `claude plugin validate --strict` sul plugin generato e installazione in profilo separato con Claude Code vero | cargo con `claude` vero, Linux |
| T-80 | Le quattro correzioni del §6 (spegni/togli senza riga d'installazione, togli plugin di altri marketplace, `pluginConfigs`, tabella stabile) | cargo + e2e |
| T-81 | Prova guidata sul PC, fatta da te in Claude Code: una domanda semplice (Quick Lane), un lavoro in più passi (Full Workflow), un documento. Si guarda se l'orchestratore si apre, quale tabella legge, quali agenti chiama e la riga «Usati» | sul PC, usa l'abbonamento: un sì a parte |
| T-82 | Sul PC: contatore di nuovo (orchestratore nell'elenco e non tagliato), plugin e regola installati, Claude Code cambiato solo per `plutonio`, regola e `web-design-guidelines` (e Context7 se dici sì) | `r14_windows.ps1` |

Prove della piattaforma: `cargo test --workspace --exclude plutonio-desktop`, e2e, schemi, `check_ui_text.py`.

## 8. Script per il PC: `execution/scripts/r14_windows.ps1`

- `-Step update`: come `r13` (installatore precedente conservato, copia di `settings.json`, dati conservati, schema 9).
- Poi «Ripara» nell'app (lo premo io): rigenera il plugin `plutonio` e scrive la regola.
- `-Step after`: plugin `plutonio` 1.4.N installato e valido, regola presente, contatore, `settings.json` cambiato solo dove previsto, dati intatti. Poi riavvii Claude Code e fai la prova guidata (T-81).

Li lanci tu in PowerShell, ciascuno col tuo sì.

## 9. Decisioni per Valerio prima del codice

- **V-1. Context7** [consigliata: sì]. È un connettore gratuito che dà documentazione aggiornata delle librerie di programmazione agli agenti `sviluppatore`, `frontend` e `ricercatore`. È un connettore nuovo, quindi caso A: si aggiunge in ambito user con `claude mcp add`; manda a un servizio esterno (Upstash) il nome della libreria e la domanda [INF: da verificare alla fonte prima di installarlo]. Senza, gli agenti funzionano lo stesso ma con le sole conoscenze del modello.
- **V-2. Ponytail come testo e plugin spento** [consigliata: sì]. Le regole di Ponytail entrano negli agenti che scrivono codice; il plugin `ponytail` (che oggi ha 3 hook attivi a ogni avvio, a ogni richiesta e a ogni agente) si **spegne** con «Spegni», reversibile. In alternativa resta acceso com'è.
- **V-3. Prova guidata con l'abbonamento** [consigliata: sì, dopo l'aggiornamento]. Tre richieste vere fatte da te in Claude Code, costo dentro l'abbonamento. Senza, la 1.4.0 si chiude solo con le prove automatiche.
- **V-4. Orchestratore dell'app che legge `routing.json` (3b)** [consigliata: non ora]. Si fa dopo aver visto come va quello in Claude Code.

## 10. Ordine di lavoro

1. 1.4.1: documenti (D-60, FR-051…FR-054, NFR-20, T-76…T-82; `architecture/generation-rules.md` con la forma dei testi generati).
2. 1.4.2: generatore nuovo in `bridge.rs` (nucleo, `references/` da `routing.json`, agenti, regola), T-76…T-78.
3. 1.4.3: percorso dedicato nell'installatore, T-79 con `claude` vero.
4. 1.4.4: Standard completato in «Prepara tutto» e «Ripara» (web-design-guidelines; Context7 solo col tuo sì), prova della Panoramica a due righe.
5. 1.4.5: le correzioni del §6, T-80.
6. 1.4.6: versione 1.4.0, `r14_windows.ps1`, esiti, PR (unione col tuo sì).
7. Sul PC: build, `-Step update`, «Ripara», `-Step after` (T-82), riavvio di Claude Code, prova guidata (T-81).

## 11. Rischi

- **Prima prova vera di un orchestratore di Plutonio in Claude Code:** Claude potrebbe non aprirlo da solo o leggere la tabella sbagliata. È proprio il motivo degli hook della 1.5.0; la prova guidata lo misura.
- **Le skill precaricate pesano a ogni avvio dell'agente** (non nella sessione principale): restano al massimo 2–3 per agente.
- **Dipendenza da claude.ai** per `mattpocock-skills` e `frontend-design`: se li spegni lì, gli agenti perdono quel testo. Il generatore lo vede e lo segnala, e Plutonio propone l'installazione dalla base.
- **Il contatore resta rosso** finché restano accesi i plugin pesanti di claude.ai (small-business 34.090 caratteri): l'orchestratore corto entra comunque, perché Claude Code taglia per prime le skill meno usate [INF: da controllare nella prova].

## 12. Ritorno indietro

Reinstallare la 1.3.0 (resta in `.tmp\r14\rollback`), che rigenera il plugin 1.0.9 com'era; la regola si toglie da Quick Setup («Non installarlo» su «Plutonio in Claude Code»); Context7 si toglie con `claude mcp remove` (caso B); Ponytail si riaccende con «Riaccendi». Nessuna migrazione: lo schema resta il 9.
