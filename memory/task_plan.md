# Piano delle attività — PLUTONIO

**Aggiornato:** 7 dicembre 2026 · Roadmap di riferimento: master v0.3 §30 (ADR-002).

## Fase 0 — Discovery e blueprint (in corso)

| # | Attività | Stato | Prodotto |
|---|---|---|---|
| 0.1 | Lettura integrale del master v0.3 | Fatto | — |
| 0.2 | Preparazione del workspace documentale | Fatto (senza Git: in attesa di D-13) | struttura di cartelle, `CLAUDE.md`, `README.md`, `.gitignore` |
| 0.3 | Matrice requisito → modulo → fase → test | Fatto | `docs/requirements-matrix.md` |
| 0.4 | Ricerca dei repository | Fatto a livello 1 (metadati di 37, struttura di 14) | `docs/repository-research.csv` e `.md` |
| 0.5 | Ricognizione della documentazione Claude Code | Fatto in parte (5 pagine su circa 13 rilevanti) | `architecture/adapter-contract.md` |
| 0.6 | Confronto delle opzioni architetturali | Fatto a livello documentale | `docs/architecture-options.md` |
| 0.7 | Modello dati canonico | Bozza | `architecture/canonical-data-model.md` |
| 0.8 | Modello di sicurezza e threat model | Bozza | `architecture/security-model.md` |
| 0.9 | Perimetro MVP e criteri di accettazione | Bozza | `specs/mvp-scope.md`, `specs/acceptance-criteria.md` |
| 0.10 | Registro decisioni e ADR | Bozza | `memory/decisions.md` |
| 0.11 | Gate: approvazione di Valerio | **Fatto** il 7 dicembre 2026 | D-02, D-07, D-13, D-14 |
| 0.12 | Prototipo comparativo Tauri/Electron e benchmark dati | Benchmark dati **fatto**; confronto Tauri/Electron in attesa di una macchina Windows | `docs/prototype-results.md` |
| 0.13 | Prova di importazione di 3–5 componenti diversi | **Fatto** (5 componenti, più l'intero corpus) | `prototype/import_trial/report.json` |
| 0.14 | Lettura delle pagine di documentazione rimanenti | Non iniziato | aggiornamento del contratto adapter |
| 0.15 | Schemi JSON versionati con casi validi e non validi | **Fatto** per componente e risultato dell'adapter; manifest di pacchetto in Fase 4 | `architecture/schemas/` |
| 0.16 | Verifica pratica dei comandi `claude plugin` | **Fatto** su Linux; da ripetere su Windows | `prototype/adapter_probe/` |
| 0.17 | Blueprint della Fase 1 | Non iniziato | da approvare |

**Uscita della Fase 0 (dal master):** matrice repository, ADR, modello canonico e requisiti MVP approvati.

## Fasi successive (sintesi)

| Fase | Contenuto | Uscita |
|---|---|---|
| 1 | Shell desktop, database, migrazioni, log, progetti, permessi, backup, catalogo base, fondazioni del Second Brain | App che si avvia, salva e cerca |
| 2 | Import GitHub e locale, parser, provenienza, tassonomia, versioni; nessuna esecuzione | Repository trasformati in schede |
| 3 | Auditor statico: formati, licenze, compatibilità, duplicati, segnali di prompt injection, report | Componenti con stato motivato |
| 4 | Adapter Claude Code e Guided Builder: rilevamento, specifica, selezione, generazione, validazione, staging | Plugin generato da una richiesta a parole |
| 5 | Installer: approvazione, backup, installazione, verifica, aggiornamento, rimozione, rollback | Ciclo completo dell'MVP |
| 6 | Orchestrator | Compiti scomposti e verificati |
| 7 | Second Brain completo | Semantica, grafo, lezioni |
| 8 | Altri runtime, marketplace, automazioni | Sistema multi-runtime |

L'MVP coincide con la fine della Fase 5 (vedi `specs/mvp-scope.md`).

## Prossima azione
Completare 0.12 su Windows, poi 0.14 e 0.17.
