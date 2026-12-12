# PLUTONIO — AI Ecosystem Manager

Applicazione desktop per costruire, organizzare, verificare e orchestrare ecosistemi di strumenti per agenti AI. Primo runtime supportato: Claude Code.

## Stato (12 dicembre 2026)
**Plutonio 1.1.0 «Messa in sicurezza»: codice fatto in cloud** dopo l'incidente INC-2026-12-12-01 (consenso solo per componenti nominati, file di prova mai installabili, parti eseguibili «in attesa», connettore del Second Brain con diagnosi e modo ridotto, «Ripara» senza installazioni, Pulizia con ritorno indietro). Prove e passi per il PC in [`docs/release-1.1-results.md`](docs/release-1.1-results.md). Resta l'aggiornamento sul PC con `execution/scripts/r11_windows.ps1`, col sì di Valerio.

### Stato precedente (8 dicembre 2026)
**Plutonio 1.0.0 installato sul PC di Valerio (R.5, 8 dicembre 2026).** Fasi 1–9 fatte; collaudo unico sul PC superato con i limiti scritti (`docs/release-1.0-results.md`). Guida d'uso: [`docs/guida-utente.md`](docs/guida-utente.md). Restano la pulizia dei dati di prova (R.3) e l'unione in `main` (R.6), ognuna col sì di Valerio.

### Stato precedente (7 dicembre 2026)
**Fase 5 — Installazione sicura in Claude Code: conclusa il 7 dicembre 2026 (D-24).** Plutonio 0.5.0 installa in Claude Code i componenti approvati (creati con il Builder o importati), senza parti che eseguono programmi: anteprima di che cosa cambia, conferma, copia di sicurezza delle impostazioni, comandi ufficiali `claude plugin`, controllo di salute e ritorno indietro se qualcosa va storto; poi disattiva, riattiva, aggiorna, torna alla versione precedente, rimuovi. Prove in `docs/phase-5-results.md`. Fasi 1–4 concluse (D-16, D-18, D-20, D-22). Prossima: blueprint della Fase 6.

**Fase 1 — Fondamenta desktop e dati: conclusa il 7 dicembre 2026 (D-16). Fase 2 — Importazione e parser: conclusa il 7 dicembre 2026 (D-18).** Plutonio 0.2.0 importa da GitHub, cartelle e file .zip senza eseguire nulla; prove in `docs/phase-2-results.md`. L'app Windows (catalogo con ricerca, schede, progetti, backup, registro attività) è in `app/`; prove in `docs/phase-1-results.md`. La Fase 0 è conclusa e approvata.
Il codice in `prototype/` è usa-e-getta e serve solo a misurare. Sul computer di Valerio sono stati installati, con il suo consenso, Visual Studio Build Tools, Rust e Plutonio 0.1.0; nulla è stato pubblicato.

## Documenti di Fase 0
| # | Documento | A che cosa serve |
|---|---|---|
| 1 | [`docs/requirements-matrix.md`](docs/requirements-matrix.md) | Tutti i requisiti con priorità, modulo, fase e test |
| 2 | [`docs/repository-research.md`](docs/repository-research.md) e [`.csv`](docs/repository-research.csv) | I 37 repository del master, con dati verificati |
| 3 | [`docs/architecture-options.md`](docs/architecture-options.md) | Confronto e raccomandazioni tecniche |
| 4 | [`architecture/canonical-data-model.md`](architecture/canonical-data-model.md) | Il modello dei dati |
| 5 | [`architecture/security-model.md`](architecture/security-model.md) | Rischi e protezioni |
| 6 | [`architecture/adapter-contract.md`](architecture/adapter-contract.md) | Come Plutonio parlerà con Claude Code |
| 7 | [`specs/mvp-scope.md`](specs/mvp-scope.md) | Che cosa entra nella prima versione |
| 8 | [`specs/acceptance-criteria.md`](specs/acceptance-criteria.md) | Come si verifica che funzioni |
| 9 | [`memory/decisions.md`](memory/decisions.md) | Decisioni prese e da prendere |
| 10 | [`memory/progress.md`](memory/progress.md) | Avanzamento |
| 11 | [`docs/prototype-results.md`](docs/prototype-results.md) | Risultati misurati del prototipo |

Altri: [`CLAUDE.md`](CLAUDE.md) (regole del progetto), [`memory/findings.md`](memory/findings.md) (risultati della ricerca), [`memory/task_plan.md`](memory/task_plan.md) (piano).

## Decisioni prese
- **D-02** — Prima versione solo per Windows (7 dicembre 2026).
- **D-07** — Profilo di autonomia predefinito: Autonomo controllato (7 dicembre 2026).

- **D-13** — Il progetto vive nel repository privato `galassiva02-creator/plutonio` (7 dicembre 2026).

- **D-14** — Documenti di Fase 0 approvati (7 dicembre 2026).

## Decisioni in attesa del product owner
1. Dove eseguire le prove su Windows (macchine di GitHub o computer di Valerio).

Più avanti: D-05 ("SIGMA MCP" è Figma?). D-08 è decisa: Claude Code già installato, con l'abbonamento.

## Istruzioni verificate
Non c'è ancora nulla da installare. Le verifiche di Fase 0 si ripetono con i comandi elencati in `docs/prototype-results.md` §6.

## Struttura
```
PLUTONIO/
├── CLAUDE.md            regole e invarianti del progetto
├── README.md
├── memory/              piano, risultati, avanzamento, decisioni
├── architecture/        modello dati, sicurezza, adapter, ADR
├── specs/               perimetro MVP, criteri di accettazione
├── docs/                matrice requisiti, ricerca, opzioni
├── execution/           procedure, script, validazione (vuoto)
├── tests/               (vuoto)
└── .tmp/                file temporanei, esclusi da Git
```
