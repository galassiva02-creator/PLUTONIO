# Blueprint della rifinitura — Plutonio 1.0

**Versione:** 0.1 · **Data:** 2026-12-07 · **Stato:** approvato da Valerio il 2026-12-07 alle 23:43 UTC (D-31).
**Ramo:** `claude/project-thread-a7h0u9`, partito da `claude/project-thread-jupagp` (76fe716, D-30).

## 1. Perché non è una "Fase 9"

Il master (§30) prevede le Fasi 0-8 e la Fase 8 era l'ultima. Questa non è una fase nuova e **non aggiunge funzioni** (eccezione decisa dopo: D-32, vedi §1-bis): mette in ordine quello che le otto fasi hanno costruito, lo collauda tutto insieme e lo porta a una versione 1.0 pulita. Se Valerio sceglie un'altra strada (solo unione in `main`, studio della firma, pausa), questo documento non si usa.

## 1-bis. Aggiornamento del 2026-12-07 (D-32)

Valerio ha chiesto tre funzioni nuove (più computer, primo avvio guidato, base dell'ecosistema) e ha scelto di metterle **dentro la 1.0**. Diventano la Fase 9 (`specs/phase-9-blueprint.md`, da approvare). Ordine nuovo: R.0 inventario → Fase 9 → R.1-R.6 con tutto dentro (collaudo unico e versione 1.0.0 una volta sola). Le altre regole di questo documento restano.

## 2. Che cosa si ottiene alla fine

1. Uno stato vero per **ognuno dei 27 casi di accettazione** (`specs/acceptance-criteria.md`) e per i requisiti P0 dell'MVP: superato, superato con limite, oppure non eseguito con il motivo. Oggi il file dice ancora "non eseguito" per tutti, e la matrice dei requisiti è ferma alle prime fasi.
2. Un **collaudo unico sul PC** che fa l'intero giro dell'MVP in fila: importare → controllare → comporre → installare → orchestrare → ritrovare nel Second Brain → esportare in una raccolta.
3. I **dati di prova tolti** dai dati veri di Valerio (le 4 sorgenti finte `example-org/fixture-repo-*` e i resti delle app di prova della Fase 0), solo dopo elenco e sì scritto.
4. Una **guida d'uso** in italiano semplice.
5. **Plutonio 1.0.0** installato sul PC sopra la 0.8.0, con copia di sicurezza e dati intatti.
6. Tutto il lavoro **unito nel ramo principale** (`main`), che oggi contiene solo i documenti della Fase 0.

## 3. Dentro e fuori

**Dentro:** inventario delle prove, prove mancanti, correzioni di difetti trovati nel collaudo, pulizia dei dati di prova, guida, documenti di stato aggiornati, versione 1.0.0, unione in `main`.

**Fuori:** funzioni nuove; firma del programma su Windows (a pagamento: resta l'avviso di SmartScreen già noto); aggiornamento automatico; pubblicazione delle raccolte; prova vera di Gemini CLI e Codex (servono account che Valerio non ha gratis, D-29a); Mac e Linux (D-02). Un difetto che richiede una funzione nuova si scrive come limite e non si corregge qui.

## 4. Tappe

| Tappa | Che cosa | Serve il sì di Valerio |
|---|---|---|
| R.0 | Inventario: per ogni caso T-01…T-27 e requisito P0, dove è provato (fase, test, rapporto sul PC), con lo stato vero. Risultato in `docs/release-1.0-results.md`. | No |
| R.1 | Prove mancanti: dove un caso non ha una prova diretta (dall'inventario risultano almeno T-10 "installazione fallita a metà" e T-22 "validazione dell'host", citati solo indirettamente), si aggiunge o si indica la prova. Solo correzioni di difetti. | No |
| R.2 | Collaudo unico sul PC: script `execution/scripts/r1_e2e_windows.ps1`, lanciato da Valerio, su dati e profilo Claude **separati** dai suoi (cartella in `.tmp`). Spesa stimata sull'abbonamento: meno di 1 $. | **Sì** |
| R.3 | Pulizia dei dati di prova: lo script prima **elenca**, poi cancella solo i nomi confermati, dopo una copia di sicurezza. | **Sì** |
| R.4 | Guida d'uso `docs/guida-utente.md`; aggiornati `specs/acceptance-criteria.md`, `docs/requirements-matrix.md`, `README.md`, `memory/progress.md` e la sezione "Comandi verificati" di `CLAUDE.md` (solo comandi davvero riusciti). | No |
| R.5 | Versione 1.0.0: build Windows (`build_windows.ps1`), installazione sopra la 0.8.0, controllo di migrazione, backup e avvio; numero di componenti e progetti uguale a prima. | **Sì** |
| R.6 | Unione in `main`: pull request dal ramo finale a `main`. Verificato oggi: `main` è un antenato del ramo, quindi l'unione è un avanzamento lineare senza conflitti (124 commit al 2026-12-07). L'unione la conferma Valerio. | **Sì** |

## 5. Prove della rifinitura

- `cargo test` completo in cloud e su Windows, browser e schemi: tutti verdi, oppure ogni rosso spiegato.
- R.2: rapporto `.tmp\r1-e2e-<ora>\report.json` con un esito per passo; profilo Claude di Valerio invariato (impronte prima/dopo).
- R.3: elenco prima e dopo; backup presente.
- R.5: versione 1.0.0 mostrata dall'app; conteggi uguali prima e dopo; backup della 0.8.0.

## 6. Rischi

- Il collaudo unico può trovare difetti tra moduli mai provati insieme: si correggono se piccoli, altrimenti diventano limiti scritti.
- Senza firma, Windows mostra l'avviso di SmartScreen all'installazione (già successo nelle fasi precedenti).
- La guida può invecchiare: si scrive solo su ciò che è stato provato.

## 7. Che cosa serve da Valerio

1. Approvare questo piano (D-31).
2. Quattro sì scritti, uno alla volta, quando arrivano: R.2, R.3, R.5, R.6. Ogni comando sul PC lo lancia lui in PowerShell da `K:\Claude AI\plutonio`, con i passi esatti.
3. Nota a parte: D-05 ("SIGMA MCP" = Figma?) è ancora aperta; non blocca la 1.0.

## 8. Quando è finita

Tutte le tappe fatte o con limite scritto, `main` aggiornato, Plutonio 1.0.0 sul PC, e Valerio che chiude la rifinitura (D-32).
