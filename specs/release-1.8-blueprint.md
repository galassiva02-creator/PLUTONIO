# Blueprint di Plutonio 1.8.0 — Restyling completo, ordine delle funzioni, operazioni sicure e collaudo

**Versione:** 1.0 · **Data:** 2026-12-13 · **Stato:** APPROVATO da Valerio il 2026-12-13 19:23 UTC (D-68). Base di partenza aggiornata: main 1.7.6.
**Origine:** richiesta di Valerio del 13 dicembre 2026, 17:14 UTC, nel thread «Avviare la prossima fase di Plutonio» (restyling sulle 6 immagini di riferimento, riordino delle funzioni, prestazioni e operazioni simultanee, campagna di test, punto di ripristino, riepilogo finale).
Valgono tutte le regole già in vigore: D-40 e D-54 (consenso), D-55 («Ripara» non installa nulla di nuovo), D-56, D-59 (si spegne o si toglie solo ciò che sceglie Valerio), D-62 (moduli), D-67. La 1.8.0 **non** cambia che cosa Plutonio fa in Claude Code: cambia come si presenta, come si trovano le funzioni e come si comportano le operazioni.

> Sigle: **[Fatto]** = letto alla fonte o provato, con la data; **[INF]** = inferenza; **[Proposta]** = scelta che aspetta il sì.

## 0. Da dove si parte (13 dicembre 2026)

- **Punto di ripristino:** `main` = Plutonio 1.7.6 (commit `3192ad8`, PR 26–30: correzioni di Pulizia, Ripara, Verifica e moduli per progetto), installata su NZXT; tutte queste correzioni si conservano. La 1.8.0 si sviluppa sul ramo `claude/project-thread-na20ic`; `main` non si tocca fino al tuo sì sulla scheda di unione [Fatto]. (Il tag `ripristino-prima-di-1.8` è rifiutato dal proxy del cloud: il riferimento è il commit.) Su NZXT, prima di installare, lo script di aggiornamento fa la copia di sicurezza dei dati come nelle versioni precedenti.
- **Interfaccia:** React 19 + Vite, 31 file, circa 8.000 righe; nessuna libreria grafica; caratteri solo di Windows (l'app non scarica nulla) [Fatto].
- **Prove di partenza:** e2e **62/62 superate** sul ramo pulito, 13 dicembre 17:30 UTC [Fatto].
- **Problemi visti nell'analisi** [Fatto, lettura del codice e delle schermate]:
  1. La **Panoramica** è una colonna lunghissima: due avvisi, stato, 8 schede di area, poi Spazio, Hook, Moduli, Pulizia in blocco, Base e inventario, Monitoraggio, Azioni rapide. Le liste di plugin e skill stanno dentro la Panoramica.
  2. **Orchestratore, compiti e automazioni** sono nascosti in «Impostazioni › Processi interni»; Spazio, Hook, Moduli e Pulizia stanno solo nella Panoramica; Fonti e Catalogo sono separati da Importa.
  3. Le **notifiche** sono una sola riga in cima che ogni messaggio sostituisce; i dettagli tecnici degli errori non si vedono da nessuna parte.
  4. Le **operazioni** proteggono da doppio clic solo alcune azioni («Ripara», il controllo). Il core ha due istanze (una per le schermate, una per «Ripara»/«Prepara tutto»): mentre «Ripara» lavora, dalla Panoramica si può avviare una pulizia in blocco o accendere un modulo, cioè due modifiche a Claude Code nello stesso momento [Fatto, `desktop/src/main.rs`, `ecosystem/src/lib.rs`].
  5. Nessun **limite di tempo** sulle richieste al core; risposte arrivate dopo un cambio di schermata o fuori ordine possono sovrascrivere dati più nuovi (ricerche nel catalogo, nel Second Brain, filtri) [INF dal codice, da provare].

## 1. Che cosa si ottiene

### 1.1 Nuovo aspetto (ispirato alle immagini, non copiato)

- **Fondo chiaro grigio-perla** con una grande **sfumatura calda** (arancio → giallo) dietro la parte alta della Panoramica, molto morbida; **schede bianche** con angoli molto arrotondati (24–28 px), ombre leggere, molto spazio.
- **Icone dentro cerchi a filo** e un **pulsante tondo nero con la freccia** su ogni scheda per «apri il dettaglio».
- **Numeri grandi e sottili** (Segoe UI Variable Display Light) con l'unità piccola accanto («20/20 standard», «32 skill e plugin»), etichette brevi.
- **Menu in alto a pillole** (Panoramica, Claude Code, Libreria, Orchestratore, Second Brain, Verifiche, Impostazioni) al posto della colonna scura; in alto a destra pulsanti tondi per Diagnostica, Ripara e il nome del computer.
- Una **fascia scura in fondo alla Panoramica** per «Da fare» e «Attività recenti», con un solo accento arancio per ciò che richiede attenzione. Verde, giallo e rosso restano solo per lo stato e sempre insieme alla parola (accessibilità).
- Animazioni leggere (comparsa delle schede, passaggio fra sezioni, pressione dei pulsanti) **spente** se Windows chiede «riduci animazioni».
- Si adatta a **desktop (≥1360 px), notebook (1024–1366 px) e tablet (768–1024 px)**: il menu a pillole diventa scorrevole, le schede passano da 4 a 2 a 1 colonna.

### 1.2 Panoramica sintetica, solo dati veri

In alto: **un indicatore grande** dello stato generale (aree funzionanti su totali, dal controllo reale `setup_health_*`) con un arco, la data dell'ultimo controllo e i pulsanti «Verifica» e «Ripara (N)».
Sotto, **otto schede**, ognuna con il dato vero o «non disponibile» se il comando non risponde:
Orchestratore · Second Brain · Plugin · Connettori · Skill · Aggiornamenti (versione, base, ecosistema) · Errori (problemi aperti e ultimi errori della Diagnostica) · Più computer.
In fondo, nella fascia scura: **Da fare** (Quick Setup se incompleto, voci da pulire, compiti da applicare, note proposte, automazioni ferme) e **Attività recenti**.
Le schede lunghe di oggi (Spazio, Hook, Moduli, Pulizia in blocco, Base e inventario) **escono dalla Panoramica** e vanno nella sezione Claude Code; nella Panoramica resta solo il loro stato in una riga.

### 1.3 Funzioni riordinate (nessuna tolta)

| Sezione | Schede | Da dove vengono |
|---|---|---|
| **Panoramica** | — | Panoramica di oggi, alleggerita |
| **Claude Code** | Configurazione (Quick Setup) · Installati · Moduli · Hook · Spazio · Pulizia (voci vecchie + pulizia in blocco) · Base e inventario | Quick Setup, Installati, schede della Panoramica |
| **Libreria** | Catalogo · Importa · Fonti · Raccolte · Crea con Claude (Builder) | «Crea e importa» + «Fonti, catalogo e installati» |
| **Orchestratore** | Compiti · Controlli automatici · Altri programmi | «Impostazioni › Processi interni» |
| **Second Brain** | come oggi | — |
| **Verifiche** | come oggi | — |
| **Impostazioni** | Generali e copie · Più computer · Progetti · Registro attività · **Diagnostica** (nuova) | Impostazioni di oggi |

- Le liste lunghe (plugin, skill, connettori, componenti previsti, inventario) diventano **pannelli espandibili chiusi**, con **ricerca e filtri** (stato, origine, tipo) dove gli elementi sono più di 10.
- I dettagli tecnici (impronte, percorsi, comandi, caratteri) vanno in «Dettagli tecnici» richiudibili.
- Tutti i vecchi indirizzi interni (`catalog`, `tasks`, `computers`…) continuano a portare alla scheda giusta, così i collegamenti fra schermate e le prove non si rompono.

### 1.4 Operazioni sicure e notifiche uniche

- **Gestore delle operazioni** nell'interfaccia: ogni azione che cambia qualcosa ha un nome e un **gruppo**. Un pulsante premuto due volte non parte due volte (si disattiva e mostra «in corso»). Due operazioni dello **stesso gruppo** non partono insieme («Plutonio sta già cambiando Claude Code: aspetta che finisca Ripara»); gruppi diversi possono lavorare in parallelo (es. ricerca nel Second Brain mentre si importa).
  Gruppi: *Claude Code* (Ripara, Prepara tutto, installa, togli, pulizia, moduli, hook, spazio, base, allineamento) · *Second Brain* (indicizza, scarica il modello, importa note) · *Libreria* (importa, verifica, approva) · *Orchestratore* (avvia, applica, annulla un compito) · *Ecosistema* (sincronizza, crea, collega).
- **Lo stesso controllo nel core** per il gruppo Claude Code: mentre «Ripara» o «Prepara tutto» lavorano, i comandi che cambiano Claude Code dall'altra istanza rispondono «occupato» (`Conflict`) invece di sovrapporsi. È la sola modifica al core; non cambia che cosa i comandi fanno.
- **Risposte vecchie scartate:** ogni lettura ha un numero; se arriva una risposta più vecchia di quella già mostrata, o dopo aver lasciato la schermata, si ignora (niente dati obsoleti, niente aggiornamenti doppi).
- **Limiti di tempo:** le letture brevi hanno un limite (es. 20 s) e mostrano «non risponde, riprova»; le operazioni lunghe (che lavorano a passi) mostrano l'avanzamento e si possono **annullare** dove il core lo permette (importazione, verifica, Builder, compiti, Second Brain). Un errore di rete non blocca l'app.
- **Notifiche uniformi** in basso a destra, una per operazione, con quattro stati che si capiscono a colpo d'occhio: **in corso** (con avanzamento), **completata**, **non riuscita** (con «Vedi i dettagli»), **annullata**. Più notifiche si impilano; quelle riuscite si chiudono da sole.
- **Diagnostica** (Impostazioni): elenco delle ultime 200 operazioni con ora, durata, esito e, per gli errori, codice e dettagli tecnici del core; copia negli appunti; i segreti si mascherano come nel registro attività. Resta solo nella memoria dell'app (si svuota alla chiusura), non va in rete.
- **Prestazioni:** le sezioni si caricano solo quando si aprono (codice diviso per sezione), le letture della Panoramica partono insieme e si aggiornano senza ridisegnare tutto, le liste lunghe si mostrano a pezzi, la ricerca aspetta che si smetta di scrivere (circa 250 ms).

### 1.5 Campagna di test

- Tutte le prove esistenti: `cargo test` (421) ed e2e (62), aggiornate al nuovo aspetto senza togliere controlli.
- **Prove nuove e2e** (contro il core vero, come oggi): ogni sezione e scheda si apre senza errori; Panoramica con dati veri; ricerca e filtri; **doppio clic e invii ripetuti** su Ripara, verifica, importazione, pulizia, salvataggi; **operazioni incompatibili** avviate insieme (Ripara + pulizia in blocco, Ripara + modulo); **cambio pagina** durante un'operazione (deve continuare e la notifica restare); **annulla e riavvia**; **risposte fuori ordine** e **lente** (ritardi finti nel ponte di prova); **perdita di connessione** e **timeout** (core che non risponde); **modifiche simultanee** agli stessi dati (due salvataggi della stessa impostazione o progetto); schermate a **1920, 1366, 1024 e 820 px** con controllo che nulla esca dalla finestra.
- **Prova nel core** per il blocco del gruppo Claude Code (due istanze, una occupata).
- Schemi, `check_ui_text.py`, typecheck. Ogni problema trovato: causa, correzione, prova ripetuta. Nessuna prova dichiarata superata senza averla eseguita.
- Sul PC: build con `build_windows.ps1`, aggiornamento con uno script `r18_windows.ps1 -Step update`, controllo `-Step after` (Panoramica verde come nella 1.7.1, tutte le sezioni aperte). Nessuna prova usa l'abbonamento.

## 2. Fuori dalla 1.8.0

Nessun nuovo componente, plugin, connettore o hook; nessuna modifica a ciò che Plutonio installa o toglie; la Misura resta al 20 dicembre in un thread nuovo; Vale-Lab resta il passo successivo della 1.7; tema scuro completo non incluso (solo la fascia scura della Panoramica); nessun carattere scaricato.

## 3. Rischi

- **Prove e2e che dipendono dai testi e dalla struttura:** si aggiornano i selettori, non si tolgono i controlli; i vecchi indirizzi interni restano.
- **Blocco nel core troppo largo** (un comando legittimo rifiutato): l'elenco dei comandi del gruppo è scritto e provato uno per uno.
- **Aspetto su Windows** (caratteri, sfocature): si usano solo caratteri di Windows; la sfocatura dello sfondo è un'immagine CSS leggera, senza filtri pesanti.

## 4. Requisiti e prove

FR-081 Panoramica sintetica con otto indicatori reali · FR-082 sezioni riordinate, vecchie destinazioni valide · FR-083 ricerca e filtri sulle liste lunghe · FR-084 gestore delle operazioni con gruppi e blocco nel core · FR-085 notifiche a quattro stati e Diagnostica · FR-086 risposte vecchie scartate e limiti di tempo · FR-087 viste desktop, notebook, tablet.
T-132 Panoramica e sezioni · T-133 doppio clic e invii ripetuti · T-134 operazioni incompatibili (interfaccia e core) · T-135 cambio pagina, annulla, riavvia · T-136 risposte fuori ordine, lente, timeout, connessione persa · T-137 modifiche simultanee · T-138 viste a quattro larghezze · T-139 aggiornamento sul PC (`r18 -Step after`).
