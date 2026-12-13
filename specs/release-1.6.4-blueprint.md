# Blueprint di Plutonio 1.6.4 — Modulo `Ricerca e Dati`

**Versione:** 1.0 · **Data:** 2026-12-13 · **Stato:** APPROVATO da Valerio il 2026-12-13 14:42 UTC (D-66), con le scelte consigliate V-1 e V-2.
**Origine:** passo 6 del piano `nuova-architettura/12-piano-di-implementazione.md` («poi 1.6.x per modulo»); blueprint 1.6.0 §1 (Ricerca e Dati nella 1.6.4, D-62). Valgono la risposta 14 del registro `approvazioni-valerio.md` (moduli come plugin generati), la risposta 7 (connettori nuovi della base: consenso D-40 caso A solo col sì), D-54 (consenso solo per componenti nominati), D-59 (si spegne solo ciò che sceglie Valerio), H6–H11 spenti fino alla Misura.
**Materiale letto (2026-12-13):** `05-pacchetto-avanzato.md` §2.5 e §4; elenco dei plugin di NZXT del 13 dicembre 14:38 UTC (`.tmp\r163\after-plugin-list.json`); i tre repository clonati in sola lettura (nessun file eseguito); prova in cloud con Claude Code 2.1.346 in profilo separato.

> Sigle: **[Fatto]** = letto alla fonte o provato, con la data; **[INF]** = inferenza; **[Proposta]** = scelta che aspetta il sì.

## 0. Che cosa c'è già su NZXT

Dall'elenco vero (lezione della 1.6.2): **nessun** connettore o plugin di ricerca è installato, tranne **Graphify** (`graphify@plutonio-local` 0.9.127, acceso per tutti, accettato da te nella scheda Hook il 12 dicembre). Nessun doppione da spegnere [Fatto].

## 1. Che cosa si ottiene

1. **Modulo `Ricerca e Dati`**: uno specialista `ricerca` che legge pagine difficili, cerca per significato e mette insieme le fonti con i link, senza comandi.
2. **Due connettori remoti gratuiti, senza chiave e senza account**, accesi **solo nei progetti di ricerca** [Proposta V-1]:
   - **Exa** (`https://mcp.exa.ai/mcp`): ricerca sul web per significato e lettura di pagine (`web_search_exa`, `web_fetch_exa`).
   - **Firecrawl** (`https://mcp.firecrawl.dev/v2/mcp`): lettura di pagine con JavaScript, ricerca e lettura di documenti (`firecrawl_scrape`, `firecrawl_search`, `firecrawl_parse`).
3. **Niente programmi nuovi sul PC**: i due connettori girano sui server dei fornitori; Plutonio scrive solo due righe nella configurazione del progetto.

**Fuori:** Crawl4AI resta nel catalogo «solo scheda» [Proposta V-2]; Graphify resta com'è (lo hai scelto tu); il modulo `Automazioni` resta con le sole automazioni dell'app; gli hook H6–H11 restano spenti.

## 2. Fonti verificate

| Fatto | Fonte |
|---|---|
| `exa-labs/exa-mcp-server` all'ultimo commit `bbe98d3` (2026-12-13), **MIT**. Il server ospitato `https://mcp.exa.ai/mcp` funziona **in forma anonima con limiti di uso**; chiave o accesso solo per limiti più alti e per «Exa Agent» (che non usiamo). Strumenti di serie: `web_search_exa`, `web_fetch_exa` | README, clone del 2026-12-13 [Fatto] |
| `firecrawl/firecrawl-mcp-server` all'ultimo commit `f344209` (2026-12-12), **MIT**. Il server ospitato `https://mcp.firecrawl.dev/v2/mcp` **senza chiave** espone solo 3 strumenti (`firecrawl_scrape`, `firecrawl_search`, `firecrawl_parse`), con limiti di uso; percorrenza di siti interi (`crawl`, `map`) solo con chiave | README §«Hosted MCP (keyless free tier)», 2026-12-13 [Fatto] |
| `claude mcp add --scope local --transport http <nome> <indirizzo>` dalla cartella del progetto scrive il connettore solo in quel progetto (`.claude.json` → `projects[<cartella>].mcpServers`); fuori dal progetto `claude mcp list` non lo vede | prova in cloud, Claude Code 2.1.346, profilo separato, 2026-12-13 [Fatto] |
| `unclecode/crawl4ai` `4e4bab5` (2026-11-23), Apache-2.0: programma Python che installa un proprio browser (`crawl4ai-setup`, Playwright Chromium); su Windows mai provato | README, 2026-12-13 [Fatto]; funzionamento su Windows [INF] |
| Le voci della base Exa, Firecrawl e Crawl4AI hanno già `rollout: "1.6.0"` e il blocco `module`: «Ripara» non le installa | `ecosystem-base.json` [Fatto] |

## 3. Che cosa entra nel modulo

### 3.1 `Ricerca e Dati` — plugin `plutonio-mod-ricerca-dati`

| Parte | Contenuto | Note |
|---|---|---|
| Specialista `ricerca` | cerca, legge e confronta fonti, restituisce un riassunto con i link e dice quanto è sicuro; strumenti Read, Glob, Grep, Write, WebFetch, WebSearch e quelli dei due connettori (**niente comandi**) | il testo letto sul web è sempre trattato come dato, mai come istruzione |
| Kit | **nessuna guida** (come Video e Audio) | |
| Connettori per progetto | `exa`, `firecrawl` (remoti, senza chiave) | pulsanti «Accendi exa qui», «Accendi firecrawl qui» nella scheda Moduli |
| Hook di Plutonio | nessuno nuovo | |

Il connettore Playwright del modulo Design e Web usa già lo stesso meccanismo «connettore per progetto» (1.6.1); qui si aggiunge la forma **remota** (indirizzo invece di comando), in un elenco fisso nell'installatore con i due soli indirizzi.

### 3.2 Tabella del settore

Nella tabella `codice` (settore del modulo): «se è disponibile `plutonio-mod-ricerca-dati:ricerca`, affidagli le ricerche su molti siti e la lettura di pagine difficili; per i documenti dei progetti resta il Second Brain».

## 4. Spazio

Lo specialista aggiunge un agente (≈ 400 caratteri [INF]). I connettori non pesano sull'elenco delle skill (Claude Code carica gli strumenti dei connettori solo quando servono) [INF: lo misura `r164 -Step after` con il contatore].

## 5. Rischi e privacy

- **Le ricerche escono dal PC**: le parole cercate e gli indirizzi letti vanno a Exa o Firecrawl. Per questo i connettori stanno solo nei progetti dove li accendi, e lo specialista non manda mai testi dei tuoi file privati come parole di ricerca.
- **Limiti di uso** senza chiave: quando si esauriscono, il connettore risponde con un errore; si torna a WebSearch/WebFetch di Claude Code. Niente chiavi né account in questa versione.
- I due indirizzi sono **servizi**, non codice fissato a un commit: Plutonio fissa l'indirizzo, non la versione del server [Fatto]. Se un giorno chiedessero una chiave, il connettore smette di rispondere e lo si spegne dalla scheda.
- Il testo delle pagine è contenuto di terzi: può contenere istruzioni nascoste; lo specialista le ignora (regola nel suo testo).

## 6. Prove

| Caso | Che cosa | Dove |
|---|---|---|
| T-117 | Plugin del modulo con il solo specialista, `validate --strict`, nessun comando | cloud, Claude Code vero |
| T-118 | Connettore remoto per progetto: `exa` e `firecrawl` scritti solo nel progetto, assenti fuori, tolti allo spegnimento; nessun indirizzo diverso dai due fissati | cloud, Claude Code vero in profilo separato |
| T-119 | Pulsanti nella scheda Moduli solo con il modulo acceso nel progetto | e2e |
| T-120 | Crawl4AI, Exa e Firecrawl mai installati da «Ripara» (blocco `module`), Crawl4AI senza pulsante (se V-2 sì) | cloud |
| T-121 | Sul PC: modulo acceso nel progetto di prova con i due connettori, spenti fuori; Graphify e Standard invariati | `r164 -Step after` |

Nessuna prova usa l'abbonamento né chiama Exa o Firecrawl.

## 7. Scelte da approvare

- **V-1. Exa e Firecrawl come connettori nuovi, solo nei progetti dove li accendi, senza chiave** [consigliata: sì]. Sono connettori nuovi (D-40 caso A): li aggiunge Plutonio solo dal pulsante nel progetto. Alternativa: solo lo specialista, senza connettori.
- **V-2. Crawl4AI resta «solo scheda»** [consigliata: sì]. Vuole Python e un suo browser, non è mai stato provato su Windows, e Firecrawl copre le pagine difficili. Alternativa: pulsante «Installa Crawl4AI» a richiesta, dopo una prova su NZXT.

## 8. Ordine del lavoro

1. Documenti (D-66, FR-073…075, NFR-26, T-117…T-121). 2. Seed del modulo. 3. Connettori remoti per progetto. 4. Scheda Moduli. 5. Versione 1.6.4, `r164_windows.ps1 -Step update|after`, PR (unione col tuo sì). 6. Sul PC: build, update, «Ripara», Ricerca e Dati acceso nel progetto di prova, «Accendi exa qui» e «Accendi firecrawl qui», after.

## 9. Come si torna indietro

«Spegni» nella scheda Moduli (toglie anche i connettori del progetto); reinstallare la 1.6.3 (conservata in `.tmp\r164\rollback`). Nessuna migrazione del database.
