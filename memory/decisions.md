# Registro delle decisioni (ADR) — PLUTONIO

**Aggiornato:** 7 dicembre 2026 · Fonte unica delle decisioni di progetto.

Stati: **Accettata** (approvata da Valerio) · **Proposta** (raccomandazione tecnica in attesa di approvazione) · **In attesa di risposta** (serve una scelta di prodotto) · **Rinviata**.
Approvate il 7 dicembre 2026: D-02, D-07, D-13, D-14, D-15, D-16, D-17, D-18, D-19, D-20, D-08, D-21, D-22, D-23 e D-24. Le altre sono quelle già fissate da Valerio nel master v0.3 o restano in attesa.

## Registro unico

Il master usa gli stessi ID per decisioni diverse nei §13 e §31. Questo registro li rinumera; la colonna "Master" indica l'origine.

| ID | Decisione | Proposta | Stato | Serve Valerio? | Master |
|---|---|---|---|---|---|
| D-01 | App autonoma o pannello di Claude Code | App desktop autonoma | **Accettata** (U-01) | No | §13 D-001, §31 D-001 |
| D-02 | Sistema operativo iniziale | Solo Windows nell'MVP | **Accettata** da Valerio il 7 dicembre 2026 | No | §13 D-002, §31 D-002 |
| D-03 | Framework desktop | Tauri 2, confermato dal prototipo su Windows del 7 dicembre 2026 | Proposta confermata dalle misure (ADR-003); approvazione con il blueprint di Fase 1 | No | §13 D-003, §31 D-003 |
| D-04 | Archivio dati, grafo, vettori | SQLite + FTS5 + nodi/archi; vettori rinviati | Proposta (ADR-004) | No | §13 D-004, §31 D-004 |
| D-05 | "SIGMA MCP" | Confermato: è **Figma MCP** (server remoto ufficiale `https://mcp.figma.com/mcp`) | **Risolta** da Valerio l'8 dicembre 2026 (00:21 UTC, risposta scritta «si è quello che intendevo») | No | §13 D-005, §31 D-005 |
| D-06 | Hostinger | Esiste un server MCP documentato da Hostinger; integrazione solo se richiesta | Rinviata (vedi nota) | Solo se serve | §13 D-006, §31 D-006 |
| D-07 | Profilo di autonomia predefinito | **Autonomo controllato** (scelta di Valerio; la proposta tecnica era Bilanciato). Restano sempre con approvazione le azioni "mai silenziose" di `architecture/security-model.md` §5 | **Accettata** da Valerio il 7 dicembre 2026 | No | §13 D-011, §31 D-007 |
| D-08 | Modello AI, provider e costi | Claude Code già installato sul PC, avviato da Plutonio in modalità non interattiva (`claude -p`) con l'abbonamento Claude di Valerio, dietro un'interfaccia `ModelProvider`. Costi e condizioni verificati il 7 dicembre 2026 in `docs/architecture-options.md` §7. Valerio ha scelto «Claude Code che hai già» sulla scheda «Quale "cervello" deve usare Plutonio per costruire i plugin con te?» (alternative: chiave API a consumo, modello locale) | **Accettata** da Valerio il 7 dicembre 2026 | No | §31 D-008 |
| D-09 | Sandbox su Windows | Nessuna esecuzione di codice importato nell'MVP; poi Windows Sandbox o WSL2 | Proposta (ADR-006) | Solo per abilitare funzioni di sistema | §13 D-008, §31 D-009 |
| D-10 | Multi-provider | Solo Claude Code nell'MVP; architettura ad adapter | **Accettata** (U-03, U-04) | No | §13 D-007, §31 D-010 |
| D-11 | Guided Builder conversazionale | Requisito | **Accettata** (U-10) | No | §13 D-009 |
| D-12 | Installazione automatica | Requisito; realizzata tramite marketplace locale e comandi ufficiali | **Accettata** come requisito; modalità: Proposta (ADR-005) | No | §13 D-010 |
| D-13 | Cartella di lavoro e uso di Git | Repository privato su GitHub nell'account di Valerio, con cronologia Git | **Accettata** da Valerio il 7 dicembre 2026. Repository: `galassiva02-creator/plutonio`, creato da Valerio e popolato il 7 dicembre 2026 | No | §27.3 |
| D-14 | Approvazione del blueprint di Fase 0 | Documenti di discovery approvati; autorizzato il prototipo tecnico usa-e-getta (non il codice dell'app) | **Accettata** da Valerio il 7 dicembre 2026 | No | §27.2 punto 2 |
| D-15 | Approvazione del blueprint di Fase 1 | `specs/phase-1-blueprint.md` approvato; autorizzato il codice dell'app entro il perimetro della Fase 1 (niente rete, niente processi esterni, niente import, niente installazioni di componenti) | **Accettata** da Valerio il 7 dicembre 2026 | No | §27.2 punto 2 |
| D-16 | Chiusura della Fase 1 | App installata sul PC e messa a disposizione di Valerio per la prova; alla richiesta «provalo e dimmi se va bene», con l'impegno di preparare poi il blueprint della Fase 2, Valerio ha risposto «ok». Letto come: Fase 1 accettata, si procede al blueprint della Fase 2 (**interpretazione di Claude**; non ha indicato modifiche) | **Accettata** da Valerio il 7 dicembre 2026 | No | Blueprint Fase 1 §15 |
| D-17 | Approvazione del blueprint della Fase 2 | `specs/phase-2-blueprint.md` approvato con la scheda «Approvo, inizia la Fase 2». Comprende l'accesso di rete in sola lettura verso GitHub, senza account né credenziali (§3 del blueprint), e nient'altro | **Approvata** da Valerio il 7 dicembre 2026 | No | Blueprint Fase 2 §15 |
| D-18 | Chiusura della Fase 2 | Plutonio 0.2.0 installato sul PC; alla richiesta «prova a importare un repository; se va bene scrivimi ok e chiudo la Fase 2» Valerio ha risposto «ok». Non è noto quale repository abbia provato. Restano dichiarati: P2-04 non provata su Windows, finestra «Apri» non provata da Claude | **Accettata** da Valerio il 7 dicembre 2026 | No | Blueprint Fase 2 §18 |
| D-19 | Approvazione del blueprint della Fase 3 | `specs/phase-3-blueprint.md` approvato con la scheda «Approvo, inizia la Fase 3». Comprende: nessuna esecuzione di codice importato, nessun modello di intelligenza artificiale, i componenti «bloccati» non si approvano; nessuna rete nuova, nessun costo | **Approvata** da Valerio il 7 dicembre 2026 | No | Blueprint Fase 3 §15 |
| D-20 | Chiusura della Fase 3 | Plutonio 0.3.0 installato sul PC con dati conservati (P3-15 23/23); tutte le prove del blueprint superate, limiti scritti in `docs/phase-3-results.md`. Valerio ha scelto «Sì, chiudi la Fase 3» sulla scheda «Chiudo la Fase 3 e passo a preparare la Fase 4?» | **Accettata** da Valerio il 7 dicembre 2026 | No | Blueprint Fase 3 §13–§14 |
| D-21 | Approvazione del blueprint della Fase 4 | `specs/phase-4-blueprint.md` approvato con la scheda «Approvo, inizia la Fase 4». Comprende: Plutonio avvia solo il comando `claude`, con le regole del §2 (ADR-011); si generano solo skill, agent e comandi; prova nel profilo separato, installazione vera in Fase 5; testo delle richieste mandato a Claude dopo consenso nell'app. Le prove sul PC con l'abbonamento richiedono un sì scritto | **Approvata** da Valerio il 7 dicembre 2026 | No | Blueprint Fase 4 §11 |
| D-22 | Chiusura della Fase 4 | Plutonio 0.4.0 con il Builder installato sul PC con dati conservati (P4-19 11/11); prova vera P4-18 con 5 richieste (5/5 pacchetti, difetti corretti); prove e limiti in `docs/phase-4-results.md`. Valerio ha scelto «Sì, chiudi la Fase 4» sulla scheda «Chiudo la Fase 4 del Builder e passo a preparare la Fase 5?» | **Accettata** da Valerio il 7 dicembre 2026 | No | Blueprint Fase 4 |
| D-23 | Approvazione del blueprint della Fase 5 | `specs/phase-5-blueprint.md` approvato con la scheda «Approvo, inizia la Fase 5». Comprende: modifiche al Claude Code vero di Valerio solo con i comandi ufficiali `claude plugin`, dopo anteprima e copia di sicurezza; solo componenti approvati e senza parti che eseguono codice; ambiti `user` (predefinito) e `local`; con «Autonomo controllato» installazione dopo «Installa», conferma sempre per prima installazione, rimozione, versione precedente e permessi nuovi; orchestratore in Fase 6 (master §30). Prove sul PC (P5-15, P5-16, P5-17) solo con un sì scritto | **Approvata** da Valerio il 7 dicembre 2026 | No | Blueprint Fase 5 §11 |
| D-24 | Chiusura della Fase 5 | Plutonio 0.5.0 con l'installazione sicura in Claude Code installato sul PC con dati conservati (P5-17 11/11, schema 5), poi ricostruito (commit 6c05a80, build e prove su Windows tutte riuscite) e reinstallato con l'ultima correzione; prove sul PC P5-15 23/23 e P5-16 (prima installazione vera e rimozione) riuscite; prove e limiti in `docs/phase-5-results.md`. Valerio ha scelto «Reinstalla, poi chiudi» sulla scheda «Chiudere la Fase 5?» | **Accettata** da Valerio il 7 dicembre 2026 | No | Blueprint Fase 5 §14 |
| D-25 | Approvazione del blueprint della Fase 6 | `specs/phase-6-blueprint.md` approvato con la scheda «Approvo, inizia la Fase 6». Comprende: Plutonio fa lavorare Claude Code (`claude -p`, abbonamento) sui progetti di Valerio, un passo per sessione con `--restricted` e strumenti esatti; solo componenti approvati e senza codice eseguibile, caricati con `--plugin-dir` solo per la sessione; nessun comando né rete per gli agenti (niente sandbox su Windows); modifiche su una copia di lavoro, progetto vero cambiato solo con «Applica», sempre con conferma e copia di sicurezza; consenso per progetto all'invio dei file a Claude; con «Autonomo controllato» avvio da solo dopo «Avvia» entro i limiti. Prove sul PC (6.0, P6-17, P6-18) solo con un sì scritto | **Approvata** da Valerio il 7 dicembre 2026 | No | Blueprint Fase 6 §12 |
| D-26 | Chiusura della Fase 6 | Fase 6 (orchestratore dei compiti) chiusa con la scheda «Sì, chiudi la Fase 6», dopo P6-00…P6-18 superate (P6-17 17/17 sul PC al secondo tentativo, P6-18 210/210 e 11/11) e Plutonio 0.6.0 installato sul PC con i dati allo schema 6. Limiti noti nel riepilogo di `docs/phase-6-results.md` | **Approvata** da Valerio il 7 dicembre 2026 | No | `docs/phase-6-results.md` |
| D-27 | Blueprint della Fase 7 | Approvato `specs/phase-7-blueprint.md` (Second Brain) con la scheda «Approvo, inizia la Fase 7»: tutto sul PC; ricerca per parole e per significato con modello locale scaricato una volta solo con il sì nell'app; domande a Claude Code con i soli pezzi scelti e consenso del progetto; lezioni solo con approvazione; isolamento per progetto | **Approvata** da Valerio il 7 dicembre 2026 (20:25 UTC) | No | `specs/phase-7-blueprint.md` |
| D-28 | Chiusura della Fase 7 | Fase 7 (Second Brain) chiusa con la scheda «Sì, chiudi la Fase 7», dopo P7-00…P7-19 superate (P7-17 27/27 e 0,088 $ sul PC, P7-18 7/7 a rete staccata, P7-19 250/250 e 12/12) e Plutonio 0.7.0 installato sul PC con i dati allo schema 7. Limiti noti nel riepilogo di `docs/phase-7-results.md` | **Approvata** da Valerio il 7 dicembre 2026 (21:39 UTC) | No | `docs/phase-7-results.md` |
| D-29 | Blueprint della Fase 8 | Approvato `specs/phase-8-blueprint.md` (altri programmi, raccolte firmate, automazioni) con la scheda «Approvo, prova con Gemini CLI»: skill portabili installabili in Gemini CLI e Codex con anteprima, copia di sicurezza e annullamento; plugin degli altri programmi solo esportati; raccolte firmate dal PC, nessuna pubblicazione da Plutonio; automazioni solo ad app aperta, compiti ricorrenti con sì e tetto di consumo; secondo programma per la prova vera P8-14: **Gemini CLI**, da installare solo con il sì scritto alla tappa 8.7 | **Approvata** da Valerio il 7 dicembre 2026 (21:44 UTC) | No | `specs/phase-8-blueprint.md` |
| D-29a | Esito della prova con Gemini CLI (P8-14) | Google non permette più a Gemini CLI l'accesso con account personale (errore «This client is no longer supported for Gemini Code Assist for individuals», visto sul PC il 7 dicembre 2026; https://github.com/google-gemini/gemini-cli/issues/28229). P8-14 chiusa con 13/14: installazione, elenco, disattivazione, riattivazione, rimozione e impostazioni invariate provate dal vero; uso della skill in una domanda **non provato** (limite scritto) | **Approvata** da Valerio il 7 dicembre 2026 (23:18 UTC, scheda «Chiudi così, con il limite scritto») | No | `docs/phase-8-results.md` |
| D-30 | Chiusura della Fase 8 | Fase 8 conclusa con Plutonio 0.8.0 sul PC (schema 8, 262/262 su Windows), P8-14 13/14 con limite scritto, P8-15 14/14, P8-16 riuscita, P8-17 12/12, `.tmp` pulita | **Approvata** da Valerio il 7 dicembre 2026 (23:35 UTC, scheda «Sì, chiudi la Fase 8») | No | `docs/phase-8-results.md` |
| D-31a | Dopo la Fase 8 | Il master finisce con la Fase 8: si fa una rifinitura verso Plutonio 1.0 senza funzioni nuove (alternative: solo unione in `main`, studio della firma a pagamento, pausa) | **Scelta** da Valerio il 7 dicembre 2026 (23:37 UTC, scheda «Rifinitura e versione 1.0») | No | `specs/release-1.0-blueprint.md` |
| D-31 | Piano della rifinitura verso la 1.0 | Approvato `specs/release-1.0-blueprint.md`: nessuna funzione nuova; tappe R.0-R.6 (inventario delle prove, prove mancanti, collaudo unico sul PC, pulizia dei dati di prova, guida, versione 1.0.0, unione in `main`); sì scritto a parte per R.2, R.3, R.5, R.6 | **Approvata** da Valerio il 7 dicembre 2026 (23:43 UTC, scheda «Approvo, inizia») | No | `specs/release-1.0-blueprint.md` |
| D-32 | Tre funzioni nuove nella 1.0 | Più computer collegati allo stesso ecosistema, primo avvio guidato e ripetibile, base dell'ecosistema con le schede del manuale iniziale: entrano nella 1.0 come Fase 9, prima del collaudo finale (alternativa: dopo la 1.0, in una 1.1) | **Scelta** da Valerio il 7 dicembre 2026 (23:44 UTC, scheda «Dentro la 1.0») | No | `specs/phase-9-blueprint.md` |
| D-34 | Come si scambiano la configurazione i PC | Repository GitHub privato creato da Valerio; token a grana fine limitato a quel repository (Contents read/write), salvato con DPAPI; scrittura solo lì (alternative: cartella sincronizzata, file portato a mano, che resta come riserva) | **Scelta** da Valerio il 7 dicembre 2026 (23:46 UTC, scheda «Repository GitHub privato») | No | `specs/phase-9-blueprint.md` §3.3 |
| D-33 | Blueprint della Fase 9 | Approvato `specs/phase-9-blueprint.md` (più computer su repository GitHub privato, primo avvio guidato in sei passi, base dell'ecosistema), comprese le due eccezioni: scrittura solo sul repository dell'ecosistema con token a grana fine di Valerio limitato a quel repository, e installazione di Claude Code con `winget install Anthropic.ClaudeCode`, sempre col sì | **Approvata** da Valerio l'8 dicembre 2026 (00:13 UTC, scheda «Approvo, inizia») | No | `specs/phase-9-blueprint.md` |
| D-35 | Connettori nella base | Valerio conferma (8 dicembre 2026, 00:21 UTC) i connettori di UI UX Pro Max, n8n e FFmpeg Skill, ElevenLabs e Hostinger: Plutonio li configura e l'accesso all'account lo fa la persona dentro Claude Code (`/mcp`); chiede inoltre che strumenti, framework e voci «solo riferimento» entrino nel pacchetto iniziale da installare. Come cambiano le regole di sicurezza: scheda D-36 | **Indicazione** di Valerio, regole da approvare con D-36 | Sì (D-36) | `specs/phase-9-blueprint.md` |
| D-36 | Connettori e programmi esterni nel pacchetto iniziale | Plutonio installa anche i connettori (MCP, con `claude mcp add --scope user`; accesso fatto dalla persona in Claude con `/mcp`) e i programmi esterni del manuale (strumenti, framework, modelli, app), dai canali ufficiali, con versione fissata, verifica, anteprima, registrazione e disinstallazione; **un sì di Valerio per ognuno**; avviso esplicito per ECC (oltre 1.000 skill e molti hook), MiroFish (AGPL-3.0) e RobustVideoMatting (GPL-3.0, non mantenuto) | **Approvata** da Valerio l'8 dicembre 2026 (00:22 UTC, scheda «Sì, con il mio sì per ognuno») | No | `specs/phase-9-blueprint.md` §5-bis |
| D-37 | Ambito d'installazione | Plugin, skill e connettori installati da Plutonio vanno **sempre in ambito utente (globale)** di Claude Code (`--scope user`, skill in `~/.claude/skills`), cioè disponibili in tutti i progetti; l'ambito `local` non si propone più come scelta predefinita | **Decisa** da Valerio l'8 dicembre 2026 (00:25 UTC, messaggio «tutti i plugin connettori ecc voglio che vengano installati global su claude») | No | `specs/phase-9-blueprint.md` |
| D-38 | Il ponte verso Claude Code | Valerio lavora sempre in Claude Code. Plutonio installa in ambito utente un suo plugin `plutonio` (skill orchestratore + agenti pianificatore e controllore, senza codice eseguibile, elenco generato dai componenti pronti) e un connettore locale stdio `plutonio-brain` verso il Second Brain, che resta in Plutonio (sola lettura, solo progetti col consenso, note nuove solo proposte e salvate col sì). Blueprint Fase 9 §5-ter, tappa 9.9, T-39/T-40 | **Decisa** da Valerio l'8 dicembre 2026 (scheda «Sì, nella Fase 9» 00:30 UTC; forma confermata con «ok va bene» 00:32 UTC) | No | `specs/phase-9-blueprint.md` |
| D-39 | Ciò che c'è già in Claude Code | Plutonio legge e verifica (in sola lettura, regole della Fase 3) plugin, skill e connettori già presenti in Claude Code non installati da lui, propone tenere/avvisare/togliere, e toglie solo con un sì per voce, con copia e «Rimetti com'era». Ambiti managed e project solo mostrati. Blueprint §5-quater, tappa 9.10, T-41 | **Decisa** da Valerio l'8 dicembre 2026 (scheda «Sì, nella Fase 9», 00:46 UTC) | No | `specs/phase-9-blueprint.md` |
| D-40 | Regola generale delle autorizzazioni | Tutto ciò che è già deciso per la configurazione standard (base dell'ecosistema, Second Brain, orchestratore, ponte verso Claude Code, skill, plugin, connettori e programmi previsti, dipendenze, cartelle, controlli, aggiornamenti e configurazioni non distruttivi) si fa **in automatico**, senza una conferma per passo, dopo la verifica della Fase 3; anche i componenti della base che contengono programmi (scheda del 2026-12-08 01:08 UTC). Plutonio chiede il permesso **solo** per (A) creare o aggiungere un plugin, una skill o un connettore **nuovo**, fuori dalla base, spiegando che cos'è, a che cosa serve e che capacità aggiunge a Claude Code; (B) togliere o eliminare da Claude Code un plugin, una skill o un connettore, dicendo quale, perché e con quali conseguenze. Riconosce ciò che è già installato e non lo reinstalla, registra tutto. Restano a Valerio gli accessi agli account e le richieste di Windows (UAC). Un componente bloccato dalla verifica non si installa mai. Blueprint §5-quinquies, T-42 | **Decisa** da Valerio l'8 dicembre 2026 (messaggio delle 00:59 UTC «Semplificazione delle autorizzazioni»; scheda «Sì, tutta la base in automatico», 01:08 UTC) | No | `specs/phase-9-blueprint.md` |
| D-41 | Token GitHub di sola lettura per prendere i componenti | Valerio incolla in «Primo avvio» un token a grana fine con accesso «Public repositories» (sola lettura, nessun permesso); Plutonio lo protegge con DPAPI (`keys/github-read-token`), lo manda **solo** all'API di GitHub nelle richieste di lettura, mai a codeload, ai reindirizzamenti, nei log o nel database; si toglie quando si vuole. Alza il limite da 60 a 5.000 richieste l'ora (documentazione GitHub sui limiti della REST API e sui token personali, consultata il 2026-12-08: https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api, https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/managing-your-personal-access-tokens). Insieme: archivi presi direttamente da codeload.github.com e commit interi nella base, così servono meno richieste | **Decisa** da Valerio l'8 dicembre 2026 (scheda «Sì, con un token di sola lettura», 11:55 UTC, dopo il limite raggiunto da «Prepara tutto») | No | `app/ecosystem/src/github_read.rs`, `app/fetch/src/lib.rs` |
| D-42 | Interfaccia semplificata (tappa R.UI) | Menu a sei sezioni (Quick Setup · Crea e importa · Fonti, catalogo e installati · Verifiche · Second Brain · Impostazioni e dati), dashboard all'avvio con lo stato reale dell'ecosistema (§4-bis), nuovo stile; Altri programmi, Progetti, Compiti e Automazioni escono dal menu e restano come processi interni o pannelli; i controlli ricorrenti senza costi si attivano da soli (D-40). Nessuna capacità cancellata. T-43…T-46, FR-038 | **Approvata** da Valerio l'8 dicembre 2026, 11:58 UTC (scheda «Sì, procedi con il piano») | No | `specs/ui-restyle-blueprint.md` |
| D-43 | Prova pratica dell'orchestratore nella verifica completa | Quando Valerio preme «Verifica completa», Claude Code svolge un piccolo compito di prova tramite l'orchestratore (usa un po' dell'abbonamento); i controlli automatici e la dashboard all'avvio usano solo controlli senza costi | **Decisa** da Valerio l'8 dicembre 2026, 11:59 UTC (scheda «Sì, solo con Verifica completa») | No | `specs/ui-restyle-blueprint.md` §4-bis |
| D-44 | Plugin ufficiali tenuti nella base | Dei plugin del marketplace ufficiale installati per errore da «Prepara tutto» restano nella base frontend-design, feature-dev, code-review, code-simplifier, pr-review-toolkit, security-guidance, typescript-lsp (+ programma typescript-language-server); gli altri si tolgono col sì | **Decisa** da Valerio l'8 dicembre 2026, 12:41 UTC (scheda «Tieni i 7 utili, togli il resto») | No | `docs/release-1.0-results.md` |
| D-45 | Unione della 1.0 in `main` (R.6) | Il ramo `claude/project-thread-a7h0u9` (Fasi 1–9, R.UI, Plutonio 1.0.0) si unisce in `main` con una pull request | **Decisa** da Valerio l'8 dicembre 2026, 17:37 UTC (scheda «Sì, unisci in main») | No | `specs/release-1.0-blueprint.md` R.6 |

**Nota D-06 (verificata il 7 dicembre 2026):** il centro assistenza di Hostinger documenta un "Hostinger API MCP Server" (pacchetto npm `@hostinger/mcp`, repository `hostinger/api-mcp-server`, server remoto `https://mcp.hostinger.com`), con autenticazione tramite token API o OAuth. Fonte: https://www.hostinger.com/support/11079316-hostinger-api-mcp-server/ . Non è stato installato né provato. Richiede credenziali: nessuna integrazione senza richiesta e consenso espliciti.

---

## ADR-001 — Dove vive il workspace di progetto

- **Stato:** Proposta (in attesa: D-13)
- **Contesto:** il §27.3 chiede di preparare il workspace "dopo aver verificato il percorso di lavoro e aver ricevuto il consenso necessario". Al momento non c'è alcuna cartella del computer collegata né un repository GitHub.
- **Decisione proposta:** creare il workspace documentale nella cartella condivisa del progetto (`PLUTONIO/`), che non tocca il computer di Valerio ed è reversibile. Non inizializzare Git e non copiare nulla sul computer finché Valerio non indica dove e non dà il consenso.
- **Alternative:** (a) cartella sul computer subito: richiede consenso che non c'è; (b) repository GitHub privato: richiede creazione di un repository, da chiedere.
- **Conseguenze:** i documenti sono già consultabili; storia delle versioni assente finché non si attiva Git.
- **Approvatore:** —

## ADR-002 — Roadmap di riferimento

- **Stato:** Proposta
- **Contesto:** il master contiene due roadmap (§10 con fasi 0–7 e §30 con fasi 0–8).
- **Decisione proposta:** vale il §30 ("roadmap rivista"), con le fondazioni del Second Brain nella Fase 1.
- **Alternative:** §10. Scartata perché il §30 la corregge esplicitamente.
- **Conseguenze:** adapter Claude e Builder (Fase 4) precedono l'Installer (Fase 5); l'Orchestrator è Fase 6.
- **Approvatore:** —

## ADR-003 — Shell desktop e linguaggi

- **Stato:** Proposta **confermata dalle misure** del 7 dicembre 2026 su Windows (`docs/prototype-results.md` §5)
- **Contesto:** D-03. Confronto in `docs/architecture-options.md` §2.
- **Decisione proposta:** Tauri 2, interfaccia React + TypeScript, core in Rust.
- **Alternative:** Electron (ripiego se l'avvio di processi esterni su Windows o il riuso di codice Node lo richiedono).
- **Motivazione:** modello di permessi dichiarativo, adatto a un'app che tratta contenuti non fidati e modifica la configurazione di un altro programma.
- **Conseguenze:** core in Rust; ecosistema più piccolo; alcune librerie JavaScript da riscrivere o eseguire come processo affiancato.
- **Verifica eseguita** il 7 dicembre 2026 sul computer di Valerio (Windows 11 Pro), Tauri 2.13.0 contro Electron 45.6.1: installer 2,61 MB contro 115,90 MB; app su disco 10,44 MB contro 357,74 MB; avvio 533 ms contro 419 ms; memoria a riposo 360 MB contro 324 MB; ricerca FTS5 sotto i 2 ms in entrambe; `git` e `claude` avviati senza problemi da entrambe. Il motivo previsto per il ripiego su Electron non si è presentato. Costo accettato: compilazione più lenta (70,7 s contro 28,4 s) e circa 100 ms in più all'avvio. Dettagli: `prototype/shell_comparison/RESULTS-windows.md`.
- **Approvatore:** —

## ADR-004 — Persistenza

- **Stato:** Proposta **confermata dalle misure** del 7 dicembre 2026 per testo e grafo (`docs/prototype-results.md` §3); parte vettoriale da valutare in Fase 7
- **Contesto:** D-04.
- **Decisione proposta:** un database SQLite per installazione (WAL), FTS5 per la ricerca testuale, grafo come tabelle di nodi e archi, file originali in archivio indirizzato per hash, vettori dietro un'interfaccia senza implementazione nell'MVP.
- **Alternative:** database a grafo dedicato, Postgres locale, servizio vettoriale separato.
- **Motivazione:** local-first, un solo file da salvare, nessun servizio da installare.
- **Conseguenze:** un solo scrittore per volta; interrogazioni a grafo profonde tramite query ricorsive.
- **Approvatore:** —

## ADR-005 — Meccanismo di installazione in Claude Code

- **Stato:** Proposta **confermata in pratica su Linux** il 7 dicembre 2026 con Claude Code 2.1.337 in profilo isolato (`docs/prototype-results.md` §4) **e su Windows** con la 2.1.332 in Git Bash (§5)
- **Contesto:** D-12. La documentazione ufficiale (letta il 7 dicembre 2026) descrive marketplace locali e comandi `claude plugin` non interattivi.
- **Decisione proposta:** Plutonio mantiene un marketplace locale in una cartella propria e installa, disattiva, aggiorna e rimuove tramite i comandi ufficiali. Non scrive mai nei registri interni di `~/.claude/plugins/`. Le skill singole possono andare in `~/.claude/skills/` o `.claude/skills/` con manifest dei file posseduti.
- **Alternative:** copia diretta dei file nella cache dei plugin e modifica manuale di `installed_plugins.json` (fragile e non documentata: scartata).
- **Conseguenze:** dipendenza dalla presenza e dalla versione del comando `claude`; installazione di hook e MCP di terzi esclusa dall'MVP.
- **Approvatore:** —

## ADR-006 — Esecuzione di codice non fidato

- **Stato:** Proposta
- **Contesto:** D-09. Windows Sandbox non è disponibile su Windows Home (fonte Microsoft, 7 dicembre 2026).
- **Decisione proposta:** nell'MVP Plutonio non esegue mai codice importato; i componenti che lo contengono restano "non verificati" per la parte di esecuzione. In seguito: Windows Sandbox (rete disattivata, cartelle in sola lettura) dove disponibile, WSL2 come ripiego, altrimenti nessuna esecuzione.
- **Alternative:** esecuzione in cartella temporanea (vietata dal master); AppContainer (complesso, da studiare).
- **Conseguenze:** l'MVP verifica staticamente; alcune garanzie arrivano dopo.
- **Approvatore:** —

## ADR-007 — Tipi di componente aggiuntivi

- **Stato:** Proposta
- **Contesto:** la documentazione di Claude Code prevede componenti non elencati nel master: stili di output, server LSP, monitor, eseguibili in `bin/`, temi, workflow, moduli.
- **Decisione proposta:** aggiungere `output_style`, `lsp_server`, `monitor`, `executable` al vocabolario dei tipi tecnici; riconoscerli sempre, perché monitor ed eseguibili sono superfici di rischio.
- **Approvatore:** —

## ADR-008 — Validazione propria prima di quella ufficiale

- **Stato:** Proposta
- **Contesto:** la prova del 7 dicembre 2026 mostra che `claude plugin validate` accetta con soli avvisi un evento di hook inesistente e non segnala un'intestazione YAML illeggibile in una skill.
- **Decisione proposta:** Plutonio valida con schemi propri, più severi, e usa il comando ufficiale come secondo controllo. Un avviso del comando ufficiale viene mostrato all'utente, non ignorato.
- **Approvatore:** —

## ADR-009 — Rilevamento dei duplicati

- **Stato:** Proposta, legata a D-08
- **Contesto:** sul corpus reale (1.280 skill con descrizione) il confronto a parole non trova coppie simili tra repository diversi, pur esistendo sovrapposizioni evidenti; il confronto per nome ne trova 4.
- **Decisione proposta:** nell'MVP il rilevamento dei duplicati usa nome, capacità dichiarate e un confronto di significato assistito da un modello linguistico; senza modello disponibile, l'esito è dichiarato "non verificato" anziché "nessun duplicato".
- **Approvatore:** —

## ADR-010 — Come si scarica da GitHub

- **Stato:** Accettata con il blueprint della Fase 2 (D-17, Valerio, 2026-12-07).
- **Contesto:** la Fase 2 importa repository GitHub in sola lettura. Un clone con `git` avvierebbe un programma esterno ed esporrebbe sottomoduli, filtri e configurazioni del repository.
- **Decisione:** tre richieste HTTPS anonime all'API REST di GitHub: dati del repository, risoluzione del riferimento nel commit di 40 caratteri, archivio `zipball` di quel commit. Solo `GET`, solo `api.github.com` e `codeload.github.com`, reindirizzamenti controllati uno per uno, nessuna credenziale. Il codice di rete vive solo nel crate `plutonio-fetch` (libreria `ureq` 3.6.0 con rustls).
- **Alternative:** avviare il `git` del PC (scartata: processo esterno); libreria Git in Rust (scartata: superficie più ampia, la storia non serve).
- **Conseguenze:** niente storia del repository e niente sottomoduli (restano riferimenti esterni); limite di 60 richieste l'ora per indirizzo IP senza credenziali. Da verificare dal vero sul PC (P2-17): host di destinazione del reindirizzamento dell'archivio e certificati TLS dietro eventuali antivirus.
- **Approvatore:** Valerio (D-17).

## ADR-011 — Come Plutonio usa Claude Code come modello

- **Stato:** Accettata con il blueprint della Fase 4 (D-21, Valerio, 2026-12-07); i punti «da provare» restano da verificare alla tappa 4.0.
- **Contesto:** D-08 sceglie il Claude Code già installato. Senza `--bare`, `claude -p` carica hook e server MCP della cartella in cui gira; `--bare` invece non usa l'abbonamento (https://code.claude.com/docs/en/headless, letto il 7 dicembre 2026).
- **Decisione proposta:** un solo lanciatore avvia l'eseguibile `claude`, senza shell, in una cartella vuota creata da Plutonio, con `--tools ""`, `--disallowedTools "mcp__*"`, `--permission-mode dontAsk`, `--strict-mcp-config`, `--disable-slash-commands`, `--system-prompt-file`, `--output-format json`, `--json-schema`, `--no-session-persistence`, `--model`; richiesta dallo standard input; `ANTHROPIC_API_KEY` tolta dall'ambiente; controllo preliminare con `claude -v` e `claude auth status`.
- **Alternative:** `--bare` con chiave API (scartata: contro D-08); chiamare direttamente l'API (scartata: serve una chiave).
- **Provato in cloud il 2026-12-07 (tappa 4.0, `docs/phase-4-results.md`):** con questi argomenti gli hook dell'utente partono; con `--setting-sources ""` no. Il lanciatore aggiunge quindi `--setting-sources ""`.
- **Da provare sul PC:** che con `--setting-sources ""` l'accesso dell'abbonamento funzioni; `--json-schema` con gli schemi del Builder; comportamento su Windows.
- **Approvatore:** Valerio (D-21).

- **D-46** (2026-12-08 20:43 UTC, Valerio, scheda «Sì, unisci in main»): la 1.0.1 (correzioni dopo l'uso sul PC: doppioni, «Ripara», claude-api) entra in `main` con la PR 3 (merge 15d9613).
- **D-47** (2026-12-08 20:47 UTC, Valerio, scheda «Aggiungi i 3 utili, lascia gli altri 2»): nella configurazione automatica entrano Remotion (skill ufficiali), Video Use (come skill) e FFmpeg Skill (con eccezione alla verifica approvata da Valerio, da limitare alla regola che la blocca); MiroFish e RobustVideoMatting restano fuori.
- **D-48** (2026-12-08 21:24 UTC, Valerio, nel thread): MiroFish, RobustVideoMatting, il connettore n8n e n8n Skills escono dal pacchetto standard (restano nel catalogo come riferimento).

## D-49 — Regole dell'orchestratore in Claude Code riviste (2026-12-08)

- **Approvata da:** Valerio, 2026-12-08 22:31 UTC (scheda «Sì, applicale tutte»).
- **Fonti lette il 2026-12-08:** https://anthropic.com/engineering/building-effective-agents, https://code.claude.com/docs/en/sub-agents, https://code.claude.com/docs/en/skills; raccolte diffuse (wshobson/agents, oh-my-claudecode) solo dalle descrizioni.
- **Che cosa cambia nel plugin `plutonio` (ecosystem/src/bridge.rs):** 1) l'elenco dei componenti pronti anche dentro l'agente pianificatore, che non vede la skill; 2) elenco per gruppi d'uso (categorie della base) con «usalo per» e nome da chiamare (`plugin:skill`); 3) lavori di 1-2 passi fatti subito, piano solo da 3 passi; 4) un componente per bisogno; 5) controllo con prove vere e ciclo correggi-ricontrolla al massimo 2 giri; 6) pianificatore (`tools: Read, Glob, Grep` + lettura del Second Brain, `model: inherit`) e controllore (`tools: Read, Glob, Grep`, `model: sonnet`) in sola lettura; 7) passi indipendenti in parallelo, Second Brain consultato all'inizio.
- **Versione:** 1.0.3.

## D-51 — Regola sempre attiva «Lavorare con Plutonio» in Claude Code (2026-12-11)

- **Approvata da:** Valerio, 2026-12-11 16:23 UTC (scheda «Sì, regola sempre attiva»).
- **Problema:** in Claude Code, chiedendo che cosa usa, Claude risponde che non usa né plugin, né skill, né il Second Brain. Le skill hanno solo la descrizione sempre in contesto e si aprono quando la richiesta le richiama; l'orchestratore era descritto per lavori da 3 passi in su.
- **Soluzione:** Plutonio scrive un file suo, `~/.claude/rules/plutonio.md` (regole utente, caricate in ogni sessione e in ogni progetto: https://code.claude.com/docs/en/memory, «User-level rules», letta il 2026-12-11). Solo testo, prima riga di riconoscimento; un file con lo stesso nome non di Plutonio non si tocca mai. Si scrive con «Prepara tutto»/«Ripara», si toglie se il ponte è escluso. La Panoramica la controlla (orchestratore «Attenzione» se manca, riparabile).
- **Codice:** ecosystem/src/bridge.rs (render_rule, rule_state, write_rule, remove_rule), prepare.rs (rule_step), health.rs.

## D-52 — Orchestratore in Claude Code: «Quando usare cosa» e regole riviste (2026-12-11)

- **Approvata da:** Valerio, 2026-12-11 ~17:10 UTC, nel documento «Regole di Plutonio in Claude Code» (https://claude.ai/artifact/R793gFJwQYHzk1QmDRrELQ): parti segnate in rosso, commento «l'orchestratore deve lavorare dentro Claude con tutte le regole su quali plugin e skill usare, in quali situazioni e momenti», risposte ai 5 punti.
- **Che cosa cambia (ecosystem/src/bridge.rs, routes.rs):** descrizione della skill «apri a ogni richiesta di lavoro» (non più «da 3 passi»); tabella «Quando usare cosa» per situazione (componente principale + aggiunte, solo voci pronte, anche programmi e connettori) e tabella dei momenti del lavoro, nella skill e nel pianificatore; si combinano componenti di situazioni diverse (non più «uno solo»); piano quando il lavoro usa più componenti o ha più passi; fino a 3 domande insieme all'inizio; fino a 3 giri di correzione; riga «Usati:» tenuta; controllore con il modello della sessione (model: inherit).
- **Versione:** 1.0.6.

## D-53 — Componenti «Sempre attivi» nell'orchestratore (2026-12-11)

- **Chiesto da:** Valerio, 2026-12-11 17:22 UTC («alcune skill/plugin dovrebbero essere usate sempre… esempio graphify; fai una ricerca approfondita e aggiorna le regole»). Da rivedere nel documento prima dell'unione in main (17:23 UTC).
- **Fonti (README letti il 2026-12-11):** Superpowers «The agent checks for relevant skills before any task» (hook SessionStart); Ponytail «Active every session»; Graphify «Make your assistant always use the graph» (`graphify query`); RTK hook che riscrive i comandi, o regola «prefer `rtk` commands»; Impeccable «design hook scans every UI file»; security-guidance e typescript-lsp agiscono su ogni modifica.
- **Scelta:** sezione «Sempre attivi» (ecosystem/src/routes.rs ALWAYS) nella skill e nel pianificatore, solo voci pronte, con l'ambito (ogni lavoro / codice / TypeScript / terminale / interfacce) e come usarle. Esclusi perché fanno la stessa cosa di uno già scelto: ECC, gstack, Agent Skills (metodo, come Superpowers), Hallmark e Taste (come Impeccable). Inferenza da verificare sul PC: Plutonio non installa hook (G-03), quindi la regola chiede a Claude di fare ciò che l'hook farebbe.

## D-54 — Nuova regola sugli hook (sostituisce G-03) e precisazione del D-40 (2026-12-12)

- **Approvata da:** Valerio, 2026-12-12 01:36 UTC, commento «va bene» sul punto 5 della relazione finale `/mnt/project-files/nuova-architettura/00-relazione-finale.md` (studio «Nuova architettura di Plutonio», documenti 07 e 10).
- **Prima:** G-03 (`architecture/generation-rules.md`) vietava hook, `.mcp.json` e script nei pacchetti di Plutonio; intanto, col consenso D-40, i plugin di terzi della base venivano copiati con i loro hook senza inventario (l'11 dicembre su NZXT circa 10 hook SessionStart e 29 hook del solo ECC).
- **Regola nuova:** 1) gli hook di Plutonio stanno solo nel plugin `plutonio-hooks` ed eseguono un solo programma di Plutonio, `plutonio-hook.exe` (forma exec, senza shell), con elenco chiuso H1–H11 (Standard H1–H5, Avanzato H6–H11, doc 07); 2) hook di terzi ammessi solo se elencati nel registro degli hook di Plutonio e accettati da Valerio per plugin, mostrando che cosa eseguono; RTK è l'eccezione dichiarata (riscrive i comandi); 3) mai hook che concedono permessi, scaricano o aggiornano, o chiamano modelli (`prompt`/`agent`); 4) il consenso permanente del D-40 vale solo per componenti nominati uno per uno nella base, non per tutto ciò che contiene un repository.
- **Effetto:** nessuno sul codice finché non si fa il passo 0/4 del piano (`12-piano-di-implementazione.md`), con blueprint approvato. Da aggiornare allora: `architecture/generation-rules.md` (G-03), `architecture/security-model.md`, `architecture/audit-rules.md`, `CLAUDE.md`.

## D-55, D-56, D-57 — Blueprint della 1.1.0 «Messa in sicurezza» approvato (2026-12-12)

- **Approvato da:** Valerio, 2026-12-12 01:58 UTC (scheda «Sì, approvo e inizia», con le tre scelte consigliate). Blueprint: `specs/release-1.1-blueprint.md`. Codice della 1.1.0 solo entro il suo perimetro.
- **D-55 (V-1):** nella 1.1.0 «Ripara» ripara il connettore `plutonio-brain`, i connettori e i controlli e scarica il modello locale se manca; non rigenera il plugin `plutonio`, non scrive `rules/plutonio.md`, non installa plugin, skill o programmi nuovi.
- **D-56 (V-2):** i plugin della base con hook, connettori o programmi non si installano più in automatico; restano «in attesa» con l'elenco di ciò che eseguono, fino al registro degli hook (1.5.0). Ciò che è già installato non si tocca.
- **D-57 (V-3):** se la diagnosi conferma che il connettore vede copie private dei dati nella cartella del pacchetto di Claude (ipotesi H2), Plutonio tiene sempre presenti `-wal` e `-shm` e le copie private si spostano in quarantena col sì di Valerio, mai cancellate.

## D-58 — Blueprint della 1.2.0 «Dati della base e routing.json» approvato (2026-12-12)

- **Approvato da:** Valerio, 2026-12-12 11:30 UTC (scheda «Sì, approvo e inizia»). Blueprint: `specs/release-1.2-blueprint.md`. Codice della 1.2.0 solo entro il suo perimetro.
- **V-1:** le voci nuove della base si installano solo dalla versione del passo che le usa (campo `rollout`): la 1.2.0 non cambia niente in Claude Code.
- **Regola S-08:** una voce installabile senza commit intero o con licenza `unknown` non si installa né si aggiorna; quelle già installate non si toccano.
- **Commit:** letti sul PC in sola lettura con il token D-41 (`r12_windows.ps1 -Step pin`), perché dal cloud l'API di GitHub per i repository di terzi risponde 403 (2026-12-12).


## D-59 — Blueprint della 1.3.0 «Contatore dello spazio e snellimento» approvato (2026-12-12)

- **Approvato da:** Valerio, 2026-12-12 13:59 UTC (scheda «Sì, approvo e inizia»). Blueprint: `specs/release-1.3-blueprint.md`. Codice della 1.3.0 solo entro il suo perimetro.
- **Contatore:** in sola lettura, senza avviare Claude: `description` + `when_to_use` delle skill accese tagliati a 1.536 caratteri; riferimento 200.000 token (elenco = 1% del contesto, verde ≤ 6.400 caratteri, rosso > 8.000; fonte code.claude.com/docs/en/skills, verificata il 2026-12-12).
- **V-1:** lo spegnimento si conferma da un elenco con caselle e un solo «Spegni i selezionati»; solo `claude plugin disable/enable` in ambito user; ogni voce ha «Riaccendi». Mai spenti da Plutonio: voci Standard, plugin `plutonio`, plugin arrivati da claude.ai (li spegne Valerio, approvazione 9).
- **V-2:** niente `skillOverrides` nella 1.3.0: Plutonio non scrive in `settings.json` di Claude Code.
- **Nessuna rimozione nuova** nella 1.3.0: si toglie (caso B del D-40) solo dopo il registro d'uso della 1.5.0.


## D-60 — Blueprint della 1.4.0 «Nuovo plugin `plutonio`» approvato (2026-12-12)

- **Approvato da:** Valerio, 2026-12-12 16:08 UTC (scheda «Sì, approvo e inizia», scelte consigliate). Blueprint: `specs/release-1.4-blueprint.md`. Codice della 1.4.0 solo entro il suo perimetro.
- **Plugin `plutonio` 1.4.N:** orchestratore con nucleo ≤ 3.000 caratteri e descrizione ≤ 300; tabelle `references/<settore>.md` ≤ 2.500 caratteri generate da `routing.json`; agenti `pianificatore` (sola lettura), `revisore` (ex `controllore`, sola lettura) e specialisti Standard `sviluppatore`, `frontend`, `ricercatore`, `debugger` con `skills:` precaricate (solo se presenti sul PC) e senza lo strumento `Skill`; regola `rules/plutonio.md` ≤ 1.500 caratteri; nessun nome proprio nei testi generati. Gli specialisti hanno `Edit`, `Write`, `Bash`, `PowerShell` (regola G-14): il limite resta nei permessi di Claude Code e, dalla 1.5.0, nel custode H2.
- **V-1:** Context7 sì (caso A del D-40: connettore nuovo, ambito user), dopo la verifica alla fonte di che cosa manda fuori.
- **V-2:** regole di Ponytail (MIT) come testo negli agenti che scrivono codice; il plugin `ponytail` (3 hook) si spegne con «Spegni», reversibile.
- **V-3:** prova guidata T-81 con l'abbonamento, fatta da Valerio dopo l'aggiornamento.
- **V-4:** l'orchestratore dell'app non legge ancora `routing.json` (3b rimandato).
- **Fine del limite D-55:** «Ripara» e «Prepara tutto» tornano a rigenerare plugin `plutonio` e regola.
- **Scostamento dal piano:** RTK rimandato alla 1.5.0 (ha hook: «in attesa» per D-56). `mattpocock-skills` e `frontend-design` arrivano già da claude.ai su NZXT: non si reinstallano.


## D-61 — Blueprint della 1.5.0 «Hook di Plutonio e registro degli hook» approvato (2026-12-12)

- **Approvato da:** Valerio, 2026-12-12 19:41 UTC (scheda «Sì, approvo con le consigliate»). Blueprint: `specs/release-1.5-blueprint.md`. Codice della 1.5.0 solo entro il suo perimetro.
- **Programma `plutonio-hook.exe`** (crate `app/hook`): lo avvia Claude Code come hook in forma exec, non Plutonio; niente rete, nessun processo, nessun modello; scrive solo nella cartella dati di Plutonio; uscita sempre 0; mai `allow`; fail-open tranne i gestori di H2 sui file di Plutonio (`onFailure: "block"`, risposta 11).
- **Plugin generato `plutonio-hooks`** (solo `hooks/hooks.json`, senza BOM, separato da `plutonio`) con H1 `avvio`, H2 `custode`, H3 `memoria-compattazione`, H4 `registro-uso`, H5 `indizio-richiesta`; interruttore per hook in `hooks-state.json`. È nella base dalla 1.5.0: «Ripara» lo installa (D-40).
- **Registro degli hook** `hooks-registry.json` con schema; **inventario** degli hook di terzi; **accettazione per plugin** (fine del D-56 per le voci accettate).
- **Regole di permesso** (risposta 11): `deny` su `~/.ssh/**` e `~/.aws/**`, `ask` su `git push`, con copia di `settings.json`.
- **`grilling` nel Full Workflow:** l'orchestratore, nella sessione principale, fa al massimo 5 domande con `mattpocock-skills:grilling` prima del pianificatore (lavori oltre 5 passi o su richiesta); ripiego a 3 domande senza la skill.
- **V-1:** RTK sì (`winget install rtk-ai.rtk`, `rtk init -g` con copia di `settings.json` e `CLAUDE.md`, niente proxy né pipeline, telemetria spenta): unico hook di terzi accettato in automatico nello Standard.
- **V-2:** superpowers e gstack si tolgono (caso B, reversibile); security-guidance e impeccable si spengono fino alla 1.6.0 (poi solo per progetto, risposta 14).
- **Misure preliminari (r15, 2026-12-12):** hook `.exe` 29 ms, campo `tool_input.skill`, filtri `if` con `//` e `~/` efficaci, 17 hook di terzi all'avvio (2,3 s).

## D-62 — Blueprint della 1.6.0 «Moduli Avanzati (primo gruppo: Design e Web)» approvato (2026-12-12)

- **Approvato da:** Valerio, 2026-12-12 23:21 UTC (scheda «Sì, approvo con le consigliate»). Blueprint: `specs/release-1.6-blueprint.md`. Codice della 1.6.0 solo entro il suo perimetro.
- **Moduli come plugin generati** `plutonio-mod-<id>` (solo testo: specialista, kit riconfezionato, tabella di settore), installati spenti in ambito `user`, accesi con `claude plugin enable` per tutto Claude Code o con `--scope local` dalla cartella del progetto (verificato con Claude Code 2.1.346 il 2026-12-12), copia di `settings.local.json` prima. Accendere e spegnere non tocca lo Standard (risposta 14).
- **Riconfezionamento:** solo testi, solo licenze che lo permettono, provenienza in ogni file e `LICENSES.md`; `canvas-design` (licenza sconosciuta) resta skill a sé.
- **Primo modulo `Design e Web`:** `plutonio:designer`, kit con 5 skill di Emil Kowalski e `react-best-practices`, `canvas-design`, browser scelto dalla prova a tre, Figma e Hostinger, Impeccable solo per progetto (pesa 12.793 caratteri, misurati).
- **Hook H6–H11** scritti e registrati **spenti**; si accendono uno per uno dopo la Misura, col sì (scelta del 2026-12-12 16:34 UTC). H8 solo testo, nessun programma avviato.
- **V-1:** UI UX Pro Max fuori dal modulo, «a richiesta» (caso A): ha script e connettori `@latest`.
- **V-2:** prova a tre del browser **senza modello** (avvio, strumenti, peso, isolamento); la parte con Claude al lavoro va nella Misura.
- Gli altri moduli nelle 1.6.x (Sviluppo e Sicurezza 1.6.1, Marketing 1.6.2, Video 1.6.3, Ricerca 1.6.4), ognuno con un blueprint corto; `Automazioni` resta con le automazioni dell'app.

## D-63 — Blueprint della 1.6.1 «Moduli Sviluppo e Sicurezza» approvato (2026-12-13)

- **Approvato da:** Valerio, 2026-12-13 00:38 UTC (scheda «Sì, approvo con le consigliate»). Blueprint: `specs/release-1.6.1-blueprint.md`. Codice della 1.6.1 solo entro il suo perimetro.
- **Modulo `Sviluppo`** (`plutonio-mod-sviluppo`): specialista `sviluppatore-esperto` e kit con `supabase-postgres-best-practices` (MIT), `find-bugs` e `claude-settings-audit` (Sentry, Apache-2.0); Expo, Superpowers e Supabase MCP fuori.
- **Modulo `Sicurezza`** (`plutonio-mod-sicurezza`): specialista `revisore-sicurezza` in sola lettura e kit con `differential-review`, `sharp-edges` (Trail of Bits, CC BY-SA 4.0) e `security-review` (Sentry, materiale OWASP CC BY-SA 4.0), con citazione e stessa licenza; esclusi i componenti con codice (supply-chain-risk-auditor, insecure-defaults, skill-scanner, audit di Cloudflare).
- **V-1:** uno specialista dentro ogni modulo (si spegne con il modulo).
- **V-2:** Playwright MCP 0.0.87 (`--isolated`) collegato con `claude mcp add --scope local` solo nei progetti con `Design e Web` (caso A, connettore nuovo approvato); copia di `~/.claude.json` prima, senza leggerlo.
- **Plugin altrui per progetto:** solo plugin già installati e nominati nel campo `per_project` del modulo (`impeccable`, `security-guidance`), con `claude plugin enable|disable --scope local`; nessuna installazione né rimozione.
- **Correzione:** le voci bloccate da `module` non contano come interventi della Panoramica né di «Ripara».

## D-64 — Blueprint della 1.6.2 «Modulo Marketing e SEO» approvato (2026-12-13)

- **Approvato da:** Valerio, 2026-12-13 01:57 UTC (scheda «Sì, con le consigliate»). Blueprint: `specs/release-1.6.2-blueprint.md`. Codice della 1.6.2 solo entro il suo perimetro.
- **Modulo `Marketing e SEO`** (`plutonio-mod-marketing-seo`): specialista `marketing-seo` (senza comandi) e kit con `seo-audit`, `ai-seo`, `content-strategy`, `pricing`, `copywriting`, `social` di `coreyhaines31/marketingskills` `64d38bd` (MIT).
- **Riconfezionatore:** i casi di prova dell'autore (`evals/*.json`) si saltano; un programma resta motivo di rifiuto salvo che la scheda del modulo lo nomini nel campo `drop` (oggi solo `ai-seo/scripts/check-ai-crawlers.mjs`): non si copia e al suo posto c'è una nota.
- **V-1:** Instagram Agent (`Jakeschincariol/instagram-agent-skill` `d03c56b`, MIT, programmi Python senza rete) consenso nominato (D-54): installato spento nel marketplace locale e acceso solo per progetto dalla scheda Moduli.
- **V-2:** Plutonio propone di spegnere su claude.ai il plugin `marketing` (doppione); lo spegne Valerio. `small-business` resta.
- **Strumenti dello specialista:** come scritto nel blueprint approvato, `marketing-seo` ha anche WebFetch e WebSearch (sola lettura): l'elenco ammesso dei moduli si allarga a questi due (prima nessuno strumento di rete, blueprint 1.6.0 §3.1).

## D-65 — Blueprint della 1.6.3 «Modulo Video e Audio» approvato (2026-12-13)

- **Approvato da:** Valerio, 2026-12-13 13:53 UTC (scheda «Sì, con le consigliate»). Blueprint: `specs/release-1.6.3-blueprint.md`. Codice della 1.6.3 solo entro il suo perimetro.
- **Modulo `Video e Audio`** (`plutonio-mod-video-audio`): specialista `video` (Read, Glob, Grep, Write, WebFetch; niente comandi), **nessuna guida riconfezionata** (le skill utili hanno programmi e arrivano col plugin dell'autore).
- **V-1:** HyperFrames e FFmpeg Skill, già installati e accesi per tutti dalla 1.0, diventano plugin per progetto del modulo; accenderli in un progetto li spegne prima per tutti (regola generale per i plugin `per_project`).
- **V-2:** nei progetti dove HyperFrames è acceso, Plutonio scrive `env.HYPERFRAMES_NO_TELEMETRY = "1"` in `settings.local.json` (dopo copia) e lo toglie allo spegnimento.
- **V-3:** Animation Skills e le due skill di Video Lens si spengono per tutti (restano installate).
- **V-4:** Whisper solo a richiesta, con un pulsante nella scheda del modulo.

## D-66 — Blueprint della 1.6.4 «Modulo Ricerca e Dati» approvato (2026-12-13)

- **Approvato da:** Valerio, 2026-12-13 14:42 UTC (scheda «Sì, con le consigliate»). Blueprint: `specs/release-1.6.4-blueprint.md`. Codice della 1.6.4 solo entro il suo perimetro.
- **Modulo `Ricerca e Dati`** (`plutonio-mod-ricerca-dati`): specialista `ricerca` (Read, Glob, Grep, Write, WebFetch, WebSearch; niente comandi), nessuna guida.
- **V-1:** connettori nuovi (D-40 caso A) Exa (`https://mcp.exa.ai/mcp`) e Firecrawl (`https://mcp.firecrawl.dev/v2/mcp`), remoti, senza chiave né account, aggiunti con `claude mcp add --scope local --transport http` solo nei progetti dove si accendono dalla scheda Moduli.
- **V-2:** Crawl4AI resta «solo scheda».
- Graphify resta com'è (acceso per tutti, scelta di Valerio del 12 dicembre).

## D-67 — Blueprint della 1.7.0 «Più computer, base aggiornabile, pulizia in blocco, guida» approvato (2026-12-13)

- **Approvato da:** Valerio, 2026-12-13 15:22 UTC (scheda «Sì, con le consigliate»). Blueprint: `specs/release-1.7-blueprint.md`. Codice della 1.7.0 solo entro il suo perimetro.
- **Ordine (scheda del 15:20 UTC «Prima su NZXT, Vale-Lab alla fine»):** tutto si fa e si prova su NZXT; Vale-Lab è l'ultimo passo, con Valerio davanti, dopo un controllo in sola lettura.
- **Pulizia in blocco** (risposta 3 del registro): un solo sì per l'elenco scelto da Valerio (D-40 caso B); plugin con `claude plugin uninstall`, skill sciolte spostate in copia; mai Plutonio, Standard, moduli, plugin `@synced` di claude.ai; «Rimetti com'era» per ogni voce.
- **Base aggiornabile:** solo da una cartella scelta da Valerio (il repository sul PC) o, sugli altri PC, dall'ecosistema se firmata da un PC membro accettato; controlli di schema, S-08, indirizzi dei connettori dagli elenchi fissi; base precedente conservata. Mai da hook, componenti o pagine web.
- **Inventario** di hook, connettori, plugin e regole di permesso nella Panoramica, con impronta corta, pubblicato nell'ecosistema (solo nomi e impronta).
- **V-1:** ecosistema sul repository GitHub privato creato da Valerio, token a grana fine solo per quel repository (D-34).
- **V-2:** i moduli accesi per progetto restano su ogni PC; si condividono solo quelli accesi per tutto Claude Code.

## D-68 — Blueprint della 1.8.0 «Restyling completo, ordine delle funzioni, operazioni sicure e collaudo» approvato (2026-12-13)
- **Approvatore:** Valerio, 2026-12-13 19:23 UTC, nel thread «Avviare la prossima fase di Plutonio» («si approvo»).
- **Contenuto:** `specs/release-1.8-blueprint.md`: nuovo aspetto ispirato alle immagini di riferimento, Panoramica con otto indicatori reali, sezioni riordinate (Claude Code, Libreria, Orchestratore), ricerca e filtri, gestore delle operazioni con gruppi e blocco nel core del gruppo Claude Code, notifiche a quattro stati e Diagnostica, risposte vecchie scartate e limiti di tempo, viste a quattro larghezze, campagna di test T-132…T-139.
- **Base di partenza:** main 1.7.6 (correzioni delle PR 26–30 conservate); la versione 1.8.0 prevale. Non cambia che cosa Plutonio installa o toglie.

## D-69 — Blueprint della 1.8.7 «Ripristina» approvato (2026-12-17)
- **Approvatore:** Valerio, scheda nel thread «Aggiungere «Ripristina» per Claude Code»: V-1 «Solo i componenti» il 2026-12-16 15:07 UTC, blueprint «Approvo, scrivi il codice» il 2026-12-17 08:15 UTC.
- **Contenuto:** `specs/release-1.8.7-blueprint.md`: nuova scheda Claude Code › Ripristina che toglie tutti i componenti di Claude Code (plugin per tutti e nei progetti, elenchi, connettori, skill, agenti, comandi, stili, regole, `CLAUDE.md` personale, hook in `settings.json`), di Plutonio e non; restano accesso, cronologia, preferenze e permessi, `@synced`, `@builtin`, managed e i file dei progetti.
- **Regole:** anteprima in sola lettura; parola `RIPRISTINA` e impronta dell'elenco visto; copia controllata (SHA-256) dei file e del database prima di toccare qualcosa; si toglie con i comandi ufficiali e si sposta (mai cancella) ciò che nessun comando toglie; «Rimetti com'era» rimette i file della copia (eccezione approvata al limite «solo comandi ufficiali» della Fase 5) dopo aver copiato lo stato del momento; blocco `cc_lock`.
- **Allargamento approvato insieme:** per **togliere** (`plugin uninstall`, `marketplace remove`, `mcp remove --scope local`) valgono anche nomi con maiuscole, `_` e `.`; per installare o accendere resta il controllo di prima.

