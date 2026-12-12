# Blueprint di Plutonio 1.2.0 — Dati della base e `routing.json`

**Versione:** 0.1 · **Data:** 2026-12-12 · **Stato:** BOZZA, in attesa dell'approvazione di Valerio. Niente codice applicativo prima del sì (invariante 1).
**Origine:** passo 1 del piano `nuova-architettura/12-piano-di-implementazione.md` (§4, «Passo 1 — Dati»), approvato da Valerio il 2026-12-12 (risposta 6, 01:36 UTC). Approvazioni 7, 8, 10, 14 del registro `nuova-architettura/approvazioni-valerio.md`, con le risposte alle domande aperte (01:41 UTC: onetake si tiene, Hostinger, ElevenLabs e Figma usati; n8n, Expo e Supabase solo scheda). Decisioni D-40, D-54, D-55, D-56.
**Materiale letto (2026-12-12):** `12-piano-di-implementazione.md` §1, §2, §4 passo 1; `06-architettura-orchestratore.md` §6.3–§6.6; `02-catalogo-completo.md` §5; `note/_decisioni.md` §10–§11; `11-piano-di-test.md` (RT-01, RT-02, S-08); codice: `app/ecosystem/src/routes.rs`, `app/core/seed/ecosystem-base.json` (60 voci), `architecture/schemas/ecosystem-base.schema.json`, `execution/scripts/build_ecosystem_base.py` (sola lettura).

> Questo documento **progetta**. Niente di quanto descritto qui è implementato o provato. Gli esiti andranno in `docs/release-1.2-results.md` solo dopo prove eseguite. Sigle: **[Fatto]** letto nel codice o nei documenti; **[INF]** inferenza da verificare; **[Proposta]** scelta che aspetta il sì.

## 1. Che cosa si ottiene con la 1.2.0

1. **Una base che sa che cosa contiene.** Per ogni voce Plutonio sa il settore, il livello (Standard, Avanzato, Specialistico, Escluso), il modulo, che cosa esegue (hook, programmi, connettori, rete), quanto pesa nel contesto di Claude, la licenza e se permette l'uso commerciale, e il commit fissato.
2. **Commit fissati per tutte le voci installabili.** Oggi 29 voci su 60 non hanno commit [Fatto: conteggio sul file del 2026-12-12]. Nella 1.2.0 una voce senza commit o con licenza sconosciuta **non si installa** (prova S-08). I commit si leggono sul PC con il token di sola lettura che Plutonio ha già (D-41), perché dal cloud l'API di GitHub per i repository di terzi non risponde [Fatto: 403 il 2026-12-12].
3. **`routing.json`**: una tabella in formato dati, generata dalla base e controllata con uno schema, che dice quale skill, agente o connettore usare per ogni settore. Diventa **l'unica fonte** per l'orchestratore corto (1.4.0), per l'indizio H5 (1.5.0), per l'orchestratore dell'app e per le prove.
4. **Comportamento invariato in Claude Code.** In questo passo la tabella scritta nel codice (`routes.rs`) viene sostituita dalla lettura di `routing.json`, ma il testo che arriva a Claude resta **identico** (prova di confronto). Nessuna installazione o rimozione nuova.
5. **La Panoramica mostra commit, licenza e livello** di ogni voce, in sola lettura.

Fuori dalla 1.2.0: contatore di spazio e dimagrimento (1.3.0), nuovo plugin `plutonio` e orchestratore corto (1.4.0), `plutonio-hooks` (1.5.0), moduli (1.6.0), canale di aggiornamento firmato della base (1.7.0; qui solo il formato).

## 2. Campi nuovi della base [Proposta]

Schema `architecture/schemas/ecosystem-base.schema.json`, versione dello schema portata a `2.0`. I campi esistenti restano (`id`, `name`, `source`, `technical_type`, `components`, `readiness`…).

| Campo | Tipo | Obbl. | Significato |
|---|---|---|---|
| `sector` | stringa minuscola con trattini | sì | uno dei 17 settori di `02-catalogo-completo.md` §3 (es. `design-web`, `video-audio`) |
| `level` | `STANDARD` · `AVANZATO` · `SPECIALISTICO` · `ESCLUSO` | sì | livello deciso nel catalogo §5 e in `_decisioni.md` §10–§11 |
| `module` | stringa | se `AVANZATO` | uno dei 7 moduli (`design-web`, `sviluppo`, `marketing-seo`, `video-audio`, `ricerca-dati`, `automazioni`, `sicurezza`) |
| `executes` | oggetto | sì | `hooks[]` (evento e comando), `mcp[]` (comando o indirizzo), `programs[]`, `network` (sì/no/unknown). Vuoto = nessuna parte eseguibile |
| `weight` | oggetto | sì | `skills_visible` (numero) e `description_chars` (caratteri delle descrizioni), misurati al commit fissato |
| `license` | SPDX o `unknown` | sì | esiste già: diventa obbligatorio con un valore controllato |
| `license_use` | `commercial` · `personal_only` · `unknown` | sì | `personal_only` solo con dichiarazione di Valerio (oggi solo onetake) |
| `source.commit` | 40 caratteri esadecimali | sì se installabile | commit intero; `unknown` ammesso solo per `reference_only` ed `ESCLUSO` |
| `telemetry` | `none` · `opt_out` · `on` · `unknown` | sì | se il componente manda dati di uso |
| `trust_tier` | `ufficiale` · `noto` · `comunità` | sì | chi lo pubblica (non dipende dalle stelle: invariante 8) |
| `rollout` | versione di Plutonio | no | da quale versione la voce si installa davvero; prima resta solo scheda (§4) |

Esempi validi e non validi in `architecture/schemas/examples/`, controllati da `execution/validation/validate_schemas.py`. Il non valido deve far scattare almeno: livello assente, `AVANZATO` senza modulo, commit corto, licenza vuota, `personal_only` senza nota di Valerio, `executes` mancante.

## 3. Ricompilazione della base [Proposta]

- **Da 60 a circa 146 righe**, una per riga del catalogo (17 Standard, 37 in 7 moduli, 62 specialistiche, 21 escluse, più fonti e riferimenti) [Fatto: `02-catalogo-completo.md` §5]. Il generatore resta `execution/scripts/build_ecosystem_base.py`, che legge il catalogo e una tabella di livelli in `execution/data/base-levels.csv` (nuova), così una decisione di livello è una riga di dati e non codice.
- **Livelli già decisi da Valerio** (approvazioni 7, 8, 14 e risposte 01:41): ECC, Superpowers come base, gstack, Agent Skills, CLI-Anything e find-skills escono dallo Standard; `security-guidance` va nel modulo Sicurezza; `code-simplifier` non si elenca a parte (è dentro `pr-review-toolkit`); Context7 è Standard ma connettore nuovo (consenso D-40 caso A già dato con l'approvazione 7); onetake resta (`personal_only`); lemo-opuscar esce per licenza; n8n, Expo e Supabase solo scheda.
- **Licenza di RTK**: si verifica alla fonte quale edizione installa WinGet e si scrive con la data [INF: oggi incerta].
- **Commit**: per le 29 voci senza commit si legge il commit dell'ultima versione sul ramo principale, poi Plutonio le importa e le verifica sul PC come sempre (Fase 3). Una voce che non passa la verifica resta `da_verificare` e non si installa. Le voci già installate non si toccano.

## 4. Nessun cambiamento in Claude Code nella 1.2.0

- Le **voci nuove** entrano con `rollout` uguale alla versione del passo che le accende (Standard nuove → `1.4.0`; moduli → `1.6.0`). Prima di quella versione «Prepara tutto» e «Ripara» le mostrano come scheda e non le installano.
- Le voci che diventano `SPECIALISTICO` o `ESCLUSO` e sono **già installate** restano dove sono: la proposta di spegnerle arriva con la 1.3.0, una per una, con il tuo sì (D-39, caso B del D-40).
- La regola S-08 (niente commit o licenza `unknown` = non installabile) vale per installazioni e aggiornamenti **nuovi**.

## 5. `routing.json` [Proposta]

- **Formato:** quello di `06-architettura-orchestratore.md` §6.3, con i 14 controlli dell'esempio non valido di §6.6. Schema in `architecture/schemas/routing.schema.json`, con esempio valido e non valido.
- **Generazione:** nuovo modulo `app/ecosystem/src/routing.rs`. Prende la base e i moduli accesi, scrive `routing.json` nella cartella dei dati di Plutonio e restituisce anche il testo. `generated_from.base_sha256` è l'impronta della base: se la base cambia, il file si rigenera.
- **Controlli in più rispetto allo schema** (fatti dal generatore, prova RT-02): ogni skill citata esiste in una voce accesa e installata su questo PC; nessuna skill con `disable-model-invocation: true`; ogni modulo di un settore è in `modules_on`; nessun nome orfano.
- **Passaggio da `routes.rs`:** la tabella attuale (D-52, 41 righe in 9 sezioni [Fatto: `routes.rs` letto il 2026-12-12]) viene tradotta una volta in `routing.json` nella forma attuale. `bridge.rs` legge da lì. Prova: il testo della skill orchestratore e delle regole generate è **identico byte per byte** prima e dopo, sullo stesso PC finto. I settori nuovi del catalogo entrano in `routing.json` solo con la 1.4.0, insieme all'orchestratore corto che li usa.
- **Firma (solo progetto):** la base firmata userà la chiave Ed25519 delle raccolte (Fase 8, protetta con DPAPI). Nella 1.2.0 si scrive il formato del manifesto (`base-manifest.json`, impronta SHA-256 e firma) e una prova che lo legge; il canale per scaricarlo è della 1.7.0.

## 6. Panoramica

Nella scheda di ogni voce, in sola lettura: livello, modulo, commit (primi 7 caratteri con quello intero al passaggio del mouse), licenza e uso, parti eseguibili. Nessun pulsante nuovo. Testi controllati con `check_ui_text.py`.

## 7. Prove (casi di accettazione T-61…T-68)

| ID | Prova | Dove |
|---|---|---|
| T-61 | Schema della base 2.0: esempi validi passano, il non valido fallisce con i 6 motivi di §2; la base vera passa | cloud |
| T-62 (S-08) | Voce installabile senza commit o con licenza `unknown`: «Prepara tutto», installazione a mano e aggiornamento rifiutati con motivo; voce già installata non toccata | cloud |
| T-63 | `rollout`: voce nuova con `rollout` 1.4.0 su app 1.2.0 → mostrata, mai in coda; con app 1.4.0 → in coda | cloud |
| T-64 (RT-01) | `routing.json` generato è valido; l'esempio non valido di §6.6 fallisce con tutti i 14 controlli | cloud |
| T-65 (RT-02) | Ogni nome in `routing.json` esiste ed è acceso; una skill solo a comando o una voce non installata → errore del generatore con il nome | cloud |
| T-66 | Confronto: testo generato del ponte e delle regole identico prima e dopo il passaggio da `routes.rs` | cloud |
| T-67 | Manifesto firmato della base: firma buona letta, firma cambiata o file cambiato rifiutati | cloud |
| T-68 | Sul PC: commit letti per le voci senza commit (rapporto), importazione e verifica sulla **copia** dei dati, poi aggiornamento alla 1.2.0; Panoramica con livello, commit e licenza; Claude Code invariato (impronte di plugin, regole e impostazioni prima e dopo) | PC, col sì |

Requisiti da aggiungere a `docs/requirements-matrix.md` alla prima tappa: FR-045 (campi della base e S-08), FR-046 (`routing.json` unica fonte), FR-047 (manifesto firmato della base), NFR-18 (comportamento invariato in Claude Code nei passi «dati»).

## 8. Script per il PC: `execution/scripts/r12_windows.ps1`

- `-Step pin` — sola lettura su GitHub con il token D-41; per le voci senza commit chiede il commit del ramo principale e la licenza, importa e verifica su una **copia** dei dati in `.tmp\r12\copia`; scrive `.tmp\r12\pin-report.json`. Non cambia i dati veri né Claude Code. Io leggo il rapporto, fisso i commit nella base in cloud e li riverifico.
- `-Step update` — dopo `build_windows.ps1`: aggiorna alla 1.2.0 come `r11` (installatore precedente conservato, dati controllati prima e dopo, schema).
- `-Step after` — impronte di Claude Code invariate, `routing.json` presente e valido, testo del ponte uguale a prima.
Gli script li lanci tu in PowerShell, come sempre; non usano l'abbonamento.

## 9. Decisioni per Valerio prima del codice

Una sola, oltre all'approvazione del blueprint:

- **V-1: le voci nuove della base si installano solo quando arriva il passo che le usa.** *Consigliato:* sì, con il campo `rollout` (§4). Così la 1.2.0 non cambia niente in Claude Code e lo spazio non cresce prima del dimagrimento. *Alternativa:* installare subito le nuove voci Standard (Context7, RTK, Ponytail e le altre) con «Prepara tutto», ma prima del contatore di spazio e dell'orchestratore corto.

Non serve una decisione nuova per: i livelli (approvazioni 7, 8, 14 e risposte del 12 dicembre), la regola S-08 (piano di test approvato con il piano), la firma (riusa la chiave della Fase 8). Resta il sì scritto per ogni prova sul PC.

## 10. Ordine di lavoro

| Tappa | Contenuto | Sì di Valerio |
|---|---|---|
| 1.2.1 | Requisiti, casi T-61…T-68, decisione D-58 | No (dopo l'approvazione) |
| 1.2.2 | Schema 2.0, esempi, `base-levels.csv`, generatore della base (T-61) | No |
| 1.2.3 | `r12_windows.ps1 -Step pin` e prova `base_pin` (sola lettura) | Sì per lanciarlo |
| 1.2.4 | Base ricompilata con commit, licenze e pesi; voci non passate restano `da_verificare` | No |
| 1.2.5 | S-08 e `rollout` nell'installatore e in «Prepara tutto» (T-62, T-63) | No |
| 1.2.6 | `routing.json`: schema, generatore, controlli, passaggio da `routes.rs` (T-64, T-65, T-66) | No |
| 1.2.7 | Manifesto firmato della base (T-67) | No |
| 1.2.8 | Panoramica: livello, commit, licenza; e2e | No |
| 1.2.9 | Versione 1.2.0, PR in main | Sì per unire |
| 1.2.10 | Sul PC: build, `-Step update`, `-Step after` (T-68) | Sì |

## 11. Rischi

- **Commit da fissare:** molte voci da reimportare e verificare; alcune potrebbero non passare e restare fuori. Si dice voce per voce nel rapporto.
- **Un errore nello schema si propaga** a orchestratore, H5 e prove: per questo il passo cambia solo dati e ha la prova di confronto T-66.
- **Limite di richieste GitHub:** con il token D-41 il limite è molto più alto delle 60 richieste l'ora senza token [INF: da riverificare alla fonte alla tappa 1.2.3]; il passo `pin` ne usa poche centinaia.
- **Pesi misurati** solo sui file al commit fissato: il peso reale in Claude dipende anche da ciò che è installato fuori da Plutonio (lo conta la 1.3.0).

## 12. Ritorno indietro

Reinstallare la 1.1.1 con l'installatore conservato in `.tmp\r12\rollback`. La base vecchia resta nella storia di Git. `routing.json` è un file nuovo nella cartella dei dati: la 1.1.1 lo ignora.
