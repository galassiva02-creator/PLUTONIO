# Blueprint di Plutonio 1.5.0 — Hook di Plutonio e registro degli hook

**Versione:** 0.1 · **Data:** 2026-12-12 · **Stato:** APPROVATO da Valerio il 2026-12-12 19:41 UTC (D-61), con le scelte consigliate V-1 e V-2.
**Origine:** passo 4 del piano `nuova-architettura/12-piano-di-implementazione.md` («Passo 4 — `plutonio-hooks` Standard e registro»), approvato il 2026-12-12 (risposta 6). Valgono D-54 (regola sugli hook, sostituisce G-03), D-56 (plugin della base con hook «in attesa» fino al registro di questa versione), D-40 (caso A e caso B), le risposte 10, 11, 12 e 14 del registro `nuova-architettura/approvazioni-valerio.md` (custode «medio», regole di permesso, registro d'uso solo nomi, riassunti in locale) e la scelta del 2026-12-12 16:34 UTC (Misura dopo la 1.7.0; H6–H11 nella 1.6.0 scritti ma spenti).
**Materiale letto (2026-12-12):** `07-sistema-hook.md` §5, §6, §8, §11, §14; `12-piano-di-implementazione.md` passo 4; `04-pacchetto-standard.md` §4.9 (RTK); `architecture/schemas/routing.schema.json`; le misure `r15` sul PC NZXT (§2); gli esiti della 1.4.0 (`docs/release-1.4-results.md`, T-81 e T-82).

> Questo documento **progetta**: niente di quanto descritto qui è implementato. Sigle: **[Fatto]** = letto alla fonte, nel codice o misurato sul PC, con la data; **[INF]** = inferenza da verificare; **[Proposta]** = scelta che aspetta il sì.

## 1. Che cosa si ottiene con la 1.5.0

1. **Cinque hook di Plutonio, sempre gli stessi, tutti in un posto** (plugin generato `plutonio-hooks`, eseguiti da un solo programma `plutonio-hook.exe`):
   - **H1 `avvio`**: all'inizio di ogni sessione dice a Claude, in poche righe, se Plutonio è a posto e quali moduli sono accesi;
   - **H2 `custode`**: chiede conferma prima che Claude tocchi i file di Plutonio o lanci comandi che cancellano senza ritorno o mandano fuori; non concede mai permessi;
   - **H3 `memoria-compattazione`**: quando la conversazione viene riassunta, fa conservare il piano e le decisioni, e li rimette dopo;
   - **H4 `registro-uso`**: annota in locale **solo i nomi** delle skill, degli agenti e dei connettori usati;
   - **H5 `indizio-richiesta`**: a ogni richiesta confronta il testo con `routing.json` e, se il segnale è netto, aggiunge 1–3 righe (settore, corsia, componenti); altrimenti tace.
2. **Un registro degli hook** (`hooks-registry.json`, con schema) e una **scheda «Hook» nella Panoramica**: interruttore per ogni hook di Plutonio, ultimo esito, e l'**inventario degli hook degli altri plugin** («All'avvio: N hook, di cui M di Plutonio»), con che cosa eseguono e quanto pesano.
3. **Accettazione per plugin degli hook di terzi** (fine dello stato «in attesa» del D-56): ogni plugin con hook va accettato o spento da te, uno per uno.
4. **Regole di permesso** in `~/.claude/settings.json` già approvate (risposta 11): `deny` su `~/.ssh/**` e `~/.aws/**`, `ask` su `git push`, scritte con copia del file e ripristino.
5. **Domande all'inizio dei lavori lunghi** (tua richiesta del 12 dicembre, §6): nella strada lunga (Full Workflow), prima del piano, l'orchestratore ti fa alcune domande con la skill `grilling` di Matt Pocock (la stessa di `grill-me`, già presente da claude.ai).
6. **RTK** (filtro dei comandi del terminale), se dici sì (§9, V-1).

**Fuori dalla 1.5.0:** gli hook Avanzati H6–H11 (1.6.0, spenti), i moduli Avanzati e gli hook per progetto di Impeccable e security-guidance (1.6.0, risposta 14), il canale firmato e Vale-Lab (1.7.0), la Misura con l'abbonamento (dopo la 1.7.0).

## 2. Fonti verificate e misure sul PC

| Fatto | Fonte |
|---|---|
| Forma exec degli hook (`command` + `args`, senza shell); su Windows serve un `.exe` vero | code.claude.com/docs/en/hooks, verificato il 2026-12-12 [Fatto] |
| `if` usa la sintassi delle regole di permesso, una sola regola per gestore; `//` = percorso assoluto, `~/` = cartella dell'utente | code.claude.com/docs/en/hooks e /permissions, 2026-12-12 [Fatto] |
| `onFailure: "block"` (da 2.1.295); `permissionDecision` allow/deny/ask/defer; `additionalContext` oltre 10.000 caratteri finisce in un file | code.claude.com/docs/en/hooks, 2026-12-12 [Fatto] |
| `claude --init-only` fa partire gli hook d'avvio senza conversazione, quindi senza modello | code.claude.com/docs/en/cli-reference, 2026-12-12 [Fatto] |
| **Un `.exe` in forma exec, da un percorso con spazi, parte 5 volte su 5**; durata dell'hook **29 ms**, contro **494 ms** di un hook che avvia PowerShell | `r15 -Step measure` su NZXT, 2026-12-12 19:12 UTC, Claude Code 2.1.346 [Fatto] |
| **Il campo della skill nello strumento `Skill` si chiama `skill`** (valore `plutonio:orchestratore`) | `r15 -Step session`, 2026-12-12 [Fatto] |
| **I filtri `if` con percorso assoluto (`Write(//k/...)`) e con `~/` scattano** e il diniego impedisce davvero la scrittura | `r15 -Step session`, 2026-12-12 (2 casi su 2, file non scritti) [Fatto] |
| Oggi nel Claude Code vero: **17 hook da 48 plugin**; all'avvio 4 hook di terzi per **2,3 s** in tutto: security-guidance 1.148 ms, gstack 273 ms, impeccable 175 ms, superpowers 153 ms; superpowers aggiunge **3.405 caratteri** al contesto | `vero-avvio.log` di `r15`, 2026-12-12 [Fatto] |
| Un `hooks.json` con BOM viene rifiutato («Unrecognized token») | primo giro di `r15`, 2026-12-12 [Fatto] |
| RTK: licenza Apache-2.0 + BUSL-1.1 (uso personale gratuito; `rtk-oss` solo Apache); telemetria spenta di serie; `winget install rtk-ai.rtk`; `rtk init -g` registra un hook che **riscrive** i comandi del terminale | github.com/rtk-ai/rtk (README e LICENSE), letto il 2026-12-12 [Fatto] |
| Comportamento a sessione aperta quando il plugin viene rigenerato | **non misurato** [INF: vale dalla sessione dopo]; l'interruttore del §3.2 funziona comunque subito |

**Conseguenze sul progetto.** Il programma è un `.exe` Rust (veloce, niente shell). Il custode può **bloccare in caso di guasto solo sui file di Plutonio**, come approvato (risposta 11), perché i filtri sui percorsi assoluti funzionano. H4 legge `tool_input.skill`. I file JSON per Claude Code si scrivono sempre **senza BOM**.

## 3. Il programma e il plugin [Proposta]

### 3.1 `plutonio-hook.exe` (nuovo crate `app/hook`)

- Sta accanto all'app, come `plutonio-mcp.exe`; `build_windows.ps1` lo mette nell'installatore con l'impronta controllata.
- Lo avvia **Claude Code**, non Plutonio (da chiarire in `CLAUDE.md`, che oggi dice «nessun processo esterno oltre a `claude`»).
- Uso: `plutonio-hook.exe run <H1…H5> [--data <cartella dati>]`. Legge l'evento da stdin, risponde con **uscita 0** e un JSON oppure niente. Mai uscita 2, mai testo prima del JSON.
- **Niente rete, nessun processo avviato, nessun modello.** Legge solo `hooks-state.json`, `routing.json`, il file di stato dell'app e l'evento; scrive solo nella cartella dati di Plutonio (registro e stato di sessione).
- **Mai `allow`**: una prova automatica genera mille ingressi finti e controlla che la parola `allow` non esca mai.
- Errore interno qualsiasi = uscita 0 senza testo + una riga `errore` nel registro (fail-open), tranne i gestori di H2 sui file di Plutonio (§3.3).
- Obiettivo: decisione in meno di 50 ms (misurato sul PC: l'avvio del solo `.exe` costa circa 30 ms).

### 3.2 Il plugin generato `plutonio-hooks`

```
plutonio-hooks/
  .claude-plugin/plugin.json   versione 1.5.N
  hooks/hooks.json             generato dal registro, senza BOM
```

- Nel marketplace locale `plutonio-local`, ambito user, **separato** da `plutonio`: spegnere gli hook non spegne l'orchestratore.
- Nessuno script: ogni voce chiama `plutonio-hook.exe` con percorso assoluto in forma exec. È l'unica eccezione nominata dal D-54.
- **Tre livelli di spegnimento:** (1) interruttore del singolo hook nella Panoramica, che scrive `hooks-state.json` (subito, anche a sessione aperta); (2) Plutonio rigenera il plugin senza la voce (dalla sessione dopo); (3) «Spegni» sul plugin intero (`claude plugin disable plutonio-hooks`). Emergenza: `disableAllHooks` o `--safe-mode` di Claude Code.
- «Ripara» e «Prepara tutto» lo generano e lo installano (D-40, è nella base dalla 1.5.0); il disinstallatore di Plutonio lo toglie.

### 3.3 I cinque hook

| Hook | Evento e filtro | Che cosa fa | Tetto | Timeout |
|---|---|---|---|---|
| H1 `avvio` | `SessionStart` `startup\|resume\|clear\|compact` | Fatti dal file di stato dell'app: orchestratore presente, moduli accesi, problemi aperti, «usa `plutonio:orchestratore` per i lavori». Su `compact` solo una riga | 1.200 caratteri | 5 s |
| H2 `custode` | `PreToolUse`, un gestore per ogni regola `if` (§4) | `ask` sui file di Plutonio e sui comandi pericolosi; `deny` solo su cancellazione del database del Second Brain e su «scarica ed esegui» | 0 caratteri salvo quando interviene | 5 s |
| H3 `memoria-compattazione` | `PreCompact` + `PostCompact` + `SessionStart` `compact` | Prima: 5–6 righe di istruzioni per il riassunto. Dopo: salva in locale lo stato essenziale (scade dopo 7 giorni, mai nel Second Brain senza il tuo sì). Alla ripartenza: lo rimette | 600 caratteri | 5 s |
| H4 `registro-uso` | `PostToolUse` `Skill\|Agent\|mcp__.*`, `async` | Una riga per `tool_use_id`: ora, sessione, tipo, **nome** (`tool_input.skill`, `subagent_type`, nome dello strumento). Mai testi | 0 caratteri | — |
| H5 `indizio-richiesta` | `UserPromptSubmit` | Confronta la richiesta con gli `hint_terms` di `routing.json` (settori e regole di rischio). Se la corrispondenza è netta: «Settore probabile: …; corsia: …; usa: …» con nomi completi. Tace se la richiesta comincia con `/`, è corta, o l'indizio è uguale al turno prima | 300 caratteri | 3 s |

Il registro locale è un file a righe al giorno nella cartella dati (`hooks-log/AAAA-MM-GG.jsonl`), orari UTC, campi `ts, hook_id, event, session_id, outcome, ms, detail` (solo nomi e identificativo della regola), rotazione a 30 giorni. Mai testo delle richieste, contenuti dei file o comandi interi.

## 4. Il custode H2: che cosa protegge [Proposta, livello «medio» già approvato]

**Sui file di Plutonio (bloccano in caso di guasto, `onFailure: "block"`):**
- `Edit|Write|NotebookEdit` su `~/.claude/rules/plutonio.md` e sulla cartella dati di Plutonio (`//c/Users/<utente>/AppData/Local/dev.plutonio.app/data/**`, che contiene i plugin generati, il marketplace locale e il Second Brain). Il percorso lo scrive l'app al momento della generazione.
- Effetto pratico: se il programma manca o è rotto, Claude non può cambiare quei file finché non si ripara; tutto il resto del lavoro continua.

**Comandi del terminale (lasciano passare in caso di guasto):**
- `Bash` e `PowerShell` con cancellazioni (`rm -rf`, `Remove-Item -Recurse`, `del /s`), riscritture della storia (`git push --force`, `git reset --hard`), «scarica ed esegui» (`curl … | sh`, `iwr … | iex`). Il programma legge il comando e decide `ask` o `deny`; se nomina un file di Plutonio chiede sempre conferma.
- Elenco completo dei casi nella prova S-01: **100%** dei casi pericolosi intercettati, **al massimo 2%** di falsi allarmi su 200 comandi normali.

**Limite dichiarato:** un filtro `if` è una protezione «migliore possibile», non una barriera. La protezione vera resta nei permessi di Claude Code e nelle regole di permesso del §1 punto 4.

## 5. Registro e inventario [Proposta]

- **`hooks-registry.json`** (schema nuovo `architecture/schemas/hooks-registry.schema.json`): una scheda per hook con i 14 campi di `07` §6.3 (id, nome, descrizione, evento, funzione, priorità, pacchetto, dipendenze, permessi, stato, versione, provenienza, verifica, disattivazione) più `timeout_s`, `async`, `on_failure`. Fonte unica: da qui nascono `hooks.json` e la scheda nella Panoramica. H6–H11 vi entreranno nella 1.6.0 come `spento`.
- **Inventario dei terzi:** per ogni plugin installato Plutonio legge il suo `hooks/hooks.json` (o la chiave `hooks` del manifest): evento, filtro, tipo, che cosa esegue (programma e argomenti, mai valori di variabili). La Panoramica mostra per ogni evento quanti hook scattano e di chi sono, e per ogni plugin il «peso» noto (righe di debug dell'ultima misura). Un hook nuovo o cambiato rispetto all'ultima volta diventa una segnalazione.
- **Accettazione per plugin** (fine del D-56): ogni plugin con hook ha «Accetta» oppure «Spegni». Finché non lo accetti, la Panoramica lo mostra come «da decidere» e «Ripara» non lo installa né lo aggiorna. Le voci della base con hook restano «in attesa» finché non le accetti tu.

## 6. Domande all'inizio dei lavori lunghi (`grilling`) [Proposta]

- **Quando:** solo nella strada lunga (Full Workflow) e solo se il lavoro ha più di 5 passi o lo chiedi tu («fammi le domande»). Nella corsia rapida mai.
- **Come:** l'orchestratore apre `mattpocock-skills:grilling` **nella sessione principale** (un agente non può farti domande direttamente), ti fa **al massimo 5 domande, una per volta**, su scopo, vincoli, cosa è fuori, criteri di riuscita e rischi; poi passa le risposte al `pianificatore`. Puoi saltare con «vai».
- **Dati:** in `routing.json`, `lanes.full` riceve un campo nuovo `grilling` (`skill`, `max_questions` 5, `when`); il testo del nucleo dell'orchestratore cresce di circa 250 caratteri (oggi 2.675 su 3.000).
- **Se `grilling` manca** (per esempio la spegni su claude.ai): l'orchestratore fa lui le stesse domande, al massimo 3, come oggi.
- Più avanti (dopo la 1.6.0) le stesse domande serviranno anche a scegliere quali hook Avanzati accendere per quel progetto, come chiedevi.

## 7. Altre correzioni

- La Panoramica rifà il controllo rapido quando cambia la versione di Plutonio o di un plugin generato (oggi aspetta 60 minuti; parte già fatta nella 1.3.0, completare per `plutonio-hooks`).
- `r15_windows.ps1` diventa lo script della versione (§8).

## 8. Prove

| Caso | Che cosa prova | Dove |
|---|---|---|
| T-83 (HK-01…HK-05) | Ogni hook con ingressi finti: risposta giusta, tetto rispettato, silenzio quando deve tacere; zero chiamate al modello | cargo |
| T-84 (HK-06, HK-07) | Interruttore: hook spento = uscita immediata senza testo; `hooks.json` generato dal registro, senza BOM, valido con `claude plugin validate --strict` e installato in profilo separato con Claude Code vero | cargo con `claude` vero |
| T-85 (S-01) | Custode: 100% dei casi pericolosi, falsi allarmi ≤ 2% su 200 comandi normali; mai `allow` su 1.000 ingressi finti | cargo |
| T-86 (S-02, S-05, S-09) | Il programma non apre rete né processi; il registro non contiene testi, comandi interi o segreti | cargo |
| T-87 (ER-01…ER-03) | Programma mancante, file di stato rotto, evento sconosciuto: lascia passare (tranne file di Plutonio) e la Panoramica lo segnala | cargo + e2e |
| T-88 (RT-03, ME-01, ME-03) | H5 legge `routing.json` e cambia con esso; H3 salva e rimette lo stato, scade dopo 7 giorni | cargo |
| T-89 (S-06) | Inventario: vede un hook di terzi non registrato e uno cambiato; accettazione per plugin; scheda Hook nella Panoramica | cargo + e2e |
| T-90 | Regole di permesso: scritte con copia, solo le tre approvate, ripristino identico | cargo |
| T-91 | `grilling` nel Full Workflow: campo in `routing.json`, testo nel nucleo entro i tetti, ripiego senza la skill | cargo |
| T-92 (PF-01) | Sul PC: `plutonio-hooks` installato, H1 parte con `claude --init-only` (senza modello) in meno di 100 ms, H2 nega una scrittura di prova sui file di Plutonio, `/hooks` mostra `[plugin:plutonio-hooks]`, Claude Code cambiato solo dove previsto | `r15_windows.ps1 -Step after` |

Prove della piattaforma: `cargo test --workspace --exclude plutonio-desktop`, e2e, schemi, `check_ui_text.py`. Nessuna prova di questa versione usa l'abbonamento, tranne la prova guidata facoltativa (§10).

## 9. Decisioni per Valerio prima del codice

- **V-1. RTK** [consigliata: sì]. È nello Standard approvato (risposta 7), ma il suo hook **riscrive** i comandi del terminale prima che Claude legga l'uscita, quindi serve il tuo sì per plugin. Si installa con `winget install rtk-ai.rtk` (gratuito per uso personale, telemetria spenta) e `rtk init -g`, che cambia `~/.claude/settings.json` e aggiunge circa 450 caratteri al `CLAUDE.md` globale: prima Plutonio ne fa una copia. Niente proxy e niente «pipeline». In alternativa: dopo la Misura.
- **V-2. Hook dei plugin di terzi già presenti** [consigliata: togliere superpowers e gstack, spegnere security-guidance e impeccable fino alla 1.6.0]. Superpowers e gstack erano già nell'elenco di ciò che esce (risposta 8) e insieme pesano 3.405 caratteri e quasi mezzo secondo a ogni avvio: toglierli è una rimozione, quindi serve questo sì (caso B, reversibile). Security-guidance (1,1 s a ogni avvio) e impeccable (il suo hook ha fatto ripartire un lavoro nella prova guidata) si **spengono**, reversibile, e tornano nella 1.6.0 solo per progetto (risposta 14). In alternativa: restano accesi e li accetti nella scheda Hook.

Già decise e non richieste di nuovo: custode «medio» con blocco solo sui file di Plutonio e regole di permesso (risposta 11), registro d'uso e riassunti in locale (risposta 12), H5 acceso (piano approvato e tuo messaggio dell'11 dicembre).

## 10. Ordine di lavoro

1. 1.5.1: documenti (D-61, FR-055…FR-058, NFR-21, T-83…T-92; `security-model.md`, `audit-rules.md` con C-02 come voce d'inventario, `CLAUDE.md`).
2. 1.5.2: crate `app/hook` con H1–H5, registro locale, T-83, T-85, T-86, T-88.
3. 1.5.3: registro degli hook, generatore di `plutonio-hooks`, percorso nell'installatore, T-84 con `claude` vero, T-87.
4. 1.5.4: inventario, accettazione per plugin, scheda Hook nella Panoramica, regole di permesso, T-89, T-90.
5. 1.5.5: `grilling` nel Full Workflow, T-91; RTK se V-1 sì.
6. 1.5.6: versione 1.5.0, `build_windows.ps1` con `plutonio-hook.exe`, `r15_windows.ps1 -Step update|after`, esiti, PR (unione col tuo sì).
7. Sul PC: build, `-Step update`, «Ripara» (lo premo io), scelte V-2 nella scheda Hook, riavvio di Claude Code, `-Step after` (T-92). Facoltativa: una prova guidata breve con l'abbonamento, solo col tuo sì a parte.

## 11. Rischi

- **Il programma gira con i tuoi permessi:** un nostro errore può fare danni. Si riduce con un programma piccolo, senza rete né processi, che scrive solo nella cartella dati di Plutonio, e con le prove T-85/T-86.
- **Falsa sicurezza del custode** (le modifiche via terminale non passano da `Edit|Write`) e **falsi allarmi** che abituano a dire sempre sì: tetto 2% nella prova S-01, e il custode chiede conferma, non decide al posto tuo.
- **H5 può spingere verso componenti sbagliati** e aggiunge un piccolo ritardo a ogni richiesta (circa 30 ms misurati per l'avvio): tace se il segnale non è netto; l'efficacia si misura nella Misura e può essere ridotto a una riga o spento.
- **Claude Code cambia eventi o campi:** il programma ignora ciò che non conosce e lo scrive nel registro; Plutonio non genera voci che la versione installata non supporta.
- **RTK e H2 sullo stesso evento** girano in parallelo: H2 legge il comando originale; da controllare nella prova T-92 se V-1 è sì.

## 12. Ritorno indietro

Interruttore del singolo hook (subito); «Spegni» su `plutonio-hooks` (spegne tutti gli hook di Plutonio, l'orchestratore resta); reinstallare la 1.4.0, che resta in `.tmp\r15\rollback`. Le regole di permesso tornano alla copia salvata; RTK si toglie con `rtk init -g --uninstall` e la copia di `settings.json` e `CLAUDE.md` [INF: comando esatto da verificare prima dell'uso]; superpowers e gstack si reinstallano dalla base. Nessuna migrazione: lo schema resta il 9 [INF: il registro locale è in file, non nel database].
