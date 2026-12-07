# Perimetro dell'MVP — PLUTONIO

**Versione:** 0.1 · **Data:** 7 dicembre 2026 · **Stato:** proposta di discovery, da approvare.
**Fonte:** master v0.3 §11, §19, §27.6, §30.

## 1. Che cosa deve dimostrare

Un ciclo completo, su un perimetro piccolo e sicuro:

**Importare → comprendere → classificare → controllare → comporre → installare → verificare.**

In pratica, alla fine dell'MVP Valerio deve poter:

1. incollare l'indirizzo di un repository GitHub (o scegliere una cartella) e vederlo trasformato in schede leggibili, senza che nulla venga eseguito;
2. cercare e filtrare il catalogo;
3. vedere duplicati, conflitti, licenze e rischi con le relative prove;
4. scrivere in italiano che cosa vuole ottenere e ricevere una proposta (riuso, composizione o creazione);
5. far generare una skill o un plugin Claude Code, validato;
6. installarlo in Claude Code con anteprima, copia di sicurezza, verifica e possibilità di tornare indietro;
7. ritrovare tutto in uno storico.

## 2. Dentro l'MVP

| # | Funzione | Requisiti | Nota di perimetro |
|---|---|---|---|
| 1 | App desktop locale per Windows | U-01, NFR-15 | Una sola piattaforma (vedi decisione D-02) |
| 2 | Catalogo di repository e componenti con ricerca full-text e filtri | FR-004, FR-005 | SQLite + FTS5 |
| 3 | Import da GitHub (pubblico) e cartelle locali, in sola lettura | FR-001, FR-002 | Archivi compressi rinviati a subito dopo |
| 4 | Parser di skill, plugin, agent, command, hook (solo lettura), MCP (solo lettura) | FR-002, FR-003 | Hook e MCP sono riconosciuti e descritti, non installati |
| 5 | Classificazione su due assi (tipo tecnico, ruolo funzionale) | FR-003, U-06 | Regole deterministiche; l'assistenza di un modello AI è opzionale (D-08) |
| 6 | Scheda con fonte, commit, hash, licenza, dipendenze, permessi | FR-004, NFR-02, NFR-14 | I campi ignoti restano `unknown` |
| 7 | Auditor statico: validità dei formati, licenze, script e comandi rilevati, domini di rete, duplicati di base, segnali di prompt injection | FR-006, FR-013 | Nessuna esecuzione del codice importato |
| 8 | Guided Builder conversazionale | FR-011, U-10, U-11 | Richiede un modello AI: vedi D-08 |
| 9 | Plugin Factory: riuso, composizione, generazione, ibrida | FR-012 | Genera skill e plugin composti da skill, agent e command |
| 10 | Adapter Claude Code: rilevamento, validazione, piano, staging, installazione, verifica, rimozione, rollback | FR-007…FR-010, FR-018 (base) | Solo tramite i meccanismi ufficiali (vedi `architecture/adapter-contract.md`) |
| 11 | Approvazioni, profili di autonomia, audit log | FR-014, FR-015, FR-016 | Profilo predefinito: Autonomo controllato (D-07, deciso) |
| 12 | Backup, storico, ripristino | FR-010 | Manifest dei file posseduti |
| 13 | Fondazioni del Second Brain: archivio documenti, full-text, tabelle di nodi e relazioni con provenienza, isolamento per progetto | FR-020 (base), NFR-09 | Semantica e grafo avanzato nella Fase 7 |

## 3. Fuori dall'MVP (rinviato, non dimenticato)

| Funzione | Perché è rinviata | Quando |
|---|---|---|
| Esecuzione di codice importato (test in sandbox) | Serve un isolamento imposto dal sistema operativo; su Windows Home non è disponibile Windows Sandbox. Finché non è scelto e provato, i componenti con codice restano "non verificati" | Dopo la decisione D-09 |
| Installazione di hook e server MCP di terze parti | Girano con i privilegi dell'utente e fuori dalla sandbox di Claude Code (fonte: documentazione ufficiale, pagina "Plugin security and trust") | P1, dopo la sandbox |
| Ricerca semantica e knowledge graph evoluto | Richiede la scelta del provider di embedding (costi e privacy) | Fase 7 |
| Orchestrator multi-agente e task graph | Dipende da catalogo, auditor e installer affidabili | Fase 6 |
| Adapter per altri runtime | L'architettura lo prevede, l'implementazione no | Fase 8 |
| Marketplace pubblico o privato, distribuzione firmata | Fuori dal ciclo fondamentale | Fase 8 |
| Scheduler, trigger remoti, automazioni | Richiedono policy dedicate | Fase 8 |
| Apprendimento automatico di regole | Vietato per principio; resta il flusso "proposta → approvazione" | Fase 7 |
| macOS e Linux | Una piattaforma per volta | Dopo l'MVP |
| Integrazioni Figma, Hostinger, n8n, video e audio | Sono voci di catalogo, non funzioni dell'MVP | Su richiesta |

## 4. Ordine di costruzione proposto (vertical slice)

1. **Slice 1 — "Vedo un repository":** shell desktop, database, import in sola lettura di un repository, scheda dei componenti, ricerca. (Fasi 1–2)
2. **Slice 2 — "Capisco se posso fidarmi":** auditor statico e report. (Fase 3)
3. **Slice 3 — "Lo chiedo a parole":** Guided Builder e generazione di una skill e di un plugin validati. (Fase 4)
4. **Slice 4 — "Lo installo e torno indietro":** installer con staging, backup, verifica e rollback. (Fase 5)

Ogni slice termina con una build Windows funzionante e i relativi test.

## 5. Condizioni di ingresso alla Fase 1

- Approvazione di questo perimetro e dei documenti di Fase 0.
- Decisioni D-02 (solo Windows) e D-07 (Autonomo controllato): prese il 7 dicembre 2026.
- Scelta della cartella di lavoro sul computer e consenso all'uso di Git.
- Per il confronto pratico Tauri/Electron (D-03): consenso a installare gli strumenti di sviluppo sul computer, oppure esecuzione del prototipo in ambiente cloud.
