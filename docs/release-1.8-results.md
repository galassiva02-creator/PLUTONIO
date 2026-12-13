# Plutonio 1.8.0 — Restyling completo, ottimizzazione e test: prove

Blueprint: `specs/release-1.8-blueprint.md` (approvato da Valerio il 2026-12-13 19:23 UTC, D-68).
Punto di partenza e di ripristino: `main` 1.7.6 (`3192ad8`). Il tag Git non si può creare da qui (rifiutato dal proxy), quindi il punto di ripristino è il commit di `main`: per tornare indietro basta reinstallare la build di quel commit.

## Che cosa cambia

### Aspetto e organizzazione
- Barra in alto con menu a pillole (sette voci), pulsanti tondi per stato, Diagnostica e Impostazioni; fondo grigio chiaro con sfumatura calda; schede bianche molto arrotondate, icone in cerchi, pulsanti neri a pillola, numeri grandi e sottili, fascia scura in basso nella Panoramica.
- Panoramica nuova: punteggio delle aree che funzionano, indicatore a semicerchio, otto riquadri con dati veri (Claude Code, Orchestratore, Second Brain, Plugin, Skill, Connettori, Aggiornamenti, Errori), fascia «Da fare» e «Attività recenti».
- Sezioni: Panoramica · Claude Code (Configurazione, Installati, Moduli, Hook, Spazio, Pulizia, Base e inventario) · Libreria (Catalogo, Importa, Fonti, Raccolte, Crea con Claude) · Orchestratore (Compiti, Controlli automatici, Altri programmi) · Second Brain · Verifiche · Impostazioni (Generali e copie, Computer collegati, Progetti, Registro attività, Diagnostica). Nessuna funzione tolta: le schede che stavano in fondo alla Panoramica o in Installati hanno ora la loro scheda.
- Liste lunghe: ricerca (senza badare agli accenti) in Installati, «Altro in Claude Code» (in un pannello apribile), Pulizia in blocco, piano di «Prepara tutto» (con filtro per stato e ordine alfabetico).
- Spazio: un plugin spento compare una volta sola, con «spento per tutti, acceso in N progetti» (prima la voce generale e quelle per progetto sembravano doppioni).
- Schermate caricate solo quando servono (pacchetto iniziale più piccolo).

### Operazioni sicure
- Gestore delle operazioni nell'interfaccia (`ui/src/ops.ts`): ogni operazione ha un gruppo (Claude Code, Second Brain, Libreria, Orchestratore, Ecosistema, Dati). Due operazioni dello stesso gruppo non partono insieme: la seconda dice «Non avviata: c'è già «X» in corso». Gruppi diversi vanno in parallelo.
- Blocco anche nel core (`ecosystem/src/cc_lock.rs`): due cambi a Claude Code non partono insieme nemmeno se arrivano da due finestre o dai due motori dell'app; «Ripara»/«Prepara tutto» tengono il blocco fino alla fine; il blocco si libera anche dopo un errore.
- Doppio clic e invii ripetuti: la stessa richiesta in corso, o ripetuta entro 700 ms, non parte una seconda volta.
- Letture con limite di tempo (60 s, esclusi i lavori lunghi), connessione persa spiegata, risposte vecchie scartate (ricerche, catalogo, Panoramica, Second Brain).
- «Prepara tutto» continua anche cambiando sezione e riprende la vista quando si torna; «Ferma» lo ferma.
- Notifiche uniformi a quattro stati, in basso a destra; quelle uguali non si impilano; i dettagli tecnici vanno nella Diagnostica (segreti mascherati), con «Copia» e «Svuota».
- I controlli automatici non si sovrappongono.

## Prove eseguite (2026-12-13, cloud Linux)

| Prova | Esito |
|---|---|
| e2e prima delle modifiche (base 1.7.6) | 62/62 |
| e2e dopo le modifiche (`node e2e/run.mjs`) | **68/68** (62 di prima adattate al nuovo menu + T-133…T-138) |
| `cargo test --workspace --exclude plutonio-desktop --no-fail-fast` | **430/430** (comprese T-134 nel core, 3 prove, e 2 prove di `cc_lock`) |
| `validate_schemas.py` | 269/269 |
| `check_ui_text.py` | 0 problemi in 37 file |
| `npx tsc --noEmit`, `npm run build` | riusciti |

T-139 (aggiornamento sul PC con `r18_windows.ps1`) non è ancora eseguita: si fa su NZXT dopo l'unione.

## Problemi trovati dalle prove e corretti
1. **Tre clic rapidi su «Crea copia» creavano due copie di sicurezza** (il terzo clic arrivava appena finita la prima richiesta). Corretto con la finestra di 700 ms; T-133.
2. Notifica di errore di «Ripara» enorme che copriva il menu: ora il testo è breve, al massimo quattro righe, il resto in «Vedi i dettagli»; le notifiche hanno un'altezza massima.
3. Doppio messaggio «Configurazione finita» (notifica e messaggio di pagina): ne resta uno.
4. Pagina spostata di lato quando una scheda si portava in vista (effetto della sfumatura): corretto il contenitore.
5. A 820 px le tabelle larghe di «Prepara tutto» facevano scorrere la pagina di lato: ora scorrono solo le tabelle.
6. Due notifiche identiche una sopra l'altra dopo due «Ripara»: quella nuova sostituisce la vecchia (controllato sulla schermata 72).

## Restano aperti
- La prova sul PC (T-139) e un giro a occhio di Valerio sulle schermate vere.
- La Panoramica legge ancora i dati come prima (stesse chiamate); non è stata misurata la velocità sul PC.
- Il limite di 700 ms vale per la stessa richiesta con gli stessi dati: due copie volute a meno di un secondo di distanza diventano una.

## 1.8.1 — Logo e icona nuovi (2026-12-13)
Valerio ha dato il logo e l'icona nuovi (94 Pu, sfumatura ambra e blu petrolio). Originali in `app/ui/src/assets/brand/`.
- Icone dell'app desktop (`app/desktop/icons/`: PNG, `icon.ico` 16–256 px, `icon.icns`) rigenerate dall'icona, senza il margine dell'ombra così riempiono il riquadro; copie delle vecchie solo in cloud.
- Barra in alto: il simbolo nuovo al posto del cerchio nero; icona della scheda del browser (`public/favicon.png`).
- Versione 1.8.1. Prove: e2e 68/68, `tsc` e `npm run build` riusciti, `check_ui_text.py` 0 problemi. Il core non è cambiato (solo il numero di versione): cargo non rilanciato.

## T-139 su NZXT (2026-12-13, 20:35–20:40 UTC)
1.8.1 installata da `main` 24880e5. `r18 -Step update` 14/14 (dati intatti: schema 9, 10.549 componenti, 5 progetti, registro integro; Claude Code invariato; installatore 1.7.6 conservato in `.tmp\r18\rollback`), `-Step after` 8/8 (plutonio 1.4.17 e plutonio-hooks 1.5.1 accesi, 67 plugin prima e dopo, settings.json solo nelle chiavi ammesse, `claude --init-only` 2,6 s). **T-139 superata.**
Da sistemare più avanti: in «App installate» di Windows la voce Plutonio mostra ancora 0.3.0 (il programma è 1.8.1); le copie dei moduli nel progetto `K:\Claude AI\plutonio` sono una versione indietro (1.6.1) rispetto a quelle per tutti.

## 1.8.2 — Moduli aggiornati anche nei progetti (2026-12-13)
Valerio: «il tasto ripara non appare» con le copie dei moduli nel progetto ferme a 1.6.1.
- Causa (provata con Claude Code 2.1.346 vero): `claude plugin update --scope user` aggiorna solo la copia per tutti; le copie installate in un progetto (ambito local) restano alla versione di prima, e la Panoramica non le guardava.
- Correzione: `modules_plugin::stale_local`/`update_local` (`claude plugin update --scope local` dalla cartella di ciascun progetto); `install_module_deploy` aggiorna anche le copie nei progetti; nuovo comando `install_module_update_local` (contratto IPC 198); `install_module_status` dice quante copie sono indietro; «Ripara» (modules_restage) le aggiorna; la Panoramica segnala «Moduli vecchi nei progetti» come intervento automatico, così «Ripara» compare.
- Voce 0.3.0 in «App installate»: c'è una sola voce; l'installatore di Tauri riscrive `DisplayVersion` a ogni installazione e `r18 -Step update` aveva letto 1.8.1. Il 0.3.0 l'ha letto il controllo fatto da dentro l'app Claude, che vede il registro virtualizzato del suo pacchetto (stessa causa delle quarantene «sparite»). Inferenza, da confermare guardando «App installate» fuori da Claude. Nessuna modifica all'installatore.
- Prove: T-140 (Claude Code vero: copia nel progetto aggiornata) e T-141 (Panoramica) superate; `cargo test --workspace --exclude plutonio-desktop --no-fail-fast` 432/432 (431 + `ipc` corretto e rilanciato), e2e 68/68, schemi 269/269.

## 1.8.3 — Correzioni dalla prova dal vivo (2026-12-13)
Dalla prova dal vivo con i sei moduli (`.tmp\prova-live-2026-12-13\RIEPILOGO.md`) e da Valerio («si ma non lo ripara se premi ripara»).
- Avvio (H1): i moduli accesi solo in un progetto non comparivano. `modules::on_in_projects_only` scrive `project_modules` in `hooks-context.json`; H1 aggiunge «Accesi solo in questo progetto: …» quando la cartella della sessione (`cwd`) sta dentro quel progetto. Testo «1 problemi aperti» → «c'è 1 problema aperto» (T-142).
- Custode (H2): bastava che un comando nominasse la cartella dati e contenesse una cancellazione per essere negato, anche se si cancellava un file di prova altrove (caso reale dello specialista Marketing; è successo di nuovo scrivendo queste note). Ora si guarda ogni pezzo del comando (`;`, `&&`, `||`, a capo; la catena con `|` resta unita): negato se il pezzo che cancella nomina la cartella dati, usa una variabile assegnata a quel percorso o viene dopo un `cd` lì dentro (T-143).
- Panoramica, «Recupero non riuscito» che «Ripara» non toglieva: l'indice era sano. La prova cercava le prime quattro parole dell'ultimo pezzo («decisione approvato update plutonio») e su NZXT 17 voci quasi uguali le contenevano tutte: la voce cercata usciva dai primi 10. Ora parole più distintive (le più lunghe, es. l'identificativo), solo pezzi che la ricerca può restituire (ultima versione, non archiviati) e vale anche un doppione esatto (T-144; senza la correzione la prova nuova dà «broken» come su NZXT).

## 1.8.4 — Sezioni che si aprono subito, con il caricamento visibile (2026-12-13)
Da Valerio: la sezione Moduli «ci mette veramente tanto a caricarla». Misure su una copia dei dati di NZXT (`.tmp\perf-data`, ponte di sviluppo in release): `setup_modules_status` 0,02 s, `install_program_list` 0,00 s; `install_list` 0,46 s e `setup_hooks_status` 0,46 s (leggono `claude plugin list`, 1,4 s da solo su NZXT; `claude mcp list` 4,5 s). La lettura dei Moduli era veloce: aspettava in fila sull'istanza `ui` dietro le richieste della Panoramica e delle altre schede che chiamano Claude Code.
- Core: terza istanza `quick` nell'app desktop per le letture brevi che toccano solo archivio e cartella dati (`plutonio_ecosystem::QUICK_COMMANDS`: `setup_modules_status`, `install_program_list`, `project_list`); prova `quick_commands_are_plain_reads` (nessuna sta su `work` né cambia qualcosa) (T-145).
- Interfaccia: segnaposto `Loading` (rotellina, «Sto caricando …», righe che pulsano, compare dopo 150 ms per non lampeggiare, fermo con «riduci animazioni») al posto della scheda vuota in Moduli, Base e inventario, Pulizia e Più computer; se la lettura fallisce, motivo e «Riprova». Rotellina anche in «Apro la sezione…» e «Sto controllando …» (T-146).
- Prove su NZXT: `cargo test -p plutonio-ecosystem --lib` 12/12, `cargo check -p plutonio-desktop`, `tsc --noEmit`, `check_ui_text.py` 0 problemi; prova nel browser (Edge senza finestra, ponte di sviluppo sulla copia dei dati) con risposta rallentata a 4 s: segnaposto visto, poi la scheda; con errore: messaggio e «Riprova» che funziona; senza ritardi la scheda Moduli è pronta in 330 ms; con movimento ridotto l'animazione dura 0,01 ms. Immagini in `.tmp\prova-1.8.4\`. Non eseguiti: la suite e2e completa (usa un `claude` finto in bash, gira su Linux) e la misura della corsia `quick` nell'app installata, che si vede dopo l'aggiornamento.

## 1.8.5 — Domande già al primo messaggio (2026-12-13)
Da Valerio: «ogni volta che gli chiedi qualcosa soprattutto con il primo messaggio» l'orchestratore deve usare grilling per fare domande su progetto, richieste, dubbi.
- Orchestratore generato (`bridge::render`): nuova sezione «Domande prima di partire»: al primo messaggio di lavoro della conversazione e in ogni lavoro completo apre la skill di grilling nella sessione principale, al più `lanes.full.grilling.max_questions` domande (5), una per volta, su scopo, vincoli, che cosa resta fuori, come si giudica riuscito, dubbi, rischi e, se gli servono, risorse da usare (Chrome con l'estensione Claude, connettori, programmi: aggiunta di Valerio); salta ciò che sa già, «vai» salta tutto. Prima valeva solo oltre i 5 passi o su richiesta. Domande generali, conversazione e una riga restano senza domande. Senza la skill resta il ripiego delle 3 domande insieme. Testo della corsia rapida accorciato per restare entro i 3.000 caratteri (G-14). `routing-template.json`: `when` aggiornato (descrittivo) (T-147).
- Prove su NZXT: `cargo test -p plutonio-ecosystem` tutte passate (T-91 estesa). Arriva in Claude Code dopo l'aggiornamento e «Ripara», che rigenera il plugin `plutonio`.

## 1.8.6 — «Ripara» proposto dopo ogni aggiornamento di Plutonio (2026-12-14)
Su NZXT, dopo l'aggiornamento alla 1.8.5 (`r18 -Step after` 8/8, 2026-12-13 23:14 UTC), il plugin `plutonio` in Claude Code era ancora il 1.4.17 con l'orchestratore vecchio e `hooks-context.json` diceva ancora 1.8.2: la Panoramica non trovava problemi e non mostrava «Ripara», che è l'unico passo che rigenera i plugin di Plutonio. Il controllo confrontava la versione installata con l'ultima generata, non con ciò che genera il Plutonio nuovo.
- `bridge::generate` annota in `bridge/state.json` la versione di Plutonio (`app`) che ha generato o ricontrollato il plugin (se il contenuto non cambia, la versione del plugin resta la stessa: niente reinstallazione). `bridge::claude_code_check` dà «Orchestratore in Claude Code da aggiornare» (sistemabile con «Ripara») quando `app` non è la versione in uso: dopo ogni aggiornamento la Panoramica propone «Ripara» una volta (T-148, in `tests/health.rs` t46).
- Prove su NZXT: `cargo test -p plutonio-ecosystem` tutte passate.
