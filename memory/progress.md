# Avanzamento — PLUTONIO

**Aggiornato:** 7 dicembre 2026

## Completato
- Lettura integrale del master v0.3 (1.652 righe, 34 sezioni).
- Workspace documentale creato in `PLUTONIO/` nella cartella del progetto, secondo la struttura del §9.3. Nessun file preesistente è stato sovrascritto: la cartella non esisteva. Il master resta al suo posto, non modificato.
- Metriche di 37 repository rilevate da GitHub API il 7 dicembre 2026 alle 09:42 UTC.
- 14 repository prioritari ispezionati in sola lettura, senza eseguire nulla.
- Cinque pagine della documentazione ufficiale dei plugin di Claude Code lette e riassunte.
- Dieci documenti di discovery scritti (elenco in `README.md`).

## Decisioni prese
- D-02: prima versione solo per Windows (Valerio, 7 dicembre 2026).
- D-07: profilo di autonomia predefinito "Autonomo controllato" (Valerio, 7 dicembre 2026).

- D-13: il progetto vive in un repository privato su GitHub (Valerio, 7 dicembre 2026).

- D-14: documenti di Fase 0 approvati; autorizzato il prototipo tecnico (Valerio, 7 dicembre 2026).

## Completato dopo l'approvazione (7 dicembre 2026)
- Schemi JSON con 16 casi di prova, tutti con l'esito atteso.
- Prova di importazione in sola lettura: 23 controlli su 23; 2.196 componenti reali trasformati in record conformi.
- Benchmark SQLite su dati reali: ricerche sotto i 3 millisecondi.
- Comandi `claude plugin` provati in profilo isolato: 21 passaggi su 21.
- Risultati in `docs/prototype-results.md`.

## Completato su Windows (7 dicembre 2026, computer di Valerio)
- Consenso scritto di Valerio; installati Visual Studio Build Tools 2022 (17.14.45) e Rust 1.100.1. Nessun riavvio.
- Confronto Tauri/Electron misurato: Tauri confermato (ADR-003). Numeri in `docs/prototype-results.md` §5.
- Comandi `claude plugin` in Git Bash su Windows: 21 passaggi su 21 (ADR-005 confermato anche su Windows).
- Il push dal PC è stato fermato dal controllo dei permessi di Claude Code; l'ha eseguito Valerio a mano (commit e728758).

## Fase 1 (dal 7 dicembre 2026)
- D-15: blueprint di Fase 1 approvato da Valerio.
- Tappa 1.0 fatta: schemi dei comandi e degli errori (26 casi di schema su 26), migrazione 0001.
- Tappa 1.1 fatta: archivio, migrazioni, registro attività, mascheramento; 11 prove su 11 in cloud (`docs/phase-1-results.md`).

- Tappa 1.2 fatta: catalogo, caricamento da JSON, ricerca; 8 prove su 8 (19 in tutto).

- Tappa 1.3 fatta: progetti, impostazioni, permessi e approvazioni, backup e ripristino, log; 9 prove su 9 (28 in tutto). Il core della Fase 1 è completo.

- Tappa 1.4 fatta: punto d'ingresso unico, sei schermate, shell Tauri; 31 prove del core, 13 passaggi end-to-end.
- Tappa 1.5, prima parte: sul PC di Valerio 31 prove su 31, build Tauri riuscita, installer 4,23 MB, 5 avvii di prova riusciti.

- Tappa 1.5, seconda parte: consenso scritto di Valerio; T-19 con 25 controlli su 25. Corretto un difetto (dati nella cartella del programma). Plutonio 0.1.0 è installato sul PC con dati di prova.
- Tappa 1.6: riepilogo di fase in `docs/phase-1-results.md`.

## Fase 2 (dal 7 dicembre 2026)
- D-17: blueprint di Fase 2 approvato da Valerio. Codice sul ramo `fase2-importazione`.
- Tappe 2.0–2.4 fatte in cloud: dipendenze (saphyr, zip, ureq), schemi (52/52), migrazione 0002, importazione da cartella, .zip e GitHub; 90 prove Rust su 90.
- Tappa 2.5 fatta: schermate Importa e Sorgenti, scheda e catalogo ampliati; prova nel browser 19/19 con un GitHub finto locale.
- Tappa 2.6 fatta: corpus di 11 repository reali, 4.356 componenti, differenze col prototipo spiegate; ricerca sotto i 13 ms (`docs/phase-2-results.md`).

- Tappa 2.7 fatta sul PC (consenso scritto «sì, aggiorna»): build riuscita, P2-17 11/11 con GitHub vero (host api.github.com e codeload.github.com), Plutonio 0.2.0 installato, dati passati allo schema 2 con 30 componenti conservati.

## In corso
- Fase 3 chiusa (D-20). Fase 2 chiusa (D-18). Lavoro della Fase 3 sul ramo `fase3-verifica`.
- Tappa 3.6 fatta: corpus di 4.360 componenti verificato in 3,8 s; regole tarate (`2026-12-07.2`): bloccati per errore da 25 a 2, conflitti C-01 sbagliati da 318 a 0, soglia dei doppioni 0,7; le stelle non entrano negli esiti (121 prove Rust).
- Tappa 3.5 fatta: schermata Verifiche, sezione Verifica nella scheda con decisioni e conferma, filtri del catalogo (prova nel browser 24/24).
- Tappe 3.1–3.4 fatte: crate `plutonio-audit`, verifica nel core con decisioni, più plugin per cartella (118 prove Rust).
- Tappa 3.0 fatta: regole con fonti (`architecture/audit-rules.md`), schemi (84/84), migrazione 0003 (91 prove Rust). Dettagli in `docs/phase-3-results.md`.

## Non fatto, e perché
- Due workflow di `anthropics/claude-plugins-official` (`harden-scan`, `portfolio-assess`) restano bloccati per errore: citano una frase di attacco come esempio in una forma che la regola S-01 non riconosce come citazione.
- La finestra «Apri» e la build desktop con il nuovo plugin non sono provabili in cloud: si provano sul PC.
- **Dati delle app di prova della Fase 0** ancora sul PC in `%LOCALAPPDATA%\dev.plutonio.shellcmp.tauri` e `%APPDATA%\plutonio-shellcmp-electron`: cancellabili, serve il consenso di Valerio.

## Prossima azione
Fase 3 completa di prove (tappa 3.7 fatta sul PC il 2026-12-07: P3-15 23/23, Plutonio 0.3.0 installato, dati allo schema 3). D-20: Valerio ha chiuso la Fase 3 il 2026-12-07. D-08 decisa da Valerio il 2026-12-07: Claude Code già installato, con l'abbonamento (costi e condizioni in `docs/architecture-options.md` §7). Blueprint della Fase 4 scritto (`specs/phase-4-blueprint.md`, ramo `fase4-builder`) e approvato da Valerio il 2026-12-07 (D-21). Tappe 4.0–4.5 fatte (dettagli in `docs/phase-4-results.md`; 4.5: schermate del Builder, prova nel browser 30/30, cargo 158/158; 4.4: pacchetto generato, regole G, verifica Fase 3, `claude plugin validate --strict` e installazione nel profilo separato con Claude Code vero 2.1.337, salvataggio ed esportazione; cargo 155/155). Tappa 4.6 fatta il 2026-12-07 (P4-18: 5/5 pacchetti, 3 difetti corretti, cargo 160/160). Tappa 4.7 fatta il 2026-12-07 (build Windows 149/149, Plutonio 0.4.0 installato sul PC, dati allo schema 4, 91 componenti e 1 progetto conservati; P4-19 11/11). Riepilogo in `docs/phase-4-results.md`. D-22: Valerio ha chiuso la Fase 4 il 2026-12-07. Prossima: blueprint della Fase 5 (niente codice prima dell'approvazione).

Blueprint della Fase 5 scritto il 2026-12-07 (`specs/phase-5-blueprint.md`): installazione sicura nel Claude Code vero, ciclo di vita, autonomia e approvazioni; orchestratore in Fase 6 come nel §30 del master. Ciclo dei comandi `claude plugin` riprovato in cloud su Claude Code 2.1.337 (risultati nel §13 del blueprint). D-23: Valerio ha approvato il blueprint il 2026-12-07 («Approvo, inizia la Fase 5»). Tappa 5.0 fatta: 4 schemi nuovi (138/138), migrazione 0005 (cargo 164/164), ambito local provato dal vero in cloud (`docs/phase-5-results.md`). Tappa 5.1 fatta: adapter sul profilo vero in sola lettura (rilevamento, inventario, piano, anteprima, controllo di salute), cargo 174/174. Tappa 5.2 fatta: installatore (crate `app/installer`) con approvazione legata all'impronta, copia di sicurezza, applicazione passo per passo e ritorno indietro, provato anche con Claude Code vero in profili separati; cargo 182/182. Tappa 5.3 fatta: disattiva, riattiva, aggiorna, versione precedente, rimuovi, modifiche a mano (T-11), permessi nuovi (T-12), anche con Claude Code vero; cargo 187/187. Tappa 5.4 fatta: autonomia e permessi per azione (P5-11), installazione di skill, agent, comandi e plugin importati e approvati; cargo 190/190. Tappa 5.5 fatta: 7 comandi `install_*` nel contratto, schermata «Installati», anteprima e conferma, esito passo per passo, sezione nelle impostazioni, dettaglio nel registro; prova nel browser 36/36, cargo 191/191 (anche con Claude Code vero), schemi 151/151; «Aggiorna» non provato nel browser perché il Builder dà sempre 0.1.0. Tappa 5.6 preparata in cloud: corretta la rimozione dell'elenco di Plutonio dalle impostazioni dopo l'ultimo plugin; prova `installer/examples/p5_pc.rs` collaudata con Claude Code vero (23/23, 4/4, 6/6); script `p5_15_windows.ps1` e `p5_16_windows.ps1` pronti. P5-15 fatta sul PC il 2026-12-07 (lanciata da Valerio): 23/23, Claude Code vero identico a prima. Versione portata a 0.5.0 e script `p5_17_windows.ps1` pronto. P5-16 fatta sul PC il 2026-12-07 (lanciata da Valerio): installazione vera 4/4, plugin visto da Valerio nell'elenco dei plugin, rimozione 6/6, impostazioni equivalenti a prima. Tappa 5.6 conclusa. Tappa 5.7 fatta il 2026-12-07: Plutonio 0.5.0 installato sul PC (P5-17 11/11, schema 5, 91 componenti e 1 progetto conservati); una prova falliva su Windows (cartella scritta in due modi), corretta (commit ae259dd), cargo su Windows 180/180. Riepilogo in `docs/phase-5-results.md`. Valerio ha reinstallato la 0.5.0 con la correzione (build al commit 6c05a80) e ha chiuso la Fase 5 (D-24, 2026-12-07). Prossima: blueprint della Fase 6 (orchestratore), niente codice prima dell'approvazione.

Blueprint della Fase 6 scritto il 2026-12-07 (`specs/phase-6-blueprint.md`, ramo `claude/project-thread-mrz4ep` partito da `claude/project-thread-2g6wul`): orchestratore che fa lavorare Claude Code (`claude -p`, abbonamento) sui progetti di Valerio, un passo per sessione, con `--restricted`, strumenti esatti, solo componenti approvati via `--plugin-dir`, nessun comando né rete (niente sandbox su Windows), copia di lavoro e «Applica» con conferma, guardiano sugli eventi `stream-json`, verifica indipendente. Prova in cloud degli argomenti (senza modello: in cloud Claude Code non ha l'accesso) nel §13. In attesa dell'approvazione di Valerio: niente codice della Fase 6.
D-25: Valerio ha approvato il blueprint della Fase 6 il 2026-12-07 («Approvo, inizia la Fase 6»). Prossima: tappa 6.0. Tappa 6.0 in cloud fatta: 5 schemi nuovi (187/187), migrazione 0006 (cargo 198/198), versione dei plugin del Builder che cresce (0.1.0 → 0.2.0), script `p6_00_windows.ps1` pronto; risultati in `docs/phase-6-results.md`. Manca la prova breve sul PC (P6-00), con il sì di Valerio. P6-00 fatta sul PC il 2026-12-07 (lanciata da Valerio): tutto come atteso, 0,094 $ stimati; con `--restricted` il CLAUDE.md del progetto non viene letto. Tappa 6.0 conclusa. Tappa 6.1 fatta: crate `app/orchestrator` (profili di capacità, candidati), cargo 202/202.
- 2026-12-07: tappa 6.2 fatta (pianificatore, controllo del piano, approvazione), cargo 207/207. Prossima: 6.3 esecutore.
- 2026-12-07: tappa 6.3 fatta (esecutore, copia di lavoro, guardiano, limiti, Ferma), cargo 218/218. Prossima: 6.4 verifica e Applica.
- 2026-12-07: tappa 6.4 fatta (verifica indipendente, risultato, Applica/Torna indietro/Scarta), cargo 221/221. Prossima: 6.5 autonomia, consenso, centro di controllo.
- 2026-12-07: tappa 6.5 fatta (comandi task_*, autonomia, consenso, centro di controllo), cargo 223/223, schemi 194/194. Prossima: 6.6 schermate + e2e.
- 2026-12-07: tappa 6.6 fatta (schermata «Compiti», limiti nelle impostazioni, e2e P6-16), browser 40/40. Prossima: 6.7 prova vera sul PC (P6-17), build e aggiornamento a 0.6.0.
- 2026-12-07: tappa 6.7 preparata in cloud: versione 0.6.0, prova P6-17 (collaudata con claude finto 19/19) e script P6-18. Prossima: P6-17 sul PC con il sì di Valerio.
- 2026-12-07: P6-17 primo tentativo sul PC: sicurezza tutta a posto, ma passi di lettura mai verificabili (controllore senza i file letti); corretto, serve un nuovo sì per rilanciare.
- 2026-12-07: P6-17 superata sul PC al secondo tentativo (17/17, 0,168 $). Prossima: P6-18 build e aggiornamento a 0.6.0 con il sì di Valerio.
- 2026-12-07: P6-18 superata (build 210/210 su Windows, aggiornamento 11/11, Plutonio 0.6.0 sul PC, schema 6). Riepilogo della Fase 6 scritto. Prossima: chiusura della Fase 6 da parte di Valerio.
- 2026-12-07: D-26, Valerio ha chiuso la Fase 6 («Sì, chiudi la Fase 6»). Prossima: blueprint della fase successiva (master §30).

## Fase 7 (dal 7 dicembre 2026)
- Blueprint della Fase 7 (Second Brain, master §30) scritto in `specs/phase-7-blueprint.md`, partendo dal ramo della Fase 6 (commit 7efc951). In attesa dell'approvazione di Valerio: nessun codice della Fase 7 prima.
- Scelte proposte: tutto sul PC; ricerca per parole (FTS5) e per significato con modello locale `intfloat/multilingual-e5-small` (MIT) scaricato una volta con il sì di Valerio; domande con Claude Code solo con i pezzi scelti e il consenso del progetto; lezioni solo con approvazione.
- D-27: blueprint della Fase 7 approvato da Valerio il 7 dicembre 2026 (20:25 UTC). Prossimo: tappa 7.0.
- Tappa 7.0 in cloud: crate `plutonio-embed`, schemi 214/214, migrazione 0007, `cargo test` 235/235 (`docs/phase-7-results.md`). In attesa: P7-00 sul PC.
- P7-00 superata sul PC (20:39 UTC): significato 14/16 fra i primi 3 contro 3/16 per parole, 92 ms per 16 testi. Tappa 7.0 conclusa.
- 2026-12-07: P7-17 superata (27/27, 0,088 $), P7-18 superata (7/7 senza rete), P7-19 superata (250/250 su Windows, 12/12, Plutonio 0.7.0 sul PC, schema 7). Riepilogo in `docs/phase-7-results.md`.
- 2026-12-07: D-28, Valerio ha chiuso la Fase 7 («Sì, chiudi la Fase 7»). Prossima: blueprint della fase successiva (master §30), niente codice prima dell'approvazione.

## Fase 8 (dal 7 dicembre 2026)
- Blueprint della Fase 8 (multi-runtime e marketplace, master §30) scritto in `specs/phase-8-blueprint.md`, partendo dal ramo della Fase 7 (commit 2845a6d). Fonti esterne lette il 7 dicembre 2026 (§13). In attesa dell'approvazione di Valerio e della scelta del secondo programma per la prova vera: nessun codice della Fase 8 prima.
- D-29: blueprint della Fase 8 approvato da Valerio il 7 dicembre 2026 (21:44 UTC), con Gemini CLI per la prova vera. Prossimo: tappa 8.0.
- 2026-12-07: tappe 8.0–8.6 fatte in cloud (dettagli in `docs/phase-8-results.md`): portabilità ed esportazione delle skill, installazione in Gemini CLI e Codex, importazione dalle loro cartelle, raccolte firmate, automazioni ad app aperta, schermate. `cargo test` 285/285, browser 50/50, schemi 241/241.
- 2026-12-07: tappa 8.7 preparata in cloud: versione 0.8.0; prova `ecosystem/examples/p8_pc.rs` collaudata in cloud (Gemini finto, chiave non protetta di Linux, Claude Code finto); script `p8_14_windows.ps1` (-Step setup|test), `p8_15_windows.ps1`, `p8_16_windows.ps1` (e -Offline), `p8_17_windows.ps1`, `clean_tmp_windows.ps1`. Prossima: i sì scritti di Valerio, uno alla volta.
- 2026-12-07: prove sul PC della Fase 8: P8-14 13/14 (Gemini vede la skill; uso non provato perché Google ha chiuso l'accesso personale a Gemini CLI, D-29a), P8-15 14/14, P8-16 riuscita (0,043 $, senza rete 7/7), P8-17 12/12 (Plutonio 0.8.0 sul PC, 262/262 su Windows, schema 8), `.tmp` pulita (resta `ort-cache`). Riepilogo in `docs/phase-8-results.md`. Prossima: chiusura della Fase 8 da parte di Valerio (D-30).
- 2026-12-07: D-30, Valerio ha chiuso la Fase 8 («Sì, chiudi la Fase 8»). Prossima: piano della fase successiva (master §30), niente codice prima dell'approvazione.
- 2026-12-08: tappa 9.9 fatta in cloud (ponte con Claude Code: plugin `plutonio`, connettore `plutonio-brain`, note proposte col sì; T-39, T-40). `cargo test` 314/314, browser 51/51. Prossima: 9.10, poi prove sul PC (9.8). Dettagli in `docs/release-1.0-results.md`.
- 2026-12-08: tappa 9.10 fatta in cloud (ciò che c'era già in Claude Code: controllo, rimozione col sì con copia, «Rimetti com'era»; T-41). `cargo test` 315/315, browser 52/52. Prossima: prove sul PC (9.8), col sì di Valerio.
- 2026-12-08: R.UI fatta in cloud (menu a 6 sezioni, panoramica con stato reale, nuovo stile; D-42, D-43). `cargo test` 319/319, browser 55/55. Da vedere sul PC con la prossima build.
- 2026-12-08: «Prepara tutto» provato sul PC più volte e corretto (commit abbreviati, limite di GitHub → token di sola lettura D-41, marketplace intero non più installato, plugin della base copiati com'è, nomi riservati, doppioni); Valerio ha tenuto 7 plugin ufficiali in più. Primo avvio: «Accedi a Claude» e «Installa Claude Code». Interfaccia semplificata unita.
- 2026-12-08: R.2 collaudo unico sul PC (P5-15, P4-18, P8-15, P8-16 superate; P6-17 e P7-17 con controlli della prova da aggiornare e un «non verificato» voluto), profilo vero invariato; R.5 Plutonio 1.0.0 installato (16/16). R.4 guida `docs/guida-utente.md`. Prossimi: R.3 pulizia col sì, R.6 unione in `main` col sì.
- 2026-12-12: Plutonio 1.1.0 «Messa in sicurezza» fatto in cloud (blueprint `specs/release-1.1-blueprint.md`, D-55…D-57): T-47…T-59 in Rust, T-57/T-58 anche nel browser; prove in `docs/release-1.1-results.md`. Prossima: sul PC `r11_windows.ps1 -Step check`, `build_windows.ps1`, `-Step update`, «Ripara» e Pulizia, `-Step after` (T-60), col sì di Valerio.
- 2026-12-13: Plutonio 1.8.0 «Restyling completo, ottimizzazione e test» fatto in cloud (blueprint `specs/release-1.8-blueprint.md`, D-68, da `main` 1.7.6): sette sezioni, Panoramica con indicatori reali, operazioni con blocco (interfaccia e core), notifiche e Diagnostica. `cargo test` 430/430, e2e 68/68 (T-133…T-138), schemi 269/269. Prove in `docs/release-1.8-results.md`. Prossima: unione e T-139 su NZXT (`r18_windows.ps1`).
- 2026-12-17: Plutonio 1.8.7 «Ripristina» fatto in cloud (blueprint `specs/release-1.8.7-blueprint.md`, D-69, da `main` 1.8.6): scheda Claude Code › Ripristina che toglie tutti i componenti di Claude Code dopo una copia controllata, con «Rimetti com'era». `cargo test` 441/441 (T-149…T-153 con Claude Code 2.1.348 vero), e2e 69/69 (T-154), schemi 269/269. Prove in `docs/release-1.8.7-results.md`. Prossima: unione e T-155 su NZXT, poi Vale-Lab (`r187_windows.ps1`).
