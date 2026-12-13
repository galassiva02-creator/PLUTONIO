# Prove della 1.7.0 — Più computer, base aggiornabile, pulizia in blocco, guida

Blueprint `specs/release-1.7-blueprint.md` (approvato il 2026-12-13 15:22 UTC, D-67, V-1 e V-2 consigliate; ordine
«prima su NZXT, Vale-Lab alla fine»).

## In cloud (2026-12-13, Linux, Claude Code 2.1.346)

- `cargo test --workspace --exclude plutonio-desktop --no-fail-fast`: **420/420** (al primo giro 419/420: il conto dei
  comandi del contratto in `core/tests/ipc.rs` era ancora 184; portato a 197 e rilanciata solo quella prova).
  Nuove:
  - `t122_bulk` (T-122, Claude Code vero in profilo separato): l'elenco mostra solo un plugin e una skill messi a mano;
    Ponytail (Standard) e Impeccable (modulo) restano, con il motivo; impronta sbagliata = nessun cambio; una voce
    protetta fatta passare a mano non si toglie; un solo sì per l'elenco toglie tutto; «Rimetti com'era» per voce.
  - `t123_base` (T-123…T-126): base rifiutata per commit corto, schema 3.0, indirizzo di connettore cambiato,
    connettore di modulo fuori elenco; anteprima, sì con l'impronta giusta, firma, base riletta all'avvio, file
    manomesso = torna la base interna, «Rimetti la base di prima»; ecosistema in cartella con due PC: base mandata e
    usata sull'altro con la firma del primo, scelta di modulo condivisa, inventario mandato una volta per impronta,
    confronto «uguale»; membro tolto = la sua base non vale più. L'inventario cambia impronta se cambia una regola.
- e2e **61/61** (al primo giro 60/61: T-98, accensione di un modulo per tutto Claude Code; vedi sotto).
- Schemi **269/269**; `check_ui_text.py` 0 problemi; `r17_windows.ps1` senza errori di sintassi (pwsh), un solo BOM.

## Che cosa è cambiato

- **Pulizia in blocco** (`ecosystem/src/bulk.rs`, comandi `setup_bulk_*`): elenco di plugin e skill in ambito utente
  che si possono togliere, motivi per quelli che restano (Plutonio, Standard, moduli e loro plugin per progetto,
  `@synced`, `@builtin`, progetto/organizzazione), impronta dell'elenco scelto, un esito per voce, «Rimetti com'era».
  Plugin installati da Plutonio passano dal ciclo dell'installatore; gli altri dalla rimozione della Fase 9 (D-39).
- **Base aggiornabile** (`ecosystem/src/base_update.rs`, comandi `setup_base_*`): base e moduli presi da una cartella
  del repository, controllati (schema 2, id unici, sorgente https, commit interi, licenza, nessuna voce già «pronta»,
  indirizzi dei connettori invariati, connettori e plugin per progetto solo dagli elenchi fissi dell'installatore),
  differenze mostrate, firmati con la chiave di questo computer (`base-manifest.json`), base precedente conservata.
  All'avvio la base in `data/base` vale solo se la firma è di questo computer o di uno accettato nell'ecosistema.
- **Inventario** (`ecosystem/src/inventory.rs`, `setup_inventory`): plugin in ambito utente, hook all'avvio, nomi dei
  connettori (mai i valori), regole di permesso, impronta; confronto con gli altri computer.
- **Ecosistema** (`multipc/src/ecosystem_sync.rs`): nuovi tipi di modifica `base.published`, `inventory.published`,
  `module.user`; «Allinea» (`setup_align_modules_*`) accende o spegne i moduli per tutto Claude Code come sugli altri
  computer; i moduli per progetto restano locali (V-2).
- **Interfaccia**: nella Panoramica le schede «Pulizia in blocco» e «Base e inventario»; in «Più computer» il riquadro
  «Allinea questo computer».
- `db_inspect` conta anche ecosistema, computer, modifiche mandate, aggiornamenti della base e rimozioni.
- Versione 1.7.0. Nessuna migrazione del database (schema resta 9).

## Scostamenti

- T-98 e2e al primo giro: con un ecosistema già creato, se la scelta del modulo non si poteva mandare l'accensione
  falliva tutta. Ora la scelta resta fatta e si registra solo `module.share_failed`: «Allinea» sugli altri computer
  non la vedrà. Scelto così perché accendere un modulo non deve dipendere dall'ecosistema.
- Due PC nello stesso processo (solo nelle prove): la base in uso è una per processo, la prova ricarica quella del
  secondo PC come farebbe il suo avvio.

## Sul PC NZXT (da fare, in quest'ordine)

1. `git checkout main`, `git pull`, `build_windows.ps1`, Plutonio chiuso, `r17_windows.ps1 -Step update`.
2. «Ripara».
3. `r17_windows.ps1 -Step base`; in «Base e inventario» → «Aggiorna la base da una cartella» con la cartella stampata.
4. Repository privato su GitHub e chiave di accesso a grana fine solo per quel repository (Contents lettura e
   scrittura), incollata in «Più computer»; «Crea un ecosistema nuovo»; «Fai l'inventario».
5. `r17_windows.ps1 -Step after` (T-128).

## Su Vale-Lab (con Valerio davanti, dopo NZXT)

1. `r17_windows.ps1 -Step check` (T-129, sola lettura).
2. Installazione dal pacchetto di NZXT, primo avvio, collegamento all'ecosistema, «Usa questa base», «Allinea»,
   pulizia in blocco scelta da Valerio, controllo finale (T-130).

## Sul PC NZXT (2026-12-13)

- PR 24 unita in main (`6d7681f`, sì di Valerio sulla scheda). `build_windows.ps1` verde; `r17 -Step update` **14/14**
  (Plutonio 1.7.0, schema 9, 10.211 componenti e 4 progetti conservati, registro intatto, Claude Code invariato).
- «Ripara» premuto da Claude (computer use). La Panoramica non conta più HyperFrames e FFmpeg Skill (36 su 38).
- Repository privato `plutonio-ecosistema` e chiave a grana fine creati da Valerio. Primo tentativo: «non trovato…
  (o il token non lo vede)» perché la chiave aveva 0 permessi sui repository (nella pagina nuova di GitHub
  «Contents» si aggiunge con «Add permissions»); corretta la chiave su GitHub, «Crea un ecosistema nuovo» riuscito
  (ecosistema «plutonio», NZXT collegato). Inventario fatto e mandato.
- «Aggiorna la base»: la cartella del repository era allo stesso commit della build, quindi «È uguale a quella in
  uso» e nessuna firma. `r17 -Step after` al primo giro 5 rossi, tutti dello script (si aspettava sempre una base
  nuova); corretto (`d15d34c`), secondo giro **9/9** → **T-128 superata**.

### Da migliorare (prossima versione)

- In «Più computer» non c'è modo di sostituire una chiave già salvata; serve «Cambia la chiave».
- Un 404 in scrittura sul repository dice «non trovato»: dire invece che la chiave non vede il repository o non ha
  «Contents: Read and write».
- I riquadri a scomparsa (`<details>`) di «Base e inventario» non si aprono con computer use in sottofondo:
  usare pulsanti.

## 1.7.1 (2026-12-13) — correzioni dopo l'installazione su NZXT

- Panoramica: i plugin dei moduli accesi solo nei progetti (HyperFrames, FFmpeg Skill, security-guidance…) non sono più
  «spenti» né «file cambiati»; le voci Avanzate con il loro modulo nella base (Superpowers) non contano nel pacchetto
  standard (T-131). Ponytail (plugin spento per scelta, D-60 V-2) tolto dai previsti con «Non installarlo» in Quick
  Setup, su NZXT, da Claude con computer use (reversibile con «Rimetti tra i previsti»).
- «Più computer»: «Cambia la chiave» anche dopo la creazione dell'ecosistema; il 404 di GitHub spiega che la chiave
  deve vedere il repository con «Contents: Read and write».
- Guida 1.7.0 aggiornata (schede sotto il semaforo, Moduli, tutorial «Più computer»), PDF rifatto.
- Prove in cloud: `cargo test --workspace --exclude plutonio-desktop --no-fail-fast` 421/421, e2e 62/62, schemi
  269/269, `check_ui_text.py` 0 problemi.
- Resta per dopo: i riquadri a scomparsa di «Base e inventario» come pulsanti.

## 1.7.2 — la Pulizia non tocca più i plugin di Plutonio (2026-12-13)

**Incidente.** Il 13 dicembre alle 17:12:05 UTC la «Pulizia» (gruppo E, «cartelle dell'elenco locale senza un'installazione viva») ha messo in quarantena su NZXT `plutonio-hooks` e i sei `plutonio-mod-*`, oltre a `gstack` e `superpowers`, e ha rifatto `marketplace.json` senza di loro. Effetto: `plutonio-hooks` 1.5.1 «failed to load» («not found in marketplace plutonio-local»), hook H1–H5 spenti, moduli non più accendibili. Trovato con la prova T-140 (thread del progetto su NZXT via Remote Control, sola lettura). Rapporto `data\cleanup\20261213T171205576Z.json`, copia `data\backups\20261213T171158334Z-pre-cleanup-3NPKW1.db`, quarantena `data\quarantena-2026-12-13\20261213T171205576Z\E\`.

**Causa.** `cleanup.rs` considerava «vivo» solo un plugin con un piano dell'installatore; ponte, hook e moduli Plutonio li installa da sé, senza piano. Il testo «non era installato» era falso: Claude Code li elencava.

**Correzione.** I gruppi E e F saltano sempre i plugin generati da Plutonio (`plutonio`, `plutonio-hooks`, `plutonio-mod-*`) e quelli che `claude plugin list` elenca ancora. Prova aggiunta a T-58 (`prepare_all.rs`, `t49_t58_t59…`): rossa senza la correzione, verde con. `cargo test --workspace --exclude plutonio-desktop --no-fail-fast` 421/421 (Linux, 2026-12-13).

**Su NZXT:** `git pull`, `build_windows.ps1`, `r17_windows.ps1 -Step update`; poi in Plutonio, Pulizia → rapporto del 13 dicembre 17:12 → «Rimetti com'era»; controllo con `claude plugin list` (`plutonio-hooks` acceso).

## 1.7.3 — «Ripara» rimette hook e moduli tolti dall'elenco (2026-12-13)

**Dopo la 1.7.2 su NZXT** (17:48 UTC): «Rimetti com'era» ha ripristinato il database (primo tentativo `backup_unverified`, secondo riuscito) ma **nessuna cartella**: la quarantena del rapporto `20261213T171205576Z` non esiste più, e nemmeno quelle degli altri 7 rapporti di Pulizia (12 e 13 dicembre). Nel codice nessuna funzione cancella `quarantena-*`; la causa è **unknown** (ipotesi da verificare: virtualizzazione dei pacchetti Windows, H2 dell'incidente del 12 dicembre). I file d'origine restano: `data\bridge\plutonio-hooks`, `data\modules\plutonio-mod-*`.

**Perché «Ripara» non bastava:** la versione generata (1.5.1) era uguale a quella che Claude Code risulta avere installata, quindi il passo degli hook diceva «già aggiornati» anche con la cartella mancante nell'elenco `plutonio-local`.

**Correzione.** `install_hooks_status` e `install_module_status` dicono anche `in_marketplace`; «Ripara» rimette `plutonio-hooks` quando manca dall'elenco anche a parità di versione, e rimette i `plutonio-mod-*` che Claude Code ha installati ma che mancano dall'elenco (senza cambiare dove sono accesi). T-84 con Claude Code 2.1.346 vero: cartella tolta dall'elenco → nuovo deploy alla stessa versione → cartella rimessa e `plugin details` con gli hook. `cargo test --workspace --exclude plutonio-desktop --no-fail-fast` 421/421.

**Su NZXT:** `git pull`, `build_windows.ps1`, `r17_windows.ps1 -Step update`, «Ripara»; controllo con `claude plugin list` (`plutonio-hooks` senza «failed to load»).

## 1.7.4 — la Verifica vede gli hook e i moduli che non si caricano (2026-12-13)

**Contesto:** dopo la 1.7.3, su NZXT «Prepara tutto» ha rimesso `plutonio-hooks` e i sei `plutonio-mod-*` (registro: 6 `module.deployed`, `hooks.deployed` alle 18:08 UTC; `claude plugin list` senza errori; hook d'avvio attivo). Le cartelle di quarantena sparite le aveva cancellate Valerio: non è un difetto.

**Difetto:** la Verifica era tutta verde anche con `plutonio-hooks` «failed to load», quindi «Ripara» non compariva.

**Correzione:** nell'area «Skill e plugin», un plugin generato da Plutonio (hook, moduli) che Claude Code elenca ma la cui cartella manca dall'elenco `plutonio-local` è un problema rosso che «Ripara» sistema (`auto_fix`). Il ponte `plutonio` resta controllato dall'area Orchestratore. T-145 in `ecosystem/tests/health.rs`. `cargo test --workspace --exclude plutonio-desktop --no-fail-fast` 422/422.

## 1.7.5 — plugin dei moduli spenti apposta non sono più «guasti» (2026-12-13)

Il controllo delle 18:05 UTC su NZXT dava «non riuscito» per security-guidance, hyperframes e ffmpeg-skill: l'unico controllo fallito era «attivo: false», ma i moduli li tengono spenti per tutto Claude Code e li accendono solo nei progetti. `installer::per_project_spent` (trovato e provato su NZXT, portato in cloud): per i soli `FOREIGN_PER_PROJECT` in ambito user, «spento» è corretto se è l'unico controllo fallito; versione sbagliata, altri plugin, ambito di progetto o «acceso quando doveva essere spento» restano errori. T-146 (2 prove). `cargo test --workspace --exclude plutonio-desktop --no-fail-fast` 424/424.

Su NZXT, anche: cancellata col sì di Valerio (13 dicembre 18:18 UTC) la copia privata di Plutonio 0.3.0 in `AppData\Local\Packages\Claude_pzs8sxrjxfjjc\LocalCache\Local\Plutonio` (2 file del 7 dicembre), che l'app Claude mostrava al posto dell'installazione vera e che l'8 dicembre aveva dato «dati creati da una versione più recente».

## 1.7.6 — correzioni dalla prova con tutti i moduli (2026-12-13)

**Prova** (18:32–18:41 UTC, thread del progetto claude.ai PLUTONIO sul PC, `K:\Claude AI\plutonio`, sei moduli accesi nel progetto, Plutonio 1.7.3): un compito vero per modulo con l'orchestratore e il revisore. Tutti e sei OK; Ricerca e Dati con riserva. Esiti sul PC in `.tmp\prova-moduli-2026-12-13\RIEPILOGO.md` (nessuna installazione, nessun commit).

**Difetti e correzioni** (scelta di Valerio sulla scheda delle 18:45 UTC: comandi a video e marketing):
1. L'agente `ricerca` non aveva gli strumenti di Exa e Firecrawl → `tools` con `mcp__exa__*` e `mcp__firecrawl__*` (forma documentata in https://code.claude.com/docs/en/sub-agents, letta il 2026-12-13). Anche il `designer` riceve `mcp__playwright__*`. Lo schema `modules.schema.json` ammette solo questi tre connettori dei moduli.
2. `video` e `marketing-seo` non potevano lanciare comandi → `Bash` e `PowerShell`, con istruzioni: solo resa e controllo (HyperFrames, FFmpeg, ffprobe) o script di controllo delle skill accese; mai installare, pubblicare o inviare.
3. Il controllo di Impeccable arriva alla sessione principale e non al designer → il designer non dichiara l'esito di Impeccable; l'orchestratore passa al revisore gli avvisi degli hook (nucleo sotto i 3.000 caratteri).
4. Playwright MCP 0.0.87 blocca `file://` (README del pacchetto: `--allow-unrestricted-file-access` lo sbloccherebbe, non usato) → il designer avvia un server solo su 127.0.0.1 e lo ferma, e dà un nome alle foto dello schermo nella cartella del lavoro. La cartella `.playwright-mcp` resta (nessun cambio al connettore già collegato). Il doppio Playwright (modulo e claude.ai) non dipende da Plutonio.

**«Ripara» aggiorna i moduli:** prima un modulo si rigenerava solo riaccendendolo; ora «Ripara» rigenera i plugin di modulo installati e, se il testo è cambiato, li aggiorna con `claude plugin update` senza cambiare dove sono accesi. T-147 in `ecosystem/tests/t112_video.rs`.

`cargo test --workspace --exclude plutonio-desktop --no-fail-fast` 425/425 (T-112, T-117 con Claude Code 2.1.346 vero: `plugin validate --strict` con i nuovi `tools`), schemi 269/269, `check_ui_text.py` 0 problemi.

**Su NZXT:** `git pull`, `build_windows.ps1`, `r17_windows.ps1 -Step update`, «Ripara» (se non compare: Quick Setup «Prepara tutto»); poi una sessione nuova nel progetto.
