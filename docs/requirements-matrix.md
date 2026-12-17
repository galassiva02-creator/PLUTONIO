# Matrice dei requisiti — PLUTONIO

**Versione:** 0.1 · **Data:** 7 dicembre 2026 · **Fonte:** `PLUTONIO_Progetto_Master_v0.3.md` (§17.1, §19, §12, §28, §30)
**Stato del documento:** bozza di discovery, in attesa di approvazione del product owner.

Legenda stato: **Confermato** = già deciso dall'utente nel master · **Proposto** = derivato dal master, da approvare con il blueprint di Fase 0 · **Rinviato** = fuori MVP.
I test `T-xx` rimandano agli scenari di `specs/acceptance-criteria.md` (corrispondono ai 18 casi del §28 del master).
Le fasi seguono la roadmap rivista del §30 (Fase 0–8), che prevale su quella del §10.

## 1. Requisiti utente (U)

| ID | Requisito | Modulo | Fase | Stato | Test |
|---|---|---|---|---|---|
| U-01 | App desktop autonoma | AI Workspace / Desktop Shell | 1 | Confermato; realizzato e installato il 2026-12-07 (`docs/phase-1-results.md`) | T-19 |
| U-02 | Second Brain ibrido (documenti + semantica + grafo) | Second Brain | 1 (schema) → 7 | Confermato | T-15, T-16 |
| U-03 | Claude Code primo ambiente supportato | Adapter Claude Code | 4 | Confermato | T-09 |
| U-04 | Architettura estendibile ad altri runtime, non implementati nell'MVP | Canonical Registry / Adapters | 1 → 8 | Confermato | revisione contratto adapter |
| U-05 | Ricerca autonoma su GitHub; stelle come segnale tra molti | Ecosystem Library | 2 | Confermato | T-20 |
| U-06 | Distinguere harness / trasversale / dominio | Library, Auditor | 2 | Confermato | T-02, T-03 |
| U-07 | Importare, catalogare, analizzare, confrontare, gestire | Library, Import Center, Auditor | 2–3 | Confermato | T-01, T-02, T-04 |
| U-08 | Creare plugin selezionando, componendo o generando | Plugin Factory | 4 | Confermato | T-07 |
| U-09 | Installare e configurare automaticamente | Component Installer | 5 | Confermato | T-09, T-10 |
| U-10 | Richiesta in linguaggio naturale, domande minime | Guided Builder | 4 | Confermato | T-07, T-08 |
| U-11 | Nessuna competenza tecnica richiesta all'utente | Guided Builder, UI | 4 | Confermato | T-07, T-08 |
| U-12 | Verifica, spiegazione, update, disattivazione, rimozione, rollback | Installer, Control Center | 5 | Confermato | T-09…T-12 |
| U-13 | BLAST metodo di delivery, A.N.T. modello organizzativo | Governance di progetto | 0 | Confermato | struttura workspace |
| U-14 | Discovery, schema dati, architettura e approvazione prima del codice | Governance di progetto | 0 | Confermato | questo gate |
| U-15 | Installare Plutonio su più computer collegati allo stesso ecosistema, con proposta "collegati / crea nuovo" sul PC nuovo e guida per ciò che manca | Ecosistema (nuovo) | 9 | Richiesto da Valerio il 2026-12-08; progettato in `specs/phase-9-blueprint.md`, non implementato | T-28, T-29, T-30, T-31, T-36 |
| U-16 | Primo avvio guidato e ripetibile su ogni PC nuovo (computer, Claude Code, Second Brain, orchestratore, plugin e skill, verifica finale) | Primo avvio (nuovo) | 9 | Richiesto da Valerio il 2026-12-08; progettato, non implementato | T-28, T-32, T-33 |
| U-17 | Catalogo non vuoto: base con una scheda per ogni componente del manuale iniziale e stato di preparazione esplicito | Library | 9 | Richiesto da Valerio il 2026-12-08; progettato, non implementato | T-34, T-35 |
| U-18 | Pulire da Plutonio ciò che non serve più (anche su un altro PC, come Vale-Lab) | Ecosistema | 1.1 | Fatto in cloud (2026-12-12; Pulizia con anteprima, copia, quarantena e ritorno indietro); sul PC con T-60 | T-58 |

## 2. Requisiti funzionali (FR)

| ID | Pri. | Requisito | Modulo | Fase | Stato | Test |
|---|---|---|---|---|---|---|
| FR-001 | P0 | Import GitHub e cartelle locali in sola lettura | Import Center | 2 | In realizzazione (D-17): cartella, .zip e GitHub fatti e provati in cloud; prova dal vero P2-17 da fare | T-01, P2-09, P2-10, P2-17 |
| FR-002 | P0 | Inventario file e rilevamento componenti senza eseguire script | Import Center / Parser | 2 | In realizzazione (D-17): provato in cloud | T-01, T-02, P2-01..P2-06, P2-11 |
| FR-003 | P0 | Distinguere tipo tecnico e ruolo funzionale | Library / Classificatore | 2 | In realizzazione (D-17): ruoli dedotti e correggibili | T-02, T-03, P2-07 |
| FR-004 | P0 | Conservare URL, commit SHA, checksum, licenza, timestamp, provenienza | Canonical Registry | 1–2 | In realizzazione (D-17) | T-06, T-16, T-20 |
| FR-005 | P0 | Ricerca per testo, categoria, host, dominio, compatibilità, rischio, stato | Library (FTS5) | 1 | Realizzato e provato il 2026-12-07 (rischio = presenza di superfici eseguibili; compatibilità in Fase 3) | T-21 |
| FR-006 | P0 | Duplicati e sovrapposizioni di base con evidenze | Compatibility Auditor | 3 | In realizzazione (D-19): regole R-01..R-04, C-01, C-02 in `architecture/audit-rules.md`; schema `relation` | T-04, T-05, P3-09, P3-12 |
| FR-007 | P0 | Rilevare Claude Code, versione e percorsi, dopo consenso | Adapter Claude Code | 4 | Nel blueprint della Fase 4 (proposto) | T-09 |
| FR-008 | P0 | Piano di installazione con anteprima modifiche | Installer | 5 | Proposto | T-09, T-17 |
| FR-009 | P0 | Installare in staging componenti approvate | Installer | 5 | Proposto | T-09 |
| FR-010 | P0 | Backup, applicazione, verifica, ripristino su errore | Installer | 5 | Proposto | T-10 |
| FR-011 | P0 | Guida in linguaggio naturale | Guided Builder | 4 | Nel blueprint della Fase 4 (proposto) | T-07, T-08 |
| FR-012 | P0 | Generare almeno una skill e un plugin Claude Code da specifica approvata | Plugin Factory | 4 | Nel blueprint della Fase 4 (proposto) | T-07, T-22 |
| FR-013 | P0 | Validare manifest, struttura, dipendenze, contenuti generati | Auditor / Adapter | 3–4 | In realizzazione (D-19) per i componenti importati: regole F, D, W, L; i contenuti generati in Fase 4 | T-22, P3-01 |
| FR-014 | P0 | Audit log delle operazioni | Control Center | 1 | Realizzato e provato il 2026-12-07 per le operazioni della Fase 1 | T-14, T-17 |
| FR-015 | P0 | Approvazioni e permessi per azione | Control Center | 1 → 5 | Proposto | T-17 |
| FR-016 | P0 | Separare non approvate da installabili | Library / Installer | 2 → 5 | Proposto | T-23 |
| FR-017 | P1 | MCP server, hook e dipendenze esterne nei casi supportati | Installer | post-MVP | Rinviato | T-12 |
| FR-018 | P1 | Update, downgrade, disattivazione, rimozione con protezione modifiche manuali | Installer | 5 (base) | Proposto (rimozione e disattivazione in MVP; downgrade P1) | T-11, T-12 |
| FR-019 | P1 | Analisi semantica avanzata di conflitti e duplicati | Auditor | post-MVP | Rinviato | T-04, T-05 |
| FR-020 | P1 | Memoria documentale e full-text con permessi per progetto | Second Brain | 1 (base) → 7 | In realizzazione (D-27) | T-15, T-16, P7-01…P7-06 |
| FR-021 | P1 | Ricerca semantica e knowledge graph | Second Brain | 7 | In realizzazione (D-27): ricerca per significato con modello locale | T-16, P7-04, P7-05, P7-12 |
| FR-022 | P1 | Task graph e orchestrazione controllata | Orchestrator | 6 | In realizzazione (D-25, `specs/phase-6-blueprint.md`) | T-13, T-17, T-18, P6-01…P6-18 |
| FR-023 | P1 | Incidenti, correzioni, proposte di lesson learned | Second Brain | 7 | In realizzazione (D-27) | T-24, P7-10, P7-11 |
| FR-024 | P2 | Adapter per altri runtime | Adapters | 8 | In realizzazione (D-29): skill portabili, adapter «cartella di skill» per Gemini CLI e Codex | P8-01…P8-08, P8-14 |
| FR-025 | P2 | Marketplace privato e distribuzione firmata | Distribuzione | 8 | In realizzazione (D-29): raccolte firmate dal PC; firma del programma fuori | P8-09, P8-15 |
| FR-026 | P2 | Scheduler e trigger remoti con policy dedicate | Trigger | 8 | In realizzazione (D-29): automazioni ad app aperta con tetto di consumo; trigger remoti fuori | P8-10…P8-12, P8-16 |
| FR-027 | P0 | Identità del PC e dell'ecosistema; repository GitHub privato (D-34) con un file per PC, cambi numerati e firmati; membri nuovi accettati da Valerio | Ecosistema | 9 | Progettato | T-29, T-30 |
| FR-028 | P0 | Piano di allineamento tra ecosistema e PC: riprendere dalla fonte o copiare, verifica rifatta sul PC, approvazione ereditata solo con impronte uguali, installazione con l'installatore della Fase 5 | Ecosistema / Installer | 9 | Progettato | T-31, T-35 |
| FR-029 | P0 | Primo avvio in sei passi con esito "a posto / da fare / non possibile", ripetibile senza reinstallare, riapribile dal menu | Primo avvio | 9 | Progettato | T-28, T-32, T-33 |
| FR-030 | P0 | Base dell'ecosistema (`ecosystem-base.json`) con scheda, fonte, tipo, dipendenze, compatibilità, installazione prevista, licenza e stato di preparazione; "installato" solo calcolato dai dati veri | Library | 9 | Progettato | T-34, T-35 |
| FR-031 | P0 | Connettori MCP aggiunti e tolti con `claude mcp add/remove` in ambito user; accesso fatto dalla persona in Claude, nessuna credenziale in Plutonio | Installer / Adapter | 9 | Fatto in cloud (tappa 9.6, D-40: aggiunta automatica, rimozione col sì); prova sul PC alla 9.8 | T-37 |
| FR-032 | P0 | Programmi esterni installati dal canale ufficiale con versione fissata (dal D-40 senza un sì per voce), anteprima, registrazione e disinstallazione col sì | Installer | 9 | Fatto in cloud (tappa 9.7); WinGet si prova sul PC alla 9.8 | T-38 |
| FR-033 | P0 | Plugin `plutonio` (orchestratore e agenti) generato dai componenti pronti e installato in ambito utente in Claude Code | Installer/Builder | 9 | Fatto in cloud (tappa 9.9); uso in Claude Code si prova sul PC alla 9.8 | T-39 |
| FR-034 | P0 | Connettore locale `plutonio-brain` (stdio) per usare il Second Brain da Claude Code, con consenso e proposte solo col sì | Second Brain | 9 | Fatto in cloud (tappa 9.9); stato «collegato» si prova sul PC alla 9.8 | T-40 |
| FR-035 | P0 | Componenti già presenti in Claude Code: lettura, verifica, proposta e rimozione reversibile con un sì per voce | Installer | 9 | Fatto in cloud (tappa 9.10); sul PC alla 9.8 | T-41 |
| FR-036 | P1 | Testi dell'interfaccia in italiano semplice e corretto per chi non è tecnico (guida `docs/ui-text-guide.md`) | Interfaccia | 1.0 | Fatto (2026-12-08, e2e 50/50) | controllo `check_ui_text.py` + prova nel browser |
| FR-037 | P0 | Regola generale delle autorizzazioni: configurazione standard in automatico; permesso solo per componenti nuovi (con spiegazione) e per le rimozioni (con motivo e conseguenze) | Installer / Orchestratore / Primo avvio | 9 | Progettato (D-40) | T-42 |
| FR-038 | P0 | Interfaccia semplificata: sei sezioni nel menu, dashboard iniziale con stato reale dell'ecosistema (quattro stati, controlli veri, riparazione), nessuna funzione persa | Interfaccia / Ecosistema | 1.0 | Fatto in cloud (2026-12-08; cargo 319/319, browser 55/55) | T-43, T-44, T-45, T-46 |
| FR-039 | P0 | Il consenso permanente vale solo per componenti nominati uno per uno nella base (D-54 punto 4); voci tolte dalla base ritirate anche dai dati | Core / Ecosistema | 1.1 | Fatto in cloud (2026-12-12) | T-47, T-48, T-49, T-50 |
| FR-040 | P0 | Un plugin o una skill con radice in una cartella di prova, di esempio, di cache o nascosta non è mai installabile | Verifica / Installer | 1.1 | Fatto in cloud (2026-12-12; regola S-10, `FIXTURE_COMPONENT`) | T-47, T-51, T-52 |
| FR-041 | P0 | Col consenso, le parti eseguibili non si copiano senza controllo; fino al registro degli hook non si installano in automatico | Installer | 1.1 | Fatto in cloud (2026-12-12; D-56) | T-47, T-53 |
| FR-042 | P1 | Pulizia con anteprima, copia di sicurezza, rapporto, quarantena e ritorno indietro | Ecosistema / Installer | 1.1 | Fatto in cloud (2026-12-12; cargo e browser) | T-58 |
| FR-043 | P0 | Connettore `plutonio-brain`: diagnosi completa, modo ridotto invece del fallimento, controllo con gli argomenti registrati | Second Brain / Installer | 1.1 | Fatto in cloud (2026-12-12); prova vera sul PC con T-60 | T-54, T-55, T-56, T-60 |
| FR-044 | P1 | «Ripara» 1.1.0 non cambia orchestratore né regola; ripara il connettore | Ecosistema | 1.1 | Fatto in cloud (2026-12-12; D-55) | T-57 |
| FR-045 | P0 | La base dice per ogni voce settore, livello, modulo, parti eseguibili, peso, licenza e uso, telemetria e commit; senza commit o con licenza `unknown` non si installa (S-08); le voci nuove solo dalla versione del loro passo | Core / Ecosistema / Installer | 1.2 | Progettato (D-58) | T-61, T-62, T-63, T-68 |
| FR-046 | P0 | `routing.json`, generato dalla base e controllato con uno schema, è l'unica fonte di «quale componente per quale lavoro» | Ecosistema | 1.2 | Progettato (D-58) | T-64, T-65, T-66 |
| FR-047 | P2 | La base ha un manifesto con impronta e firma Ed25519 (chiave delle raccolte, DPAPI); il canale di aggiornamento arriva con la 1.7.0 | Ecosistema / Dist | 1.2 | Progettato (D-58) | T-67 |
| FR-048 | P0 | La Panoramica mostra lo spazio occupato in Claude Code (descrizioni delle skill accese, agenti, hook, testo sempre caricato, connettori) con verde/giallo/rosso e ripartizione per plugin, contato in sola lettura | Ecosistema / UI | 1.3 | Progettato (D-59) | T-69, T-70, T-73 |
| FR-049 | P0 | Plutonio propone che cosa spegnere (pesanti non usati, doppioni, voci Specialistiche o Escluse), spegne con `claude plugin disable` solo ciò che Valerio sceglie e riaccende con un clic; i plugin di claude.ai solo mostrati | Ecosistema / Installer / UI | 1.3 | Progettato (D-59) | T-71, T-72, T-73, T-75 |
| FR-050 | P1 | Dopo un aggiornamento di Plutonio la Panoramica rifà subito il controllo rapido | UI / Ecosistema | 1.3 | Progettato (D-59) | T-74 |
| FR-051 | P1 | Plugin `plutonio` corto: orchestratore ≤ 3.000 caratteri, tabelle per settore da `routing.json`, regola ≤ 1.500 caratteri | Ecosistema | 1.4 | Progettato (D-60) | T-76 |
| FR-052 | P1 | Agenti `pianificatore`, `revisore` e quattro specialisti Standard con skill precaricate presenti sul PC | Ecosistema | 1.4 | Progettato (D-60) | T-77, T-78, T-79 |
| FR-053 | P1 | Standard completato senza doppioni (web-design-guidelines; Context7 col sì) e prova della Panoramica a due righe (app / Claude Code) | Ecosistema / UI | 1.4 | Progettato (D-60) | T-82 |
| FR-055 | P1 | Programma `plutonio-hook.exe` e plugin generato `plutonio-hooks` con H1–H5, interruttore per hook | Hook / Ecosistema | 1.5 | Progettato (D-61) | T-83, T-84, T-87, T-88 |
| FR-056 | P1 | Custode H2: conferma su file di Plutonio e comandi pericolosi, diniego su cancellazione del Second Brain e «scarica ed esegui»; regole di permesso approvate | Hook / Installatore | 1.5 | Progettato (D-61) | T-85, T-90 |
| FR-057 | P1 | Registro degli hook, inventario degli hook di terzi, accettazione per plugin, scheda «Hook» nella Panoramica | Ecosistema / UI | 1.5 | Progettato (D-61) | T-89 |
| FR-058 | P2 | Domande con `grilling` all'inizio del Full Workflow; RTK nello Standard | Ecosistema | 1.5 | Progettato (D-61) | T-91, T-92 |
| FR-059 | P1 | Hook avanzati H6–H11 in `plutonio-hook.exe`, registrati spenti e accendibili uno per uno | Hook | 1.6 | Progettato (D-62) | T-93 |
| FR-060 | P1 | Plugin di modulo generato `plutonio-mod-<id>` con specialista e kit riconfezionato (solo testi con licenza ammessa, provenienza, `LICENSES.md`) | Ecosistema | 1.6 | Progettato (D-62) | T-94, T-95 |
| FR-061 | P1 | Accensione di un modulo per tutto Claude Code o per un progetto (`--scope local` dalla cartella del progetto, con copia di `settings.local.json`); sezione Moduli con peso prima di accendere | Ecosistema | 1.6 | Progettato (D-62) | T-96, T-97, T-98 |
| FR-062 | P2 | Modulo `Design e Web`; prove gratuite sul PC del browser (a tre) e degli hook di Impeccable e security-guidance per progetto | Ecosistema | 1.6 | Progettato (D-62) | T-99, T-100, T-101 |
| FR-063 | P2 | Moduli `Sviluppo` e `Sicurezza`: specialista e kit riconfezionato (solo testo, licenze ammesse comprese CC BY-SA con citazione) | Ecosistema | 1.6 | Progettato (D-63) | T-102 |
| FR-064 | P2 | Plugin già installati e nominati nel modulo (`per_project`) accesi o spenti solo in un progetto registrato | Installatore, Ecosistema | 1.6 | Progettato (D-63) | T-103 |
| FR-065 | P2 | Connettore del modulo (Playwright MCP, versione fissata) collegato solo in un progetto, con copia di `~/.claude.json` | Installatore, Ecosistema | 1.6 | Progettato (D-63) | T-104 |
| FR-067 | P2 | Modulo `Marketing e SEO`: specialista e kit di sei guide di Marketing Skills, solo testo, con licenze | Ecosistema | 1.6 | Progettato (D-64) | T-107, T-111 |
| FR-068 | P2 | Il riconfezionatore salta i casi di prova dell'autore e toglie solo i programmi nominati nel campo `drop`, con una nota al loro posto | Ecosistema | 1.6 | Progettato (D-64) | T-107, T-108 |
| FR-069 | P2 | Instagram Agent installato spento e acceso solo per progetto; avviso del doppione `marketing` di claude.ai nella scheda Moduli | Installatore, Interfaccia | 1.6 | Progettato (D-64) | T-109, T-110, T-111 |
| FR-070 | P2 | Modulo `Video e Audio`: specialista `video` senza comandi, modulo anche senza guide riconfezionate | Ecosistema | 1.6 | Progettato (D-65) | T-112, T-116 |
| FR-071 | P2 | Un plugin altrui del modulo acceso per tutto Claude Code si spegne per tutti prima di accenderlo nel progetto; HyperFrames e FFmpeg Skill per progetto, con `HYPERFRAMES_NO_TELEMETRY` nel progetto | Ecosistema, Installatore | 1.6 | Progettato (D-65) | T-113, T-114, T-116 |
| FR-072 | P3 | Whisper installabile a richiesta dalla scheda del modulo, con l'installatore dei programmi e versione fissata | Ecosistema, Interfaccia | 1.6 | Progettato (D-65) | T-115 |
| FR-073 | P2 | Modulo `Ricerca e Dati`: specialista `ricerca` senza comandi né kit | Ecosistema | 1.6 | Progettato (D-66) | T-117, T-121 |
| FR-074 | P2 | Connettori remoti per progetto da un elenco fisso (Exa `https://mcp.exa.ai/mcp`, Firecrawl `https://mcp.firecrawl.dev/v2/mcp`), senza chiave, accesi e tolti dalla scheda Moduli | Ecosistema, Installatore, Interfaccia | 1.6 | Progettato (D-66) | T-118, T-119, T-121 |
| FR-075 | P3 | Crawl4AI solo scheda: nessun pulsante, mai installato da «Ripara» | Ecosistema | 1.6 | Progettato (D-66) | T-120 |
| FR-076 | P1 | Pulizia in blocco: caselle nell'elenco del contatore (solo voci fuori da Standard, moduli, Plutonio e `@synced`), un solo riepilogo e un solo sì, plugin disinstallati e skill spostate in copia, «Rimetti com'era» per ognuna | Ecosistema, Installatore, Interfaccia | 1.7 | Progettato (D-67) | T-122, T-127, T-130 |
| FR-077 | P1 | Base aggiornabile da una cartella scelta: controlli, «N voci cambiate», firma con la chiave del PC, base in uso sostituita, base precedente ripristinabile | Ecosistema, Distribuzione | 1.7 | Progettato (D-67) | T-123, T-124, T-128 |
| FR-078 | P2 | Inventario di hook, connettori, plugin e regole di permesso con impronta corta, nella Panoramica | Ecosistema, Interfaccia | 1.7 | Progettato (D-67) | T-126, T-128 |
| FR-079 | P1 | Ecosistema: base firmata, moduli accesi per tutto Claude Code e inventario condivisi; «Allinea» rigenera `plutonio`, `plutonio-hooks` e la regola con i percorsi del PC | Più computer | 1.7 | Progettato (D-67) | T-125, T-36, T-130 |
| FR-080 | P2 | Guida a schede per componente e tutorial in 12 passi, scritti dopo le prove, nel pacchetto di installazione | Documenti | 1.7 | Progettato (D-67) | T-130 |
| FR-081 | P1 | Panoramica sintetica con indicatori reali: Claude Code, Orchestratore, Second Brain, plugin, skill, connettori, aggiornamenti, errori; «Da fare» e attività recenti | Interfaccia | 1.8 | Fatto (D-68) | T-132, T-138 |
| FR-082 | P1 | Sette sezioni riordinate (Panoramica, Claude Code, Libreria, Orchestratore, Second Brain, Verifiche, Impostazioni); le funzioni di prima restano raggiungibili | Interfaccia | 1.8 | Fatto (D-68) | T-132, e2e esistenti |
| FR-083 | P2 | Ricerca e filtri sulle liste lunghe; elenchi lunghi in pannelli apribili; plugin spenti mostrati una volta sola («spento per tutti, acceso in N progetti») | Interfaccia, Ecosistema | 1.8 | Fatto (D-68) | T-132 |
| FR-084 | P1 | Gestore delle operazioni con gruppi: due modifiche a Claude Code non partono insieme, né nell'interfaccia né nel core (`cc_lock`); doppio clic e invii ripetuti danno una sola richiesta | Interfaccia, Ecosistema | 1.8 | Fatto (D-68) | T-133, T-134, `ecosystem/tests/t134_cc_lock.rs` |
| FR-085 | P2 | Notifiche a quattro stati (in corso, completata, non riuscita, annullata/non avviata) e sezione Diagnostica con i dettagli tecnici, segreti mascherati | Interfaccia | 1.8 | Fatto (D-68) | T-135, T-136 |
| FR-086 | P1 | Risposte vecchie scartate, limite di tempo per le letture, connessione persa spiegata; le operazioni continuano cambiando pagina | Interfaccia | 1.8 | Fatto (D-68) | T-135, T-136, T-137 |
| FR-087 | P2 | Viste per desktop, notebook e tablet senza scorrimento orizzontale | Interfaccia | 1.8 | Fatto (D-68) | T-138 |
| FR-088 | P1 | Anteprima in sola lettura di tutto ciò che «Ripristina» toglie da Claude Code e di ciò che resta, con il motivo | Installatore, Interfaccia | 1.8.7 | Fatto (D-69) | T-149, T-154 |
| FR-089 | P1 | «Ripristina» toglie plugin (per tutti e nei progetti), elenchi, connettori, skill, agenti, comandi, regole, istruzioni personali e hook, di Plutonio e non, solo dopo copia controllata e conferma scritta | Installatore | 1.8.7 | Fatto (D-69) | T-150, T-151, T-153, T-155 |
| FR-090 | P1 | «Rimetti com'era» riporta Claude Code e i dati di Plutonio allo stato della copia | Installatore | 1.8.7 | Fatto (D-69) | T-152 |
| FR-066 | P2 | Le voci che si accendono solo dai Moduli non contano come interventi della Panoramica né di «Ripara» | Ecosistema, Interfaccia | 1.6 | Progettato (D-63) | T-105, T-106 |
| FR-054 | P2 | Spegnere e togliere plugin di Plutonio senza riga d'installazione e plugin di altri marketplace; tabella «Installati» stabile | Installatore / UI | 1.4 | Progettato (D-60) | T-80 |

## 3. Requisiti non funzionali e invarianti (NFR)

Derivati dai principi guida (§1.3), sicurezza (§8, §22, §23), Second Brain (§24) e regole inderogabili (§27.2).

| ID | Requisito | Origine | Modulo | Fase | Test |
|---|---|---|---|---|---|
| NFR-01 | Nessuna esecuzione di codice del repository durante import e scansione statica | §6.2, §12 | Import Center | 2 | T-01 |
| NFR-02 | Campi sconosciuti restano `unknown`; le inferenze sono marcate con metodo e confidenza | §4.3, §20.2 | Registry | 1 | T-06 |
| NFR-03 | Local-first: catalogo, dati e ricerca funzionano senza rete | §1.3 | Persistence | 1 | T-25 |
| NFR-04 | Nessun segreto in log, report, prompt, file di progetto | §8.3 | Control Center | 1 | T-14 |
| NFR-05 | Esecuzione di codice non fidato solo in sandbox imposta dal sistema operativo; altrimenti stato "non verificato" | §8.2, D-008 | Sandbox Layer | 3 | T-26 |
| NFR-06 | Ogni transizione di stato è tracciata e non può saltare i controlli obbligatori | §20.4 | Registry | 1 | T-23 |
| NFR-07 | Rimozione solo dei file posseduti da Plutonio; stop su modifica manuale | §22.1 | Installer | 5 | T-11 |
| NFR-08 | Nessun componente può auto-approvarsi o modificare la propria policy di fiducia | §22.4 | Control Center | 3 | T-27 |
| NFR-09 | Retrieval filtrato prima per permessi e confini di progetto | §24 | Second Brain | 1 | T-15 |
| NFR-10 | Dichiarazione onesta: "non verificato / non supportato", mai "riuscito" simulato | §4.4, §21.1 | Adapter, UI | 4 | T-18 |
| NFR-11 | Le stelle GitHub non sono criterio di approvazione o sicurezza; metriche con timestamp e fonte | §5, §32 | Library | 2 | T-20 |
| NFR-12 | Nessun apprendimento automatico di regole permanenti | §1.3, §26.7 | Second Brain | 7 | T-24 |
| NFR-13 | Nessuna spesa, piano o invio dati a terzi senza consenso esplicito | §17.2, §27.2 | Control Center | sempre | T-17 |
| NFR-14 | Licenza registrata a livello di repository e, dove serve, di singolo file/skill | §8.4 | Library | 2 | T-06 |
| NFR-15 | Build installabile, aggiornabile e disinstallabile su Windows; backup ripristinabile | §29 | Desktop Shell | 1 → release | T-19 |
| NFR-16 | Ogni incidente di sicurezza registrato nel registro delle attività e nei documenti, con la procedura in sei passi | D-54; incidente INC-2026-12-12-01 | Control Center | 1.1 | T-59 |
| NFR-17 | La prova S-07 del piano di test (T-47) gira a ogni versione e deve dare 0 installazioni | `specs/release-1.1-blueprint.md` §10 | Tutti | sempre | T-47 |
| NFR-18 | Nei passi «dati» (1.2.0) Claude Code non cambia: testo generato identico e impronte di plugin, regole e impostazioni uguali prima e dopo | `specs/release-1.2-blueprint.md` §4 | Ecosistema | 1.2 | T-66, T-68 |
| NFR-19 | Il contatore non avvia Claude, non usa l'abbonamento e non cambia nulla; nella 1.3.0 Claude Code cambia solo in `enabledPlugins` per i plugin che Valerio sceglie di spegnere | `specs/release-1.3-blueprint.md` §3–§4 | Ecosistema | 1.3 | T-69, T-72, T-75 |
| NFR-20 | Nessun testo generato contiene nomi propri; il plugin `plutonio` passa `claude plugin validate --strict`; nessun agente ha lo strumento `Skill` | `specs/release-1.4-blueprint.md` §3 | Ecosistema | 1.4 | T-76, T-78, T-79 |
| NFR-21 | `plutonio-hook.exe` non apre rete né processi, non usa modelli, non restituisce mai `allow`, non scrive testi delle richieste nel registro; risponde in meno di 100 ms | `specs/release-1.5-blueprint.md` §3 | Hook | 1.5 | T-85, T-86, T-92 |
| NFR-22 | Accendere o spegnere un modulo non cambia lo Standard; il kit non contiene script; nessuna prova della 1.6.0 usa l'abbonamento; H6–H11 non avviano programmi | `specs/release-1.6-blueprint.md` §3, §5 | Ecosistema, Hook | 1.6 | T-93, T-95, T-97 |
| NFR-24 | Plutonio non esegue i programmi di Instagram Agent né li copia nei kit; nessun programma entra in un kit; nessuna prova della 1.6.2 usa l'abbonamento | `specs/release-1.6.2-blueprint.md` §3, §7 | Ecosistema, Installatore | 1.6 | T-108, T-109 |
| NFR-25 | Plutonio non esegue `hyperframes`, FFmpeg Skill né Whisper durante le prove; `settings.local.json` del progetto cambia solo in `enabledPlugins` e `env.HYPERFRAMES_NO_TELEMETRY`, dopo copia; nessuna prova della 1.6.3 usa l'abbonamento | `specs/release-1.6.3-blueprint.md` §3, §7 | Ecosistema, Installatore | 1.6 | T-113, T-114 |
| NFR-26 | Nessun indirizzo di connettore oltre ai due fissati; nessuna chiave né account; Plutonio non chiama Exa né Firecrawl; copia di `~/.claude.json` prima di ogni modifica, senza leggerne i valori; nessuna prova della 1.6.4 usa l'abbonamento | `specs/release-1.6.4-blueprint.md` §5, §6 | Ecosistema, Installatore | 1.6 | T-118, T-120 |
| NFR-27 | Nessuna base accettata senza firma di un PC membro e senza i controlli; nessuna rimozione senza il sì sull'elenco; copia prima di ogni scrittura in Claude Code; nell'ecosistema solo nomi e impronte, mai valori di configurazione, token o chiavi; nessuna prova della 1.7.0 usa l'abbonamento | `specs/release-1.7-blueprint.md` §3, §4 | Ecosistema, Più computer | 1.7 | T-122, T-124, T-125 |
| NFR-28 | «Ripristina»: nessun file cancellato (tutto spostato o copiato con impronta); accesso, cronologia e permessi mai toccati; nessuna operazione su Claude Code in parallelo; nessuna prova della 1.8.7 usa l'abbonamento | `specs/release-1.8.7-blueprint.md` §3, §4 | Installatore | 1.8 | T-150, T-153 |
| NFR-23 | Plutonio non installa né rimuove plugin altrui o connettori fuori da quelli nominati nel modulo; `~/.claude.json` cambia solo con `claude mcp add|remove`; nessuna prova della 1.6.1 usa l'abbonamento | `specs/release-1.6.1-blueprint.md` §4, §6 | Installatore | 1.6 | T-103, T-104 |

## 4. Copertura

- Aggiunti il 2026-12-07 (richiesta di Valerio, D-32): U-15…U-17 e FR-027…FR-030, con i casi T-28…T-36. Sono progettati, non implementati.
- Aggiunti il 2026-12-12 (Plutonio 1.1.0, blueprint `specs/release-1.1-blueprint.md`, D-55…D-57): U-18, FR-039…FR-044, NFR-16, NFR-17, con i casi T-47…T-60.

- Tutti i 14 requisiti U, i 26 FR e i 15 NFR hanno modulo, fase e almeno un test (esclusi i tre FR P2 rinviati alla Fase 8, per cui i test saranno definiti all'apertura della fase).
- I 18 scenari del §28 sono tutti assegnati ad almeno un requisito; sono stati aggiunti T-19…T-27 per coprire requisiti che il §28 non testava esplicitamente (build reale, metriche, ricerca, validazione dell'host, blocco dei non approvati, lezioni, funzionamento offline, sandbox, auto-approvazione).

## 5. Incongruenze trovate nel master (da sanare nella v0.4)

1. **Numerazione:** esistono due sezioni "3.3" (Component Installer e Compatibility Auditor); i moduli successivi sono sfalsati di uno.
2. **ID delle decisioni:** §13 e §31 usano gli stessi ID per decisioni diverse (per esempio D-007 è "secondo provider" nel §13 e "profilo di autonomia" nel §31; D-008 è "sandbox" nel §13 e "modello AI e costi" nel §31). `memory/decisions.md` propone un registro unico rinumerato.
3. **Roadmap:** §10 ha le fasi 0–7, §30 le fasi 0–8 con ordine diverso (adapter Claude prima dell'Installer; Orchestrator prima del Second Brain completo). Questa matrice adotta §30.
4. **FR-018 e FR-020** sono P1 nel §19 ma il §11 (MVP) chiede già rollback, storico e ricerca full-text: qui la parte base è portata nell'MVP e la parte avanzata resta P1.
- Aggiunti il 2026-12-12 (Plutonio 1.3.0, blueprint `specs/release-1.3-blueprint.md`, D-59): FR-048…FR-050, NFR-19, con i casi T-69…T-75.
- Aggiunti il 2026-12-12 (Plutonio 1.6.0, blueprint `specs/release-1.6-blueprint.md`, D-62): FR-059…FR-062, NFR-22, con i casi T-93…T-101.
- Aggiunti il 2026-12-13 (Plutonio 1.6.2, blueprint `specs/release-1.6.2-blueprint.md`, D-64): FR-067…FR-069, NFR-24, con i casi T-107…T-111.
- Aggiunti il 2026-12-13 (Plutonio 1.6.3, blueprint `specs/release-1.6.3-blueprint.md`, D-65): FR-070…FR-072, NFR-25, con i casi T-112…T-116.
- Aggiunti il 2026-12-13 (Plutonio 1.6.4, blueprint `specs/release-1.6.4-blueprint.md`, D-66): FR-073…FR-075, NFR-26, con i casi T-117…T-121.
- Aggiunti il 2026-12-13 (Plutonio 1.7.0, blueprint `specs/release-1.7-blueprint.md`, D-67): FR-076…FR-080, NFR-27, con i casi T-122…T-130.
- Aggiunti il 2026-12-17 (Plutonio 1.8.7, blueprint `specs/release-1.8.7-blueprint.md`, D-69): FR-088…FR-090, NFR-28, con i casi T-149…T-155.
- Aggiunti il 2026-12-13 (Plutonio 1.6.1, blueprint `specs/release-1.6.1-blueprint.md`, D-63): FR-063…FR-066, NFR-23, con i casi T-102…T-106.
- Aggiunti il 2026-12-12 (Plutonio 1.5.0, blueprint `specs/release-1.5-blueprint.md`, D-61): FR-055…FR-058, NFR-21, con i casi T-83…T-92.
- Aggiunti il 2026-12-12 (Plutonio 1.4.0, blueprint `specs/release-1.4-blueprint.md`, D-60): FR-051…FR-054, NFR-20, con i casi T-76…T-82.
- Aggiunti il 2026-12-12 (Plutonio 1.2.0, blueprint `specs/release-1.2-blueprint.md`, D-58): FR-045…FR-047, NFR-18, con i casi T-61…T-68.
