# Risultati della Fase 2 — prove eseguite

Aggiornato tappa per tappa. Ogni riga è una prova eseguita davvero; ciò che non è stato provato è dichiarato.

**Come ripetere:** `python3 execution/validation/validate_schemas.py` e `cd app && cargo test`.

Ambiente di tutte le prove qui sotto: macchina cloud Linux, Rust 1.97.0, 7 dicembre 2026. Da questa macchina GitHub non è raggiungibile (il proxy dell'ambiente lo blocca): le prove di rete usano un «GitHub» finto su 127.0.0.1. La prova con GitHub vero è P2-17, sul PC.

## Tappa 2.0 — Dipendenze, schemi, migrazione (2026-12-07)

- Dipendenze nuove, versione fissata, licenza letta nel pacchetto scaricato (file `LICENSE` e campo `license` del `Cargo.toml`):
  - `saphyr` 0.4.1, MIT OR Apache-2.0 (https://github.com/saphyr-rs/saphyr). Nota per la distribuzione: il file `LICENSE` chiede di includere le licenze di entrambi gli autori (Chen Yuheng ed Ethiraric).
  - `zip` 9.9.0, MIT (https://github.com/zip-rs/zip2), solo la decompressione deflate.
  - `ureq` 3.6.0, MIT OR Apache-2.0 (https://github.com/algesten/ureq), con rustls 0.23.48 (Apache-2.0 OR ISC OR MIT), aws-lc-rs 1.19.0 (ISC AND (Apache-2.0 OR ISC)) e certificati webpki-roots 1.0.12 (CDLA-Permissive-2.0). Su Windows aws-lc richiede l'assemblatore NASM: si usano gli oggetti già assemblati inclusi nel pacchetto (funzione `prebuilt-nasm`, README di aws-lc-sys 0.47.0). Da confermare con la build sul PC.
  - Elenco completo rigenerato in `docs/dependencies.md` (489 pacchetti).
- Componente Tauri per la finestra di scelta file: non ancora aggiunto (tappa 2.5).
- Schemi: `ipc-request` e `ipc-error` alla versione 0.2.0 (12 comandi e 7 codici di errore nuovi); nuovi `import-preview`, `import-result`, `finding`, `inventory-entry`. Validatore: **52 casi su 52** con l'esito atteso.
- Migrazione `0002_import.sql`: 8 tabelle nuove e colonne aggiunte; provata dalle prove del core (apertura di un archivio della Fase 1 e passaggio alla versione 2).
- Matrice dei requisiti: FR-001..FR-004 aggiornati con le prove.

## Tappe 2.1–2.4 — Importazione, formati, classificazione, GitHub (2026-12-07)

`cargo test`: **90 prove su 90** in tutto il progetto (le 31 della Fase 1 comprese).

| Prova | Che cosa verifica | Dove | Esito |
|---|---|---|---|
| T-01 | Repository trappola con `install.sh`, `postinstall` e hook: nessun file sentinella creato, script elencati come «rilevato, non eseguito» | `import/tests/acceptance.rs` | Superata |
| T-02 | Repository misto: componenti distinti con il tipo giusto; il repository non è un componente | `acceptance.rs` | Superata |
| T-03 | Skill senza riferimenti a un host → trasversale; `hooks/hooks.json` → specifico di Claude Code, con motivazione | `acceptance.rs` | Superata |
| T-06 | Nessuna licenza → `unknown`, ridistribuzione bloccata; licenze in conflitto segnalate | `acceptance.rs` (2 prove) | Superata |
| T-13 | Testo di prompt injection → segnalazione, nessuna azione | `acceptance.rs` | Superata |
| T-20 | Metriche con data e fonte; lo stato non cambia con le stelle | `core/tests/import.rs` | Superata |
| P2-01 | Formati del §6: plugin, marketplace, skill, comandi, agent, hook, MCP, LSP, stili, temi, workflow, monitor, `bin/`, contesto; ciascuno con esempi accettati e rifiutati | `import/tests/formats.rs` (11 prove) | Superata |
| P2-02 | Zip con percorsi che escono dalla cartella: rifiutato, nessun file scritto | `import/tests/inventory.rs` | Superata |
| P2-03 | Bomba di compressione, limiti di dimensione e di numero di file: fermati, niente a metà | `inventory.rs` | Superata |
| P2-04 | Collegamento simbolico: registrato, non seguito | `inventory.rs` | Superata (solo Linux; su Windows con P2-17) |
| P2-05 | Nomi ostili e riservati di Windows: l'archivio usa solo l'impronta, nessun nome tocca il disco | `inventory.rs` | Superata |
| P2-06 | JSON e YAML non validi: componente registrato dove possibile, segnalazione, importazione non interrotta | `formats.rs`, `import/src/text.rs` | Superata |
| P2-07 | Stessa reimportazione: nessun doppione; contenuto cambiato: nuova versione; ruoli corretti a mano conservati | `core/tests/import.rs` | Superata |
| P2-08 | Annullamento a metà e arresto simulato: nessun dato parziale, file nuovi rimossi, lavoro segnato come fallito alla riapertura | `core/tests/import.rs`, `inventory.rs` | Superata (arresto simulato nel processo di prova) |
| P2-09 | Rete assente, repository inesistente, limite di richieste (con orario di ripresa), archivio troppo grande: errori chiari | `fetch/tests/local_server.rs`, `core/tests/import.rs` | Superata |
| P2-10 | Reindirizzamento verso un host estraneo, in chiaro o in HTTPS: rifiutato senza contattarlo; solo richieste `GET`, nessuna intestazione di autorizzazione | `fetch/tests/local_server.rs` | Superata |
| P2-11 | Nessun codice di rete fuori da `plutonio-fetch`; nessun avvio di processi; il modulo di rete non usa credenziali né variabili d'ambiente | `*/tests/no_side_channels.rs` (3 crate) | Superata |
| P2-12 | Credenziale finta: mascherata nei record, nelle segnalazioni, nel testo mostrato e nel registro | `formats.rs`, `core/tests/import.rs` | Superata |
| P2-13 | Marketplace con sorgenti esterne (GitHub, npm, comando): registrate, nessuna richiesta verso di esse | `formats.rs` | Superata |
| P2-16 | Backup e ripristino: i file dei componenti restano leggibili | `core/tests/import.rs` | Superata, con la differenza sotto |
| — | Importazione completa da «GitHub» finto attraverso l'app: anteprima, avvio, avanzamento, esito, 4 richieste in tutto | `fetch/tests/local_server.rs` | Superata |

**Differenza rispetto al blueprint (P2-16).** Il blueprint dice «il backup comprende l'archivio dei file». Il backup copia solo la base dati: l'archivio dei file non cambia mai un file già scritto (ogni file è nominato dalla sua impronta) e un'importazione fallita o annullata rimuove solo i file che ha scritto lei. Dopo un ripristino quindi ogni file citato dalla base dati è ancora presente. La prova lo verifica. Copiare anche l'archivio raddoppierebbe lo spazio a ogni backup; se Valerio preferisce la copia completa, si aggiunge.

**Limiti dichiarati.**
- Tutto provato su Linux; Windows con P2-17.
- La classificazione dei ruoli è per parole chiave: dedotta, con confidenza, correggibile a mano.
- L'host a cui GitHub reindirizza per l'archivio (`codeload.github.com`) è un'ipotesi: si verifica con P2-17. Se è diverso, l'importazione da GitHub si ferma con un messaggio chiaro, non scarica da altrove.

## Tappa 2.5 — Schermate (2026-12-07)

- Nuove schermate **Importa** (scelta dell'origine, anteprima, avanzamento con annullamento, esito per tipo e per segnalazione, file non letti con il motivo) e **Sorgenti** (versione importata, licenza con evidenza, componenti, marketplace; stelle e fork solo qui, con data e fonte; «Controlla aggiornamenti» e «Reimporta»).
- **Scheda componente** ampliata: segnalazioni con «vista», «falso allarme», «riapri»; motivazione della classificazione; correzione dei ruoli; file con anteprima del solo testo, credenziali nascoste. **Catalogo**: filtro per sorgente e tipi nuovi.
- Le sorgenti che vengono dai dati di prova sono indicate come «caricata da un file JSON, non importata» e non offrono reimportazione.
- Finestra «Apri» di sistema: `tauri-plugin-dialog` 2.9.0 (Apache-2.0 OR MIT, https://github.com/tauri-apps/plugins-workspace) e `@tauri-apps/plugin-dialog` 2.9.0 (npm, MIT OR Apache-2.0), versioni lette su crates.io e npm il 2026-12-07. Permesso aggiunto: solo `dialog:allow-open`. Il plugin porta con sé `tauri-plugin-fs` 2.8.0, ma i suoi permessi non sono concessi: l'interfaccia non legge file, passa il percorso al core.
- Prova end-to-end nel browser contro il core vero e un «GitHub» finto su 127.0.0.1: **19 passaggi su 19** (12 della Fase 1, 7 nuovi). Verificati tra l'altro: nessun file sentinella creato da `install.sh` o `postinstall`; credenziale mai visibile nella pagina; stelle assenti dall'anteprima e presenti solo in Sorgenti; errori chiari per repository inesistente e indirizzo non valido; nessuna richiesta fuori dal computer. Schermate in `app/ui/e2e/screenshots/11`–`16`.
- Non provato in cloud: la finestra «Apri» (esiste solo nell'app desktop) e la compilazione dell'app desktop con il nuovo plugin. Si provano alla tappa 2.7 sul PC.

## Da fare

- Tappa 2.6: P2-14 (corpus della Fase 0) e P2-15 (tempi).
- Tappa 2.7: build e prova sul PC (P2-17), aggiornamento dell'app installata con il sì di Valerio.
