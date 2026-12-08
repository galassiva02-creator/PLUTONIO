# Piano: interfaccia più semplice — Plutonio 1.0 (tappa R.UI)

> Aggiunta al blueprint della rifinitura (`specs/release-1.0-blueprint.md`, D-31). Richiesta di Valerio dell'8 dicembre 2026, 11:50 UTC («Restyling dell'interfaccia e riorganizzazione della navigazione»). Stato: **approvato da Valerio l'8 dicembre 2026, 11:58 UTC** (scheda «Sì, procedi con il piano», D-42). Prova pratica dell'orchestratore solo con «Verifica completa»: D-43 (11:59 UTC). Il §4-bis viene dalla sua seconda richiesta delle 11:58 UTC («Dashboard: stato reale e funzionamento dell'ecosistema»).

## 1. Che cosa si ottiene

- Un menu con **sei sezioni**, nell'ordine chiesto: Quick Setup · Crea e importa · Fonti, catalogo e installati · Verifiche · Second Brain · Impostazioni e dati.
- Una **dashboard** che si apre all'avvio (non è una voce del menu; si torna lì dal logo).
- Uno **stile nuovo**, uguale in tutte le schermate: menu comprimibile con icone, schede, pulsanti e indicatori di stato coerenti.
- **Nessuna capacità persa**: nessun comando del core (IPC), servizio o codice viene cancellato. Le voci tolte dal menu diventano processi interni o pannelli dentro le sei sezioni.

## 2. Inventario delle 16 voci di oggi e dove finiscono

| Voce di oggi | Che cosa fa oggi | Dove finisce |
|---|---|---|
| Inizio | 4 numeri (catalogo, progetti, copia di sicurezza, registro) | Sostituita dalla **dashboard** |
| Prepara tutto | controllo del computer, configurazione standard, connettori, programmi, componenti previsti, più computer | **1. Quick Setup** (il pannello «Più computer» va in 6) |
| Crea | Builder: descrivi a parole, al massimo 5 domande, pacchetto e installazione | **2. Crea e importa**, scheda «Descrivi che cosa ti serve» (la prima) |
| Importa | da GitHub, cartella o .zip, in sola lettura | **2.**, scheda «Importa» |
| Raccolte | crea o importa raccolte firmate | **2.**, scheda «Raccolte» |
| Fonti | repository e versioni lette, aggiornamenti | **3. Fonti, catalogo e installati**, scheda «Fonti» |
| Catalogo | ricerca, filtri, scheda del componente | **3.**, scheda «Catalogo» (la prima), con in più lo stato di installazione in ogni riga |
| Installati | ciò che Plutonio ha messo in Claude Code + «Altro in Claude Code» | **3.**, scheda «Installati» |
| Altri programmi | skill copiate in Gemini CLI e Codex | **Tolta dal menu.** Il pulsante «Installa in un altro programma…» resta nella scheda del componente; l'elenco compare in «Installati» solo se ce n'è almeno una |
| Verifiche | controlli dei componenti, doppioni e contrasti | **4. Verifiche**, con sopra un nuovo pannello «Stato del sistema» (vedi §4) |
| Progetti | crea, rinomina, archivia, regole del progetto | **Tolta dal menu.** Elenco completo in 6 («Cartelle e progetti»); dove serve (Second Brain, installazione in un progetto) c'è «Nuovo progetto» sul posto |
| Compiti | chiedere un lavoro all'orchestratore su una copia del progetto | **Tolta dal menu: processo interno.** Il lavoro lo chiedi in Claude Code (plugin `plutonio`, D-38). Se un compito aspetta il tuo «Applica», compare nella dashboard come «Da decidere» e si apre lì |
| Automazioni | controlli e compiti ricorrenti | **Tolta dal menu: processo interno.** Plutonio attiva da solo i controlli ricorrenti senza costi (aggiornamenti delle fonti ogni giorno, nuova verifica quando cambiano le regole, Second Brain aggiornato), come prevede D-40. I compiti ricorrenti che usano l'abbonamento restano solo su tua richiesta. Lo storico è in 6, «Processi interni» |
| Second Brain | memoria, documenti, domande, lezioni, condivisione | **5. Second Brain** |
| Impostazioni e dati | autonomia, Crea, compiti, installazioni, copie di sicurezza, cartella dati | **6. Impostazioni e dati** |
| Registro attività | registro che non si può modificare | **6.**, scheda «Registro attività» |

Niente viene eliminato davvero: anche le funzioni tolte dal menu restano raggiungibili da un punto preciso (tabella sopra) e dalle prove automatiche.

## 3. Le sei sezioni

1. **Quick Setup.** Al primo avvio, o se un passo non è «A posto», è una guida in passi (computer, Claude Code, Second Brain, orchestratore, componenti, controllo finale) con un solo pulsante «Prepara tutto». Dopo la prima configurazione mostra invece un riepilogo con «Controlla l'installazione» e «Ripara» (rifà solo i passi non a posto, senza ripartire dal tutorial). Connettori, programmi e componenti previsti restano in pannelli richiudibili.
2. **Crea e importa.** In cima un'unica casella «Che cosa ti serve?»: il testo va al Builder, che fa il lavoro tecnico. Sotto, le schede Importa e Raccolte.
3. **Fonti, catalogo e installati.** Tre schede. Nel catalogo ogni riga mostra tipo, descrizione, versione e stato («Installato», «Da aggiornare», «Non installato», «Bloccato»); dipendenze e disponibilità sono nella scheda del componente, come oggi.
4. **Verifiche.** Nuovo pannello «Stato del sistema» con Claude Code, orchestratore (plugin `plutonio`), connettore del Second Brain, connettori, programmi e componenti installati, e un pulsante «Controlla tutto». Dove si può, «Ripara» sistema da solo (stessa regola D-40: solo cose non distruttive; per togliere qualcosa chiede sempre). Sotto, i controlli dei componenti di oggi.
5. **Second Brain.** Come oggi, con la scelta del progetto in alto e «Nuovo progetto» sul posto.
6. **Impostazioni e dati.** Schede: Generali (autonomia, Crea e Claude Code, compiti), Computer collegati, Copie di sicurezza e ripristino, Cartelle e progetti, Registro attività, Processi interni (storico di compiti e automazioni; in fondo «Altri programmi»).

## 4. La dashboard

Si apre all'avvio. Tutti i numeri vengono dai comandi veri del core (`app_status`, `setup_report`, `install_list`, `install_environment`, `audit_summary`, `brain_status`, `ecosystem_status`, `audit_list`): niente valori fissi o simulati; se un dato non è disponibile la scheda dice «non disponibile».

- **Stato generale:** Plutonio (versione), Claude Code, orchestratore, Second Brain, con un indicatore verde, giallo o rosso.
- **Componenti:** skill, plugin e connettori installati, e quanti hanno un problema.
- **Verifiche:** ultimo controllo e problemi trovati.
- **Installazioni:** computer collegati e stato della sincronizzazione.
- **Attività recenti:** le ultime 5 righe del registro.
- **Da decidere** (solo se c'è qualcosa): compiti che aspettano «Applica», automazioni ferme, componenti nuovi o rimozioni che aspettano il tuo sì.
- **Azioni rapide:** Avvia una verifica · Crea o importa · Vedi gli installati · Apri il Second Brain.
- Al primo avvio o con la configurazione incompleta, in cima c'è un riquadro grande «Completa la configurazione» che porta a Quick Setup. Dopo, la dashboard è solo monitoraggio.

## 4-bis. Stato reale dell'ecosistema (richiesta delle 11:58 UTC)

In cima alla dashboard una frase generata dai controlli veri, per esempio «Plutonio è operativo: tutti i componenti standard sono installati e funzionano» oppure «Plutonio è parzialmente operativo: servono 2 interventi», con data e ora dell'ultimo controllo e il pulsante «Verifica completa».

Sotto, sei righe: **Pacchetto standard · Claude Code · Orchestratore · Second Brain · Connettori · Skill e plugin**. Ognuna ha uno di quattro stati, con colore e parola: **Funzionante**, **Attenzione**, **Non funzionante**, **Non verificato**, e una frase breve in italiano. Ogni riga distingue quattro gradini: *installato*, *configurato*, *collegato*, *funzionante*. Un componente è «Funzionante» solo se supera il gradino più alto che si può provare; i file presenti da soli non bastano.

| Riga | Che cosa si controlla davvero (senza costi) |
|---|---|
| Claude Code | versione, accesso con l'abbonamento, controllo ufficiale (`claude doctor`), come il primo avvio |
| Pacchetto standard | ogni voce prevista della base: presa, verificata, installata e sana (stato «pronto» del piano D-40) |
| Skill e plugin | i file installati da Plutonio sono intatti **e** Claude Code li elenca come attivi (`claude plugin list --json`) |
| Connettori | Claude Code prova a collegarsi a ciascuno (`claude mcp get`): collegato, accesso da fare, non raggiungibile |
| Second Brain | database leggibile, motore e modello locali presenti, e una **prova di recupero**: cerca una voce già salvata e controlla che torni |
| Orchestratore | plugin `plutonio` attivo in Claude Code, connettore `plutonio-brain` collegato, prova del motore di Plutonio (piano e controlli su un esempio fisso, senza Claude), ultimo compito riuscito |

Per ogni problema la dashboard dice: che cosa non va, perché, se Plutonio lo sistema da solo (pulsante «Ripara»: rifà solo i passi non distruttivi della configurazione standard, D-40) o se serve te (per esempio l'accesso a un account in Claude Code), con un collegamento alla sezione dove approfondire. Il risultato si salva nel registro attività; il controllo è un nuovo comando del core in sola lettura (`health_check`, `health_last`), che riusa i controlli esistenti e non installa né cambia nulla.

## 5. Stile

Menu scuro compatto con icone (disegnate nel codice, nessun download), comprimibile a sole icone; schede bianche con angoli morbidi; un solo colore d'accento; indicatori di stato con colore **e** parola (non solo colore); schede (tab) uguali in tutte le sezioni; titoli più piccoli e spaziature regolari. Caratteri già presenti in Windows, come oggi. Testi secondo `docs/ui-text-guide.md` (FR-036), senza termini tecnici non necessari.

## 6. Come si lavora

- Interfaccia (`app/ui`) più un solo modulo nuovo del core in sola lettura per il §4-bis (`app/ecosystem/src/health.rs`): nessuna migrazione del database, nessun permesso nuovo.
- Ramo `claude/project-thread-w321ub`, partito da `claude/project-thread-a7h0u9` (7111580); unione con quel ramo prima della consegna, per non disturbare l'installazione sul PC in corso.
- Le vecchie destinazioni interne (`go("tasks")`, `go("catalog")`…) restano valide e portano alla sezione e alla scheda giuste: nessun collegamento interrotto.

## 7. Prove

- Le 52 prove nel browser di oggi, adattate al nuovo menu (devono restare tutte superate).
- **T-43** Menu: esattamente 6 voci, nell'ordine chiesto; comprimibile; la dashboard si apre all'avvio.
- **T-44** Nessuna funzione persa: per ognuna delle 16 voci di oggi la prova arriva alla sua funzione partendo dal nuovo menu; nessun pulsante porta a una schermata vuota o inesistente.
- **T-46** Stato reale: con un Claude Code finto si provano i quattro stati per ogni riga (per esempio file presenti ma plugin non visto da Claude Code = non «Funzionante»; connettore con accesso da fare = «Attenzione»; Second Brain senza voci = «Non verificato» per il recupero).
- **T-45** Dashboard con dati veri: i numeri mostrati coincidono con quelli restituiti dal core, prima e dopo un'importazione e un'installazione; al primo avvio c'è il riquadro di Quick Setup, a configurazione completa no.
- `check_ui_text.py` sui testi nuovi; immagini delle schermate allegate alla consegna. Requisito nuovo FR-038 in `docs/requirements-matrix.md`.
- Sul PC: si vede con la prossima build (`build_windows.ps1`), quando lo decidi tu.

## 8. Rischi

- Le prove di oggi cercano le voci del menu per nome: vanno aggiornate tutte insieme (lavoro, non rischio per i dati).
- Attivare da sole le automazioni senza costi cambia il comportamento: lo registro nel registro attività e si possono fermare da «Processi interni».
