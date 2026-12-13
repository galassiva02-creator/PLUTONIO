# Blueprint di Plutonio 1.6.0 — Moduli Avanzati (primo gruppo: Design e Web)

**Versione:** 0.1 · **Data:** 2026-12-12 · **Stato:** APPROVATO da Valerio il 2026-12-12 23:21 UTC (D-62), con le scelte consigliate V-1 e V-2.
**Origine:** passo 6 del piano `nuova-architettura/12-piano-di-implementazione.md` («Moduli Avanzati e hook H6–H11: 1.6.0, poi 1.6.x per modulo»), approvato il 2026-12-12 (risposta 6). Valgono la risposta 14 del registro `nuova-architettura/approvazioni-valerio.md` (moduli come plugin generati da Plutonio con riconfezionamento; prova a tre per il browser; Impeccable e security-guidance con hook solo per progetto e dopo una prova su Windows), le risposte sui servizi (Hostinger free, ElevenLabs a pagamento, Figma free; n8n, Expo e Supabase solo scheda), la scelta del 2026-12-12 16:34 UTC (Misura dopo la 1.7.0; H6–H11 scritti ma **spenti**), D-54, D-40 (caso A e caso B), D-61.
**Materiale letto (2026-12-12):** `05-pacchetto-avanzato.md` §1, §2, §7, §8, §9; `12-piano-di-implementazione.md` passo 6; `07-sistema-hook.md` §5.2; la base `app/core/seed/ecosystem-base.json` (37 voci AVANZATO con il campo `module`); gli esiti della 1.5.0 (`docs/release-1.5-results.md`).

> Questo documento **progetta**: niente di quanto descritto qui è implementato. Sigle: **[Fatto]** = letto alla fonte, nel codice o misurato, con la data; **[INF]** = inferenza da verificare; **[Proposta]** = scelta che aspetta il sì.

## 1. Che cosa si ottiene con la 1.6.0

1. **I moduli diventano veri:** una nuova sezione **Moduli** in Plutonio mostra i sette moduli Avanzati, che cosa contengono, quanto pesano e dove sono accesi. Ogni modulo si accende e si spegne **intero**, per tutto Claude Code oppure **per un solo progetto**, senza toccare lo Standard.
2. **Un plugin generato per modulo** (`plutonio-mod-<nome>`): lo specialista del settore e un «kit», cioè una sola skill che contiene, come testi di riferimento, le skill scelte dai pacchetti grandi (**riconfezionamento**). Così un modulo acceso aggiunge **una** descrizione all'elenco invece di dieci o venti.
3. **Il primo modulo pronto è `Design e Web`**: specialista `plutonio:designer`, kit con 5 skill di Emil Kowalski e `react-best-practices`, `canvas-design`, il browser scelto dalla prova a tre, Figma e Hostinger (già collegati), Impeccable **solo per progetto**.
4. **Hook di terzi solo per progetto:** Impeccable e security-guidance (oggi spenti) si possono accendere in un solo progetto, dopo una prova su Windows.
5. **Hook avanzati H6–H11** di Plutonio scritti, provati e registrati, ma **spenti**: si accendono uno per uno solo dopo la Misura, col tuo sì.

**Fuori dalla 1.6.0** (arrivano nelle 1.6.x, uno o due moduli per volta, ognuna col suo blueprint corto): `Sviluppo` e `Sicurezza` (1.6.1), `Marketing e SEO` (1.6.2), `Video e Audio` (1.6.3), `Ricerca e Dati` (1.6.4). Il modulo `Automazioni` resta con le sole automazioni dell'app, perché n8n non lo usi. Il catalogo SPECIALISTICO resta «solo scheda». Più computer e guida: 1.7.0. La Misura con l'abbonamento: dopo la 1.7.0.

## 2. Fonti verificate

| Fatto | Fonte |
|---|---|
| `claude plugin enable` e `disable` accettano `--scope user|project|local` | `claude plugin enable --help`, Claude Code 2.1.346, 2026-12-12 [Fatto] |
| **Accensione per progetto provata:** plugin installato in ambito `user` e spento; `claude plugin enable … --scope local` lanciato dalla cartella del progetto scrive solo `<progetto>/.claude/settings.local.json` (`enabledPlugins: true`); dentro il progetto il plugin risulta acceso, fuori resta spento; `.gitignore` non viene toccato | prova in profilo separato (`CLAUDE_CONFIG_DIR`), Claude Code 2.1.346, 2026-12-12 [Fatto] |
| Eventi per H6–H11 esistono: `Stop` (senza filtro; può chiedere di continuare), `SubagentStart`/`SubagentStop` (filtro sul tipo di agente, anche `^plutonio:`), `Notification`, `ConfigChange` (filtro sulla fonte), `InstructionsLoaded`, `PostToolUseFailure` (filtro sullo strumento); testo aggiunto al massimo 10.000 caratteri | code.claude.com/docs/en/hooks, 2026-12-12 [Fatto] |
| Pesi misurati sui file al commit fissato: **Impeccable 27 skill, 12.793 caratteri** (il documento 05 stimava 190: era sbagliato); Emil Kowalski 22 skill, 9.647; UI UX Pro Max 13 skill, 4.849; `canvas-design` 289; `react-best-practices` 329; security-guidance 0 (solo hook) | base, campo `weight`, misurato sul PC con `r12 -Step pin`, 2026-12-12 [Fatto] |
| Licenze: Emil Kowalski MIT, `react-best-practices` MIT, Impeccable Apache-2.0, UI UX Pro Max MIT; **`canvas-design` senza licenza leggibile** (`unknown`), quindi non si riconfeziona | base, 2026-12-12 [Fatto] |
| Impeccable: 3 hook in forma shell (`SessionStart`, `PostToolUse` su `Edit|Write`, `Stop`), telemetria accesa di serie, rete sì; sul PC il suo avvio dura 175 ms | base e `r15`, 2026-12-12 [Fatto] |
| UI UX Pro Max contiene script Python e Node e dichiara due connettori con `@latest` (Chrome DevTools e Playwright) | base, 2026-12-12 [Fatto] |
| Oggi su NZXT l'elenco delle skill è **rosso: 123.368 caratteri, 294 skill**, quasi tutti dai plugin di claude.ai (che Plutonio non può spegnere) | `r14 -Step after`, 2026-12-12 [Fatto] |
| Una skill legge i suoi file di riferimento solo quando servono; `skillOverrides` non vale per le skill dei plugin | code.claude.com/docs/en/skills, letto per il documento 05 [Fatto] |

**Conseguenze sul progetto.** L'accensione per progetto si fa con il comando ufficiale, dalla cartella del progetto già registrata in Plutonio (`project.root_path`), e cambia un solo file del progetto, con copia prima. Impeccable pesa molto più del previsto: si accende **solo per progetto** e il contatore lo mostra prima. Finché i plugin di claude.ai restano accesi, un modulo acceso fa crescere un elenco già rosso: Plutonio lo dice chiaramente.

## 3. Come funziona un modulo [Proposta, forma già approvata con la risposta 14]

### 3.1 Il plugin di modulo
- Generato da Plutonio nel marketplace `plutonio-local`, **solo testo**, nessun programma, nessun hook. Nome `plutonio-mod-<id>` (es. `plutonio-mod-design-web`).
- Dentro: lo **specialista** (`agents/<ruolo>.md`, con `skills:` che precarica il kit), il **kit** (`skills/kit-<id>/SKILL.md`, descrizione ≤ 300 caratteri, e `references/` con i testi scelti), la **tabella di settore** letta dall'orchestratore (`references/<settore>.md`, da `routing.json`).
- Si installa **spento** in ambito `user` la prima volta che accendi il modulo; poi si accende e si spegne con `claude plugin enable/disable`.

### 3.2 Il riconfezionamento
- Plutonio copia solo le skill scelte, dal commit fissato e verificato, **solo testi** (nessuno script: D-54/G-03), **solo con una licenza che lo permette** (MIT, Apache-2.0, CC BY-SA con la stessa licenza). Senza file di licenza non si riconfeziona.
- Ogni testo porta in testa la provenienza (repository, commit, licenza, autore); il kit ha un file `LICENSES.md` con le note richieste.
- Bersaglio: **un modulo acceso aggiunge ≤ 1.500 caratteri** all'elenco (prova SK-01: peso dichiarato = peso misurato).
- I plugin di terzi con script, hook o connettori **non** si riconfezionano: restano il plugin dell'autore, a commit fissato, acceso solo dove serve.

### 3.3 Accendere e spegnere
| Azione | Che cosa fa Plutonio | Consenso |
|---|---|---|
| Accendi per tutto Claude Code | `claude plugin enable` del plugin di modulo e dei plugin di terzi del modulo già approvati; ricalcola il contatore; aggiorna le righe di H1 | nessuno nuovo (reversibile) |
| Accendi in un progetto | sceglie un progetto con cartella; copia di `<progetto>/.claude/settings.local.json` se esiste; `claude plugin enable … --scope local` lanciato da quella cartella | nessuno nuovo (reversibile) |
| Spegni | `claude plugin disable` nello stesso ambito | nessuno |
| Prima installazione di un plugin, connettore o programma **nuovo** fuori dalla base | importa, verifica, poi installa | **caso A**: un sì per voce, con «che cos'è e che cosa aggiunge» |
| Hook di terzi | inventario della 1.5.0: si accetta il plugin intero, per impronta | sì nella scheda Hook |
| Togli | `claude plugin uninstall` / `claude mcp remove`, con copia | **caso B** |

Prima di accendere, Plutonio mostra: «Questo modulo aggiunge N caratteri all'elenco; oggi sei a M». Su 200.000 token consiglia **un modulo per progetto**.

## 4. Il modulo `Design e Web` [Proposta]

| Pezzo | Forma | Peso sull'elenco | Note |
|---|---|---|---|
| `plutonio:designer` | agente nel plugin di modulo | descrizione corta dell'agente | lavora con la corsia di settore `design` di `routing.json` |
| `kit-design-web` | skill-contenitore | ≤ 300 | dentro: `emil-design-eng`, `animate`, `animation-performance`, `break-ui`, `mobile-native` (Emil Kowalski, MIT, `8191efe`) e `react-best-practices` (Vercel, MIT, `18e8440`) |
| `canvas-design` | skill com'è (già installata, spenta) | 289 | non riconfezionata: licenza sconosciuta |
| Browser | il titolare scelto dalla prova a tre (§6) | 0 (connettore) | versione fissata, profilo isolato |
| Figma, Hostinger | connettori già collegati | 0 | Figma free: circa 6 chiamate al mese; Hostinger può cambiare domini e DNS: ogni azione che scrive resta dietro la conferma di Claude Code |
| Impeccable | plugin dell'autore, **solo per progetto** | 12.793 nel progetto dove è acceso | 3 hook, telemetria da spegnere (variabile da verificare alla fonte prima del codice), prova su Windows prima (§6) |

- **Bilancio:** acceso per tutto Claude Code ≈ **600 caratteri** (kit + `canvas-design` + agente) [INF fino alla prova SK-01]; con Impeccable nel suo progetto, +12.793.
- **Doppioni con claude.ai:** il plugin `skills-main` di claude.ai porta già circa 20 skill di Emil Kowalski. Il kit non le duplica nell'elenco (sono riferimenti, non skill), ma `skills-main` continua a pesare finché resta acceso su claude.ai: la scheda Moduli lo segnala e ti suggerisce di spegnerlo lì.
- **Lo specialista dello Standard** `plutonio:frontend` riceve il kit quando il modulo è acceso (riga nella tabella di settore).

## 5. Hook avanzati H6–H11, spenti [Proposta, «spenti» già deciso]

| Hook | Evento | Che cosa fa (sempre `plutonio-hook.exe`, niente rete, niente processi, mai `allow`) |
|---|---|---|
| H6 `verifica-fine` | `Stop` | se esiste un piano su file con passi aperti, ricorda **una volta** le verifiche mancanti; altrimenti tace |
| H7 `controllo-agenti` | `SubagentStart`/`SubagentStop` su `^plutonio:` | all'avvio dello specialista, stato reale in ≤ 400 caratteri; alla fine, controlla che l'esito del revisore abbia la forma prevista |
| H8 `qualità-dopo-modifica` | `PostToolUse` su `Edit|Write` | **solo testo**: ricorda il formattatore o il linter del progetto se dichiarato; non avvia programmi (avviarli sarebbe un processo esterno: fuori da questa versione) |
| H9 `avviso` | `Notification` | riga nel registro locale; nessun suono né finestra in questa versione |
| H10 `guardia-configurazione` | `ConfigChange`, `InstructionsLoaded` | solo registro: annota quale fonte di configurazione è cambiata (nomi, mai valori) |
| H11 `errori-strumenti` | `PostToolUseFailure` su `Bash|PowerShell` | se l'errore dice che un programma della base manca su questo PC, lo dice in una riga |

Tutti nel registro `hooks-registry.json` con `enabled: false`, visibili nella scheda Hook con l'interruttore. Nessuno si accende in automatico.

## 6. Prove sul PC prima di fissare le scelte (gratuite)

- **Prova a tre del browser** (autorizzata con la risposta 14): Playwright MCP, Chrome DevTools MCP e agent-browser, ognuno alla versione fissata, in un profilo separato. Si misura **senza modello**: si avvia, quanti strumenti espone, quanto pesa, parte da Windows in modo isolato. Vince il primo che passa tutto, a parità Playwright (totale più alto nel documento 03). La prova con Claude al lavoro, che userebbe l'abbonamento, si fa nella Misura.
- **Prova di Impeccable su Windows:** in un progetto di prova, acceso solo lì, `claude --init-only` (senza modello): i suoi hook partono, quanto durano, che cosa scrivono, se la telemetria resta spenta.
- **Prova di security-guidance su Windows:** stessa forma; il primo avvio installa un pacchetto con `pip` (fino a 180 s): si misura e lo vedi prima di accenderlo in un progetto vero.

## 7. Prove

| Caso | Che cosa prova | Dove |
|---|---|---|
| T-93 | H6–H11 con ingressi finti: risposta giusta, tetti, silenzio; spenti = uscita immediata; zero rete e processi | cargo |
| T-94 (SK-01) | Plugin di modulo generato: valido con `claude plugin validate`, peso dichiarato = peso misurato, ≤ 1.500 caratteri | cargo con `claude` vero |
| T-95 | Riconfezionamento: solo testi, solo licenze ammesse, provenienza in testa a ogni file, `LICENSES.md`; rifiuta una skill con script o senza licenza | cargo |
| T-96 | Accensione per progetto: installato spento in `user`, acceso con `--scope local` dalla cartella del progetto, spento fuori; copia di `settings.local.json`; ripristino | cargo con `claude` vero |
| T-97 | Accendere e spegnere un modulo **non cambia** lo Standard (plugin `plutonio`, `plutonio-hooks`, regola, `routing.json` dello Standard) | cargo |
| T-98 | Scheda Moduli: peso prima di accendere, avviso quando l'elenco è rosso, doppioni con claude.ai | e2e |
| T-99 | Prova a tre del browser: rapporto con avvio, strumenti, peso | `r16 -Step browser` |
| T-100 | Impeccable e security-guidance su Windows in un progetto di prova: hook partiti, tempi, niente fuori dal progetto | `r16 -Step trial` |
| T-101 | Sul PC: modulo `Design e Web` acceso in un progetto e spento fuori, Standard invariato, H6–H11 presenti e spenti | `r16 -Step after` |

Prove della piattaforma: `cargo test --workspace --exclude plutonio-desktop`, e2e, schemi, `check_ui_text.py`. **Nessuna prova di questa versione usa l'abbonamento.**

## 8. Decisioni per Valerio prima del codice

- **V-1. UI UX Pro Max** [consigliata: «a richiesta», fuori dal modulo per ora]. Il piano lo metteva nel modulo con la sola skill principale. Misurato: ha script Python e Node e porta due connettori a versione non fissata (`@latest`), che le nostre regole non accettano. Proposta: resta nel catalogo come voce che si installa solo quando la chiedi (caso A). In alternativa: dentro il modulo, solo la skill principale, dopo un controllo degli script.
- **V-2. Prova del browser senza modello** [consigliata: sì]. La prova a tre è già approvata; propongo di farla **gratuita** (avvio, strumenti, peso, isolamento) e di rimandare alla Misura la parte con Claude al lavoro. In alternativa: anche una prova breve con Claude (3 compiti per browser), con l'abbonamento, sotto 1 $.

Già decise e non richieste di nuovo: moduli come plugin generati e riconfezionamento, Impeccable e security-guidance solo per progetto dopo la prova su Windows, prova a tre del browser (risposta 14); H6–H11 spenti fino alla Misura (12 dicembre 16:34 UTC); servizi usati (Figma free, Hostinger free, niente n8n, Expo, Supabase).

## 9. Ordine di lavoro

1. 1.6.1: documenti (D-62, FR-059…FR-062, NFR-22, T-93…T-101, `CLAUDE.md`, `security-model.md`).
2. 1.6.2: H6–H11 in `app/hook`, registro con `enabled: false`, T-93.
3. 1.6.3: generatore dei plugin di modulo e del kit (riconfezionamento), T-94, T-95.
4. 1.6.4: accensione per progetto e per tutto Claude Code, sezione Moduli nell'interfaccia, contatore prima di accendere, T-96, T-97, T-98.
5. 1.6.5: contenuto di `Design e Web`; `r16_windows.ps1 -Step browser|trial` (prove gratuite sul PC); poi il titolare del browser nella base.
6. 1.6.6: versione 1.6.0, `r16 -Step update|after`, esiti, PR (unione col tuo sì).
7. Sul PC: `-Step browser` e `-Step trial` (prima del 1.6.5 definitivo), poi build, `-Step update`, «Ripara» (lo premo io), accensione di `Design e Web` in un progetto di prova, `-Step after` (T-101).

## 10. Rischi

- **Il riconfezionamento non è mai stato provato:** Claude potrebbe usare peggio un testo letto come riferimento che una skill scelta per descrizione [INF]. Si misura nella Misura; se peggiora, il kit torna a skill separate per quel modulo.
- **L'elenco è già rosso** per i plugin di claude.ai: accendere un modulo per tutto Claude Code peggiora la scelta automatica delle skill. Per questo il consiglio di serie è «per progetto».
- **Hook di terzi** (Impeccable, security-guidance) eseguono codice dell'autore a ogni evento: solo per progetto, dopo la prova, accettati per impronta nella scheda Hook.
- **File del progetto:** l'accensione per progetto cambia `<progetto>/.claude/settings.local.json`; Plutonio ne fa una copia prima e non tocca altro. Se il progetto è condiviso con Git, quel file non va caricato [INF: Claude Code non lo aggiunge da solo a `.gitignore`, visto nella prova]: la scheda lo ricorda.
- **Licenze:** solo testi con licenza che lo permette, provenienza scritta; CC BY-SA (Trail of Bits, 1.6.1) obbliga alla stessa licenza per il kit che lo contiene.

## 11. Ritorno indietro

«Spegni» sul modulo (subito, nello stesso ambito); copia di `settings.local.json` per il progetto; disinstallazione del plugin di modulo con caso B; interruttore del singolo hook; reinstallare la 1.5.0, che resta in `.tmp\r16\rollback`. Nessuna migrazione del database prevista [INF: lo stato dei moduli per progetto va in un file della cartella dati, come il registro degli hook].
