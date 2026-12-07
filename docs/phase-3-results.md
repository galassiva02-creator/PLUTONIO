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
