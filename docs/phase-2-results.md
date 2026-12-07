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

## Tappa 2.6 — Corpus reale, misure (2026-12-07)

Corpus della Fase 0: 11 repository pubblici scaricati in sola lettura ai commit fissati (`git fetch --depth 1 <url> <commit>`, come nella Fase 0; nulla eseguito), importati come cartelle attraverso l'app vera. Strumento: `cargo run --release -p plutonio-core --example corpus -- <corpus> <rapporto>`; numeri completi in `docs/phase-2-corpus.json`. Macchina cloud Linux, build release.

| Repository | File | Componenti | di cui skill | Secondi |
|---|---|---|---|---|
| anthropics/claude-plugins-official (`plugins/plugin-dev`) | 60 | 13 | 7 | 0.12 |
| cloudflare/security-audit-skill | 22 | 2 | 1 | 0.04 |
| obra/superpowers | 236 | 62 | 15 | 0.28 |
| nextlevelbuilder/ui-ux-pro-max-skill | 789 | 61 | 13 | 1.2 |
| anthropics/skills | 469 | 23 | 20 | 0.58 |
| mattpocock/skills | 221 | 86 | 40 | 0.22 |
| addyosmani/agent-skills | 289 | 97 | 26 | 0.27 |
| DietrichGebert/ponytail | 219 | 51 | 12 | 0.24 |
| pbakaus/impeccable | 5250 | 137 | 27 | 5.78 |
| garrytan/gstack | 5674 | 488 | 75 | 6.22 |
| affaan-m/ECC | 4951 | 2770 | 1089 | 5.68 |
| anthropics/claude-plugins-official | 953 | 566 | 62 | 1.49 |

- In tutto: 12 importazioni, 4.356 componenti nel catalogo, nessuno script eseguito, il commit letto da `.git` coincide con quello fissato in ogni repository (dove l'importazione parte da una sottocartella resta `unknown`, come previsto).
- **P2-14, confronto con il prototipo (stesse cartelle, stessi commit).** Skill, plugin e server MCP coincidono. Le differenze, tutte spiegate:
  - tipi nuovi (documentazione, eseguibili, contesto, workflow): il prototipo non li produceva;
  - hook: ora ogni gestore è un componente, il prototipo contava i file `hooks.json` (gstack 1→14, ponytail 0→4, impeccable 5→6);
  - agent e comandi in meno in ECC (310→72 e 453→102) e impeccable (35→10, 1→0): il prototipo contava ogni `agents/*.md` e `commands/*.md` ovunque, comprese le traduzioni in `docs/<lingua>/` e le cartelle di altri host (`.kiro`, `.cursor`, `.opencode`). Ora vale la regola ufficiale del §6: solo nei plugin e in `.claude/`;
  - un file in meno in tre repository: il prototipo contava i collegamenti simbolici come file; ora sono registrati come «non seguiti»;
  - anthropics/skills, plugin 0→1: il marketplace ha 5 voci che puntano tutte alla radice (`source: "./"`, `strict: false`, ciascuna con il suo elenco di skill). **Limite:** Plutonio registra un solo plugin per cartella e conserva le 5 voci nella schermata Sorgenti. Per rappresentarle come 5 plugin distinti una skill dovrebbe poter appartenere a più plugin: è una modifica al modello dei dati, da proporre per la Fase 3.
- **P2-15, tempi.** Repository più grande (gstack, 5.674 file): 7,0 secondi la prima volta, 6,5 secondi la reimportazione (488 componenti invariati, nessuna versione nuova). Il prototipo impiegava meno (0,5 s) perché non salvava i file né scriveva nella base dati. Ricerca nel catalogo con 4.356 componenti, mediana di 21 ripetizioni: 2–6 ms con testo o filtri, 12 ms per la prima pagina dell'elenco completo. Obiettivo della Fase 1: sotto i 50 ms.
- **Qualità delle segnalazioni.** 316 segnalazioni sul corpus. Su un campione di 24 (8 per credenziali, istruzioni all'agente, invio di dati) nessuna è una minaccia reale: sono testi che spiegano la sicurezza, esempi di intestazioni `Authorization` e istruzioni d'installazione con `curl … | bash`. Le segnalazioni restano indizi da rivedere, come previsto dal §17; un affinamento delle regole va proposto e provato sul corpus prima di cambiarle.
- P2-16 è nella tappa 2.1–2.4.

## Da fare

- Tappa 2.7: build e prova sul PC (P2-17), aggiornamento dell'app installata con il sì di Valerio.
