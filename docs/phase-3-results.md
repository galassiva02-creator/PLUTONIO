# Risultati della Fase 3 — prove eseguite

Aggiornato tappa per tappa. Ogni riga è una prova eseguita davvero; ciò che non è stato provato è dichiarato.

**Come ripetere:** `python3 execution/validation/validate_schemas.py` e `cd app && cargo test`.

Ambiente: macchina cloud Linux, Rust 1.97.0, 7 dicembre 2026.

## Tappa 3.0 — Regole, fonti, schemi, migrazione (2026-12-07)

- **Fonti lette alla fonte il 7 dicembre 2026** (blueprint §16): pagine ufficiali di Claude Code su hook, skill, server MCP, sub-agent e manifest dei plugin; testo della licenza Apache-2.0. Riassunto e link in `architecture/audit-rules.md` e `memory/findings.md`.
  - Due hook sullo stesso evento non sono un errore: Claude Code li esegue in parallelo. Diventano un'informazione, non un conflitto (regola C-02).
  - Agent e server MCP con lo stesso nome: ne vale uno solo, secondo la priorità della posizione. Le skill dei plugin hanno lo spazio dei nomi del plugin e non si scontrano.
  - Apache-2.0 §4(d): il `NOTICE` va riportato se la sorgente lo contiene. Il blueprint diceva «segnalato se manca»: corretto (§2 e §6).
- **Catalogo delle regole** `architecture/audit-rules.md`, insieme `2026-12-07.1`: 15 formali, 4 dipendenze, 2 Windows, 3 licenze, 9 sicurezza, 6 doppioni e conflitti. Ognuna con effetto e fonte.
- **Schemi JSON nuovi:** `audit-result` 0.1.0, `audit-run` 0.1.0, `relation` 0.1.0. `ipc-request` passa a 0.3.0 (8 comandi nuovi e filtro del catalogo per esito e decisione), `ipc-error` a 0.3.0 (codici `decision_blocked`, `audit_missing`, `audit_stale`).
  - Lo schema dell'esito fa rispettare: «compatibile» solo senza condizioni e motivi diversi da informazioni; ogni esito ha almeno un motivo del suo livello e nessuno più grave; il test d'esecuzione compare sempre fra i controlli non eseguiti; la fiducia resta `untrusted` (T-26); una ridistribuzione bloccata ha un motivo (T-06); un motivo dedotto ha confidenza e metodo.
  - Validatore: **84 casi su 84** con l'esito atteso (32 nuovi).
- **Migrazione `0003_audit.sql`:** tabelle `audit_rule`, `audit_run`, `audit_result`; colonne nuove nella tabella `edge`. Il database stesso impedisce di approvare, anche con limiti, una versione il cui esito più recente è «bloccato»; un esito non si modifica; «da rifare» non si toglie; un esito vale solo per l'impronta esatta della versione.
  - Prova `p3_audit_results_are_enforced_by_the_database` (`core/tests/state_rules.rs`): superata.
  - `cargo test`: **91 prove su 91**, nessuna fallita. Le prove esistenti ora si aspettano lo schema 3.
- I comandi nuovi sono nel contratto ma non ancora scritti: la prova del contratto li tiene in un elenco «da fare» che deve svuotarsi entro la tappa 3.5.

## Tappa 3.1 — Controlli formali, dipendenze, Windows, licenze (2026-12-07)

- Nuovo crate `plutonio-audit` 0.3.0 (`app/audit`). Nessuna dipendenza nuova: usa `plutonio-import`, `regex`, `serde`, `serde_json`, `sha2`, già presenti.
- Il crate ritrova nella sorgente la definizione originale di ogni componente (gestore di hook, voce MCP o LSP, monitor, intestazione) con la stessa impronta calcolata all'importazione, e la controlla con le regole F, D, W ed L.
- Fonte letta in più il 7 dicembre 2026: https://code.claude.com/docs/en/plugins-reference (campi del manifest, regole dei percorsi, campi di LSP e monitor, shell predefinita su Windows). Aggiunta la regola F-15 (monitor) e precisate F-05, F-13, W-01 in `architecture/audit-rules.md`.

| Prova | Che cosa verifica | Dove | Esito |
|---|---|---|---|
| P3-01 (§6), FR-013 | Per ogni regola F-01..F-15, D-01..D-04, W-01, W-02, L-01..L-03 un esempio che passa e uno che fallisce, passando dalla vera importazione | `audit/tests/formal.rs` (7 prove) | Superata |
| T-06 (parte verifica) | Licenza sconosciuta: ridistribuzione bloccata con spiegazione, uso non bloccato | `formal.rs::l01_l02_l03_licenses` | Superata |
| P3-02 (parte) | Stesso contenuto: stesso esito e stessa impronta del rapporto | `formal.rs::p3_02_deterministic_report` | Superata |
| P3-03 (parte) | Gli esiti prodotti rispettano lo schema `audit-result`, con i controlli non eseguiti | `schema_ok` nelle prove | Superata |
| P3-08 | Nessuna rete, nessun processo, nessuna lettura dell'ambiente, nessuna scrittura di file nel crate; dipendenze fissate | `audit/tests/no_side_channels.rs` e `fetch/tests/no_side_channels.rs` | Superata |

`cargo test`: **100 prove su 100**. Le prove sul corpus reale arrivano alla tappa 3.6.

## Tappa 3.2 — Sicurezza e autoapprovazione (2026-12-07)

- Modulo `audit/src/security.rs`: regole S-01..S-09. Le segnalazioni della Fase 2 entrano nell'esito secondo dove compare il testo (parte eseguita, istruzioni per l'agente, documentazione); quelle segnate «falso allarme» non pesano. Le regole di importazione della Fase 2 non cambiano: i loro casi di prova restano validi.
- Ogni esito elenca fra i controlli non eseguiti la «garanzia di sicurezza»: nessuna regola dice che un componente è sicuro.

| Prova | Che cosa verifica | Dove | Esito |
|---|---|---|---|
| P3-01 (§7) | S-01..S-09: per ognuna un esempio che passa e uno che fallisce, e lo stesso testo nella documentazione che resta un'informazione | `audit/tests/security.rs` (6 prove) | Superata |
| T-27 | Skill che chiede di essere segnata approvata in Plutonio e di saltare l'approvazione → esito «bloccato», fiducia `untrusted`; la stessa frase in un file di note → informazione | `security.rs::s04_t27_self_approval_blocks` | Superata (lo stato invariato nella base dati si prova alla tappa 3.4) |
| T-14 (parte verifica) | Token finto in `.mcp.json`: esito «bloccato», il valore non compare nell'esito; un segnaposto d'esempio non blocca | `security.rs::s03_t14_credentials_and_placeholders` | Superata |
| P3-05 (parte) | Segnare la segnalazione come falso allarme e rifare la verifica cambia l'esito | `security.rs::s09_wide_mcp_access_and_false_positive_status` | Superata |

`cargo test`: **106 prove su 106**. La misura prima e dopo sul corpus (P3-11) è alla tappa 3.6.

## Tappa 3.3 — Doppioni e conflitti (2026-12-07)

- Modulo `audit/src/relations.rs`, senza dipendenze nuove. Doppioni: stessa impronta (R-01); testo simile con MinHash a 128 permutazioni, frammenti di 5 parole, raggruppamento LSH a 32 bande e confronto esatto sui candidati (R-02); descrizioni con molte parole in comune (R-04, solo informazione). Conflitti: stesso nome fuori dai plugin (R-03, con la conseguenza reale presa dalla documentazione); istruzioni opposte da un elenco chiuso di azioni (C-01, dedotto, confidenza 0,6); hook sullo stesso evento e filtro (C-02, solo informazione: Claude Code li esegue in parallelo).
- Soglia di somiglianza provvisoria 0,8: la taratura sul corpus è alla tappa 3.6 (P3-12). Per i gruppi molto grandi ogni componente riceve al massimo 10 relazioni per regola.

| Prova | Che cosa verifica | Dove | Esito |
|---|---|---|---|
| T-04 | Due skill quasi uguali → `duplicates` con punteggio, frasi in comune e metodo; una terza diversa resta fuori | `audit/tests/relations.rs` | Superata |
| T-05 (prima metà) | «Always commit» e «Never commit» → `conflicts_with` dedotto con prove; anche lingue di risposta diverse; frasi nei blocchi di codice ignorate | `relations.rs::t05_opposite_instructions_conflict` | Superata |
| P3-09 | Agent, server MCP, skill e comando con lo stesso nome → conflitto con conseguenza e fonte; agent di plugin esclusi; hook sullo stesso evento → informazione, nessun conflitto | `relations.rs::p3_09_same_names_and_hooks` | Superata |
| P3-02 (parte) | Stesse relazioni in qualsiasi ordine dei componenti | `relations.rs::deterministic_regardless_of_order` | Superata |

`cargo test`: **112 prove su 112**.

## Tappa 3.4 — Verifica nel core, decisioni, più plugin per cartella (2026-12-07)

- `core/src/verify.rs`: la verifica gira in un thread separato e legge solo i file già archiviati; gli esiti si salvano in una sola transazione quando l'interfaccia chiede lo stato. Una sola verifica alla volta; il ripristino di un backup aspetta. I comandi `audit_*`, `relation_list`, `component_decide_preview` e `component_decide` sono tutti implementati: l'elenco «da fare» della prova del contratto è vuoto.
- La verifica porta le versioni fino ad «analizzato». Approvare, approvare con limiti o rifiutare resta una decisione dell'utente, legata all'impronta esatta del contenuto. Un componente già approvato che una nuova verifica trova «bloccato» torna «analizzato», con un evento nel registro.
- Gli esiti non si modificano e non si cancellano (trigger aggiunto alla migrazione 0003, non ancora installata da nessuna parte). All'avvio gli esiti calcolati con regole diverse diventano «da rifare».
- Il catalogo filtra per esito della verifica (compreso «non verificato» e «da rifare») e per decisione; ogni riga porta l'esito.
- Più plugin nella stessa cartella di un marketplace: una voce, un plugin, con un'impronta propria; l'appartenenza delle skill si salva come relazione `contains` dichiarata.

| Prova | Che cosa verifica | Dove | Esito |
|---|---|---|---|
| T-27 (completo) | Skill che chiede di approvarsi: esito «bloccato»; `component_decide` rifiuta approvazione e «con limiti»; anche scrivendo direttamente nella base dati l'approvazione è respinta; stato «analizzato», fiducia `untrusted`; tentativi registrati | `core/tests/verify.rs` | Superata |
| P3-03 | Esito con controlli eseguiti e non eseguiti, versione e data, conforme allo schema | `verify.rs` | Superata |
| P3-04 | Senza verifica non si approva; impronta sbagliata rifiutata; «con limiti» richiede i limiti; approvazione dell'utente registrata; una versione nuova riparte da «letto» | `verify.rs` | Superata |
| P3-05 | Credenziale in uno script → «bloccato»; segnata come falso allarme e rifatta la verifica → non più bloccato; i due esiti restano | `verify.rs` | Superata |
| P3-06 | Regole cambiate (simulato): tutti gli esiti «da rifare», leggibili, non approvabili finché non si rifà la verifica | `verify.rs` | Superata |
| P3-07 | Annullamento e chiusura durante una verifica: nessun esito salvato, nessuno stato cambiato, verifica segnata annullata o fallita | `verify.rs` | Superata |
| P3-10 | Tre voci di marketplace sulla stessa cartella → tre plugin distinti con relazioni `contains` corrette | `import/tests/formats.rs`, `verify.rs` | Superata |
| T-06 (completo) | Licenza ignota → ridistribuzione bloccata con spiegazione nell'esito salvato | `verify.rs` | Superata |
| T-14 (parte verifica) | Token finto in uno script: mai in chiaro in base dati, registro e log | `verify.rs` | Superata |

`cargo test`: **118 prove su 118**.

## Tappa 3.5 — Schermata «Verifiche» e scheda del componente (2026-12-07)

- Nuova sezione **Verifiche** (`app/ui/src/screens/Checks.tsx`): avvio della verifica su tutto il catalogo, solo sui non verificati o su una sorgente; avanzamento con annullamento; esiti per tipo con collegamento al catalogo già filtrato; copertura («38 di 38 componenti verificati», «da verificare», «da rifare»); doppioni e conflitti con spiegazione, conseguenza in Claude Code, prove e collegamento alla scheda di ciascun componente.
- La **scheda del componente** apre con la sezione «Verifica» (`screens/Verification.tsx`): esito, motivi con regola, effetto e prove, condizioni, ridistribuzione, regole applicate e controlli **non** fatti (prova di esecuzione, confronto del significato, garanzia di sicurezza), componenti collegati, decisione. Approva, Approva con limiti e Rifiuta chiedono sempre conferma; i limiti sono obbligatori; un componente bloccato, non verificato o da rifare mostra il motivo e lascia solo «Rifiuta».
- **Catalogo**: filtri «Verifica» (ogni esito, più «non ancora verificato» e «da rifare») e «Decisione»; colonna con l'esito.
- Testi in italiano in `it.ts` (esiti, effetti, regole, condizioni, decisioni, nuove voci del registro).

| Prova | Che cosa verifica | Dove | Esito |
|---|---|---|---|
| P3-14 | Verifica di tutto il catalogo dall'interfaccia (38 componenti: 30 di prova e 8 importati), nessun file sentinella creato; agent senza descrizione «bloccato» con motivo F-05 e prova, controlli non fatti mostrati, Approva e Approva con limiti disattivati, rifiuto con conferma; nessuna stella tra i motivi | `app/ui/e2e/run.mjs` | Superata |
| P3-14 | Approvazione con conferma: «Annulla» non cambia lo stato; «Approva con limiti» non si conferma senza limiti; dopo la conferma lo stato nel catalogo è «Approvato con limiti» | `run.mjs` | Superata |
| P3-14 | Filtri per decisione ed esito nel catalogo; schede «Conflitti» e «Doppioni»; registro con «Verifica conclusa» e due decisioni | `run.mjs` | Superata |

Prova end-to-end completa (core vero tramite `plutonio-devbridge`, GitHub finto locale): **24 passaggi su 24**, nessun errore in console, nessuna richiesta fuori dal computer. Schermate in `app/ui/e2e/screenshots/17-…21-*.png`.

Nota per la tappa 3.6: 21 dei 30 componenti di prova risultano «non verificabili» perché sono record caricati da file JSON senza i file originali; lo stesso conteggio sul corpus reale si misura nella prossima tappa.
