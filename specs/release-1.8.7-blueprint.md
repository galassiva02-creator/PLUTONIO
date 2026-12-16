# Blueprint di Plutonio 1.8.7 — «Ripristina»: Claude Code di nuovo pulito, con ritorno indietro

**Versione:** 0.1 · **Data:** 2026-12-16 · **Stato:** BOZZA, aspetta il sì di Valerio (sarà D-69).
**Origine:** richiesta di Valerio del 16 dicembre 2026, 15:03 UTC: «voglio creare una funzione per fare un "ripristina" su claude code, che possa disinstallare tutto, sia le cose installate da plutonio che non». Base di partenza: `main` = 1.8.6 (`49cf44f`). Ramo: `claude/project-thread-27fiyx`.
Valgono D-39 (rimozione voce per voce, reversibile), D-40 caso B (ogni rimozione da Claude Code chiede il consenso, dicendo quale, perché e con quali conseguenze), D-54, D-59, D-68 (operazioni con blocco `cc_lock`). Invarianti 4 e 10 del `CLAUDE.md`: operazione distruttiva solo con consenso esplicito e **mai senza copia verificata prima**.

> Sigle: **[Fatto]** = letto alla fonte o provato, con la data; **[INF]** = inferenza; **[Proposta]** = scelta che aspetta il sì.

## 0. Che cosa c'è oggi

- **Nessun comando unico** di Claude Code toglie tutto: ci sono solo `claude plugin uninstall`, `claude mcp remove`, `claude plugin marketplace remove`, voce per voce [Fatto, `claude --help` 2.1.348, 2026-12-16].
- L'unico azzeramento descritto da Anthropic è cancellare a mano `~/.claude` e `~/.claude.json`: si perdono anche accesso, cronologia, impostazioni e la configurazione dei connettori, senza ritorno [Fatto, code.claude.com/docs «Setup», sezione *Remove configuration files*, letta il 2026-12-16].
- In Plutonio 1.8.6: «Rimuovi» nella schermata Installati (solo ciò che ha installato Plutonio), «Pulizia» (resti di Plutonio, in quarantena) e «Pulizia in blocco» (plugin e skill scelti, ma **mai** Plutonio, lo Standard e i moduli) [Fatto, `ecosystem/src/cleanup.rs`, `bulk.rs`].
- Su Vale-Lab restano 54 registrazioni vecchie `@plutonio-local` che non si caricano: la Pulizia in blocco non le toglie perché portano nomi protetti [Fatto, thread «Usare Plutonio su Vale-Lab», 14 dic].

### Prove fatte oggi con Claude Code vero 2.1.348, in un profilo separato (`CLAUDE_CONFIG_DIR`) [Fatto, 2026-12-16]

| Prova | Esito |
|---|---|
| `claude plugin uninstall X@m --scope user` con l'elenco `m` sparito (caso Vale-Lab) | riesce; toglie anche la voce da `enabledPlugins` |
| `claude plugin uninstall X@m --scope local` lanciato dalla cartella del progetto (`projectPath` dato da `plugin list --json`) | riesce; toglie la voce da `.claude/settings.local.json` del progetto |
| `claude plugin marketplace remove m` con l'elenco presente | riesce; disinstalla anche i suoi plugin (user e local) e lo toglie da `extraKnownMarketplaces` |
| `claude plugin marketplace remove m` con l'elenco **non** più registrato ma ancora in `extraKnownMarketplaces` di `settings.json` | **fallisce** («not found») e la voce resta in `settings.json` → va tolta da Plutonio nel file, dopo la copia |
| `claude mcp remove N --scope user` e `--scope local` (dalla cartella del progetto) | riescono; toccano solo `mcpServers` in `.claude.json` |
| Rimettere la copia dei file (`plugins/`, `settings.json`, `.claude.json`) | `plugin list` e `mcp list` tornano identici a prima |
| Dopo la rimozione restano cartelle in `plugins/cache/` | sì: vanno spostate nella copia per avere un profilo davvero pulito |

## 1. Che cosa si ottiene

Una nuova pagina **Claude Code › Ripristina** con quattro passi, sempre in quest'ordine:

1. **Guarda che cosa c'è (sola lettura).** Elenco di tutto ciò che verrà tolto, diviso per tipo, con la provenienza («da Plutonio», «da te o da altri programmi»): plugin (per tutto Claude Code e nei progetti), elenchi di plugin (marketplace), connettori, skill, agenti, comandi, regole, hook scritti nelle impostazioni. A parte, **ciò che resta e perché**: plugin del tuo account claude.ai (`@synced`, si spengono solo da claude.ai), plugin integrati (`@builtin`), impostazioni dell'organizzazione (managed), file dentro le cartelle dei progetti.
2. **Copia completa.** Prima di toccare qualcosa Plutonio copia in `<dati di Plutonio>\ripristino\<data-ora>\` tutto ciò che sta per cambiare (vedi §3) e la copia del proprio database, controlla ogni file con l'impronta SHA-256 e scrive il rapporto. Se la copia non riesce **non si tocca nulla**.
3. **Svuota.** Con i comandi ufficiali di Claude Code, poi sposta (mai cancella) nella copia i file che nessun comando toglie.
4. **Controlla.** Rilegge `claude plugin list --json` e `claude mcp list`: deve restare solo ciò che è nell'elenco «resta». Mostra il risultato e due pulsanti: **«Rimetti Plutonio» (= Ripara)** e **«Rimetti com'era»**.

**«Rimetti com'era»** riporta i file della copia al loro posto e il database di Plutonio com'era prima; vale anche giorni dopo, finché la copia esiste. Prima di rimettere fa a sua volta una copia dello stato di quel momento.

## 2. Che cosa tocca e che cosa no

La riga «Livello» dipende dalla scelta V-1 (§7). Proposta: **solo i componenti**.

| Cosa | Dove sta | Come si toglie | Livello «solo componenti» |
|---|---|---|---|
| Plugin per tutto Claude Code | `plugins/installed_plugins.json`, `enabledPlugins` | `claude plugin uninstall <id> --scope user` | sì |
| Plugin accesi in un progetto | `projectPath` + `.claude/settings.local.json` del progetto | `claude plugin uninstall <id> --scope local` dalla cartella del progetto | sì |
| Elenchi di plugin (marketplace) | `plugins/known_marketplaces.json`, `extraKnownMarketplaces` | `claude plugin marketplace remove`; se fallisce, voce tolta da `settings.json` | sì |
| Resti dei plugin | `plugins/cache`, `plugins/marketplaces`, `plugins/data` | spostati nella copia | sì |
| Connettori (MCP) dell'utente e dei progetti | `mcpServers` di `.claude.json` (radice e `projects[cartella]`) | `claude mcp remove <nome> --scope user/local` | sì (no con l'opzione «tieni i connettori») |
| Skill, agenti, comandi, stili, regole personali | `~/.claude/skills`, `agents`, `commands`, `output-styles`, `rules` | spostati nella copia | sì |
| Hook scritti a mano o da programmi (es. RTK) | chiave `hooks` di `settings.json` | chiave tolta dal file, dopo la copia | sì |
| Istruzioni personali | `~/.claude/CLAUDE.md` | spostato nella copia | sì [Proposta: è «istruzione» come le regole] |
| Accesso (login), cronologia delle chat, preferenze, permessi | `.credentials.json`, `projects/`, resto di `settings.json` e `.claude.json` | — | **resta** |
| Plugin `@synced` (claude.ai) e `@builtin` | account claude.ai, Claude Code | non si possono togliere dal PC | **resta**, con la spiegazione |
| Impostazioni managed | cartella di sistema | — | **resta** (mai toccate) |
| File nelle cartelle dei progetti (`.claude/` condivisa, `.mcp.json`) | repository dei progetti | — | **resta**: appartengono ai progetti, non a Claude Code |
| Programmi esterni (Node, Python, RTK, Gemini CLI…) | Windows | — | **resta**: Ripristina riguarda solo Claude Code |
| Dati di Plutonio (catalogo, Second Brain, progetti) | `<dati di Plutonio>` | — | **resta**; si segnano solo come «tolte» le installazioni fatte da Plutonio |

## 3. Come funziona

### 3.1 Ordine delle operazioni
1. Blocco `cc_lock` «reset» (nessun'altra operazione su Claude Code nel frattempo; anche «Prepara tutto» rimasto a metà viene fermato e non riprende da solo).
2. Inventario: `claude plugin list --json`, `claude plugin marketplace list --json`, `claude mcp list`, lettura in sola lettura di `settings.json`, `.claude.json` e delle cartelle personali.
3. Copia in `ripristino\<ora>\`: `settings.json`, `.claude.json`, la cartella `plugins\` intera, `skills\`, `agents\`, `commands\`, `output-styles\`, `rules\`, `CLAUDE.md`, ogni `settings.local.json` dei progetti toccati; copia del database con `backup::create_labeled("reset")`. File `manifest.json` con percorso, dimensione e SHA-256 di ogni file; la copia si rilegge e si confronta prima di andare avanti.
4. Plugin nei progetti (`--scope local`, dalla loro cartella; se la cartella non esiste più, la voce si toglie con `--scope user`? no: si segnala e si toglie col passo 7), poi plugin per tutti, poi elenchi di plugin, poi connettori.
5. Spostamento delle cartelle personali e dei resti `plugins\cache|marketplaces|data` nella copia (nella stessa unità: è uno spostamento, non una cancellazione).
6. Pulizia mirata di `settings.json`: si tolgono solo `enabledPlugins` rimasti, `extraKnownMarketplaces` e `hooks`; tutto il resto del file resta uguale byte per byte nelle altre chiavi.
7. Controllo finale e rapporto `ripristino\<ora>\report.json` (ogni passo, comando, esito, prima/dopo). Nel database di Plutonio le installazioni vive diventano `removed` con motivo `reset`, così la Panoramica mostra «Plutonio non è in Claude Code» e propone «Ripara».

Se un passo fallisce: ci si ferma, si scrive il rapporto e si propone «Rimetti com'era»; niente viene lasciato a metà senza dirlo.

### 3.2 «Rimetti com'era»
- Controlla che Claude Code sia chiuso (vedi §4) e che il `manifest.json` corrisponda ai file della copia.
- Fa una copia dello stato attuale (`ripristino\<ora>-prima-di-rimettere\`), poi rimette i file al loro posto e il database con `backup::restore_cleanup`.
- Rilegge `plugin list` e `mcp list` e li confronta con l'inventario del passo 2.
- È l'unico punto in cui Plutonio rimette file di Claude Code invece di usare un comando: è una **eccezione** al limite della Fase 5 («solo comandi ufficiali») che chiede il tuo sì insieme a questo blueprint. Motivo: reinstallare da capo ogni plugin altrui non riporterebbe la stessa versione né le sue impostazioni [Fatto: la copia dei file torna identica, prova del §0].

## 4. Sicurezza

- **Doppia conferma:** il pulsante «Ripristina» si accende solo dopo aver scritto la parola `RIPRISTINA`; il core accetta l'operazione solo con l'impronta dell'elenco mostrato (come la Pulizia in blocco): se nel frattempo è cambiato qualcosa, si rifà l'anteprima.
- **Claude Code chiuso:** prima di partire Plutonio chiede di chiudere le sessioni di Claude Code e l'app Claude (che altrimenti riscrivono gli stessi file). Plutonio non chiude programmi da solo [INF: se un processo `claude` è aperto, Windows può tenere bloccati alcuni file; se uno spostamento fallisce si torna indietro].
- Niente si cancella: tutto finisce nella copia. Le copie si cancellano solo a mano, dal pulsante «Elimina questa copia» con conferma, o da te.
- Mai ambiti managed o project, mai `@synced`/`@builtin`, mai file fuori dalla cartella di Claude Code e dai `settings.local.json` dei progetti registrati.
- Registro: ogni passo nel registro delle attività di Plutonio (`reset.*`), con i segreti mascherati; `.claude.json` contiene dati dell'account e **non** si legge nei log, si copia intero.
- Dopo Ripristina, «Prepara tutto» e «Ripara» **non** partono da soli.

## 5. Interfaccia

- Sezione **Claude Code**, nuova scheda **«Ripristina»** dopo «Pulizia». Testo in cima: «Toglie da Claude Code tutti i plugin, le skill, i connettori e gli hook, anche quelli che non ha installato Plutonio. Prima fa una copia completa: puoi rimettere tutto com'era.»
- Anteprima: conteggi grandi per tipo, elenco apribile, blocco «Resta» con il motivo per ogni voce.
- Durante: notifica «Ripristino in corso» a quattro stati (1.8.0), avanzamento per passo.
- Dopo: esito e due pulsanti grandi «Rimetti Plutonio» e «Rimetti com'era»; elenco delle copie con data, dimensione, «Rimetti com'era» ed «Elimina questa copia».

## 6. Requisiti e prove

- **FR-088** (P1) Anteprima in sola lettura di tutto ciò che Ripristina toglie e di ciò che resta, con il motivo.
- **FR-089** (P1) Ripristina toglie plugin (user e local), elenchi, connettori, skill, agenti, comandi, regole, istruzioni personali e hook, di Plutonio e non, solo dopo copia verificata e conferma scritta.
- **FR-090** (P1) «Rimetti com'era» riporta Claude Code e i dati di Plutonio allo stato della copia.
- **NFR-28** Nessun file cancellato; accesso e cronologia mai toccati; nessuna operazione su Claude Code in parallelo.

| Prova | Che cosa | Come |
|---|---|---|
| T-149 | anteprima senza cambiamenti | profilo finto con plugin user/local, elenchi, connettori, skill, hook: dopo l'anteprima tutti i file hanno la stessa impronta |
| T-150 | ripristino completo con Claude Code vero 2.1.348 | profilo separato: dopo, `plugin list` vuoto (salvo synced/builtin), `mcp list` vuoto, nessuna cartella personale, `.credentials.json` e `projects/` intatti |
| T-151 | caso Vale-Lab | plugin registrati con l'elenco sparito ed elenco solo in `settings.json`: tolti tutti |
| T-152 | «Rimetti com'era» | dopo il ripristino, stessi `plugin list`/`mcp list` e stesse impronte dei file di prima; database di Plutonio uguale |
| T-153 | sicurezza | senza conferma scritta o con impronta dell'elenco diversa → rifiuto senza cambiamenti; copia non riuscita → nessun cambiamento; blocco attivo → rifiuto |
| T-154 | interfaccia | e2e: anteprima, parola da scrivere, avanzamento, esito, pulsanti finali |
| T-155 | su NZXT e poi Vale-Lab | `r187_windows.ps1 -Step check` (sola lettura), Ripristina dall'app, `-Step after` (controllo), poi «Rimetti Plutonio» |

## 7. Scelte per Valerio

- **V-1 Fin dove arriva** (scheda inviata il 16 dic): **solo i componenti** [Proposta] · tutto come appena installato (anche login e cronologia) · componenti ma i connettori restano.
- V-2 `CLAUDE.md` personale nella copia insieme alle regole [Proposta: sì]. Se preferisci che resti, è una riga.

## 8. Passi sul PC (dopo l'unione)

NZXT: `git pull`, `build_windows.ps1`, `r18_windows.ps1 -Step update`, poi nuovo `r187_windows.ps1 -Step check` (sola lettura: elenca che cosa c'è), Ripristina dall'app, `-Step after`, «Rimetti Plutonio». Vale-Lab dopo: installatore della 1.8.7, `-Step check`, Ripristina (toglie le 54 registrazioni vecchie), «Ripara». Nessun passo usa l'abbonamento.

## 9. Fuori da questa versione

Disinstallare Claude Code stesso o i programmi esterni; toccare i file dei repository dei progetti; spegnere i plugin di claude.ai (si fa da claude.ai).
