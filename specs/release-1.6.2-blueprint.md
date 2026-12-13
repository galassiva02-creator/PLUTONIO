# Blueprint di Plutonio 1.6.2 — Modulo `Marketing e SEO`

**Versione:** 1.0 · **Data:** 2026-12-13 · **Stato:** APPROVATO da Valerio il 2026-12-13 01:57 UTC (D-64), con le scelte consigliate V-1 e V-2.
**Origine:** passo 6 del piano `nuova-architettura/12-piano-di-implementazione.md` («poi 1.6.x per modulo»); blueprint 1.6.0 §1 (Marketing e SEO nella 1.6.2, D-62). Valgono la risposta 14 del registro `approvazioni-valerio.md` (moduli come plugin generati, riconfezionamento), la risposta 9 (plugin di claude.ai: Plutonio propone, decide Valerio), D-40 casi A e B, D-54 (consenso permanente solo per componenti nominati, al commit fissato, senza parti eseguibili), la scelta del 2026-12-12 16:34 UTC (H6–H11 spenti fino alla Misura).
**Materiale letto (2026-12-13):** `05-pacchetto-avanzato.md` §2.3, §6 (nota 11), §8 domanda 4; esiti della 1.6.1 (`docs/release-1.6.1-results.md`); i due repository al commit fissato (clonati in sola lettura, nessun file eseguito).

> Questo documento **progetta**. Sigle: **[Fatto]** = letto alla fonte o provato, con la data; **[INF]** = inferenza; **[Proposta]** = scelta che aspetta il sì.

## 1. Che cosa si ottiene

1. **Modulo `Marketing e SEO`** (lancio di un prodotto, pagina da posizionare, piano editoriale, social): uno specialista e un kit con sei guide di Marketing Skills: verifica SEO di un sito, farsi citare dalle risposte delle AI, strategia dei contenuti, prezzi, testi delle pagine, contenuti social.
2. **Instagram Agent solo nei progetti social** [Proposta V-1]: copioni di Reel, didascalie, caroselli, piano settimanale, risposte a commenti e messaggi. Non pubblica nulla e non entra mai in Instagram al posto tuo.
3. **Doppioni con claude.ai** [Proposta V-2]: il plugin `marketing` di claude.ai ha già verifica SEO e contenuti. Plutonio te lo propone da spegnere (lo spegni tu su claude.ai), così non ci sono due copie che si contendono le stesse richieste.

**Fuori:** Video e Audio (1.6.3), Ricerca e Dati (1.6.4); gli hook H6–H11 restano spenti; Claude SEO e Paid Ads restano nel catalogo a richiesta (documento 05 §4).

## 2. Fonti verificate

| Fatto | Fonte |
|---|---|
| `coreyhaines31/marketingskills` al commit `64d38bd` (2026-12-11, uguale al documento 05), licenza **MIT**, 52 skill | clone in sola lettura, 2026-12-13 [Fatto] |
| Le sei guide scelte sono testo (SKILL.md + riferimenti .md), più un file `evals/evals.json` di **casi di prova dell'autore** (domande ed esiti attesi, non istruzioni) | clone, 2026-12-13 [Fatto] |
| `ai-seo` ha anche un programma `scripts/check-ai-crawlers.mjs` (Node, legge `robots.txt` di un sito in rete), citato in un solo passo della guida | clone, 2026-12-13 [Fatto] |
| Descrizioni originali: seo-audit 407, ai-seo 338, content-strategy 312, pricing 340, copywriting 480, social 430 caratteri; nel kit diventano una sola descrizione ≤ 300 | clone, 2026-12-13 [Fatto] |
| `Jakeschincariol/instagram-agent-skill` al commit `d03c56b` (2026-09-13), **due** commit in tutto, licenza **MIT**, plugin `instagram-agent` 1.0.0 con 13 skill (~60.000 caratteri di testi) | clone, 2026-12-13 [Fatto] |
| I 6 programmi Python di Instagram Agent usano solo la libreria standard: niente rete, niente altri processi; leggono testo e scrivono un file solo se glielo si chiede. `hooks.json` è un elenco di formule per i Reel, **non** un hook di Claude Code | lettura del codice, 2026-12-13 [Fatto] |
| `ig-viral` usa il browser già aperto dalla persona e scrive di non entrare mai in Instagram al suo posto né chiedere password | clone, 2026-12-13 [Fatto] |
| Sul PC sono presenti i plugin `marketing` e `small-business` di claude.ai, con `seo-audit`, `content-creation`, `seo-ai-visibility`, `content-strategy`; si spengono solo da claude.ai | elenco delle skill di questa sessione e risposta 9, 2026-12-13 [Fatto] |

## 3. Che cosa entra nel modulo

### 3.1 `Marketing e SEO` — plugin `plutonio-mod-marketing-seo`

| Parte | Contenuto | Note |
|---|---|---|
| Specialista `marketing-seo` | piani di contenuto, testi di pagina, verifiche SEO, prezzi, social; strumenti Read, Glob, Grep, Write, WebFetch, WebSearch (niente comandi) | come `designer` |
| Kit `kit-marketing` | `seo-audit`, `ai-seo`, `content-strategy`, `pricing`, `copywriting`, `social` | riconfezionati, con provenienza e `LICENSES.md` (MIT) |
| Per progetto | `instagram-agent` (se V-1 sì) | interruttore nella scheda Moduli, come Impeccable |
| Hook di Plutonio | H7 resta **spento** fino alla Misura | come deciso il 12 dicembre |

### 3.2 Due regole nuove del riconfezionatore

- **Casi di prova dell'autore** (`evals/*.json`): non sono istruzioni né codice; si saltano e non si copiano, come la scheda per Codex e i loghi della 1.6.1.
- **Programma tolto per nome:** un programma in una guida resta un motivo di rifiuto, **salvo** che la scheda del modulo lo nomini uno per uno nel campo `drop` (oggi solo `ai-seo/scripts/check-ai-crawlers.mjs`). Il programma non si copia; nel kit, dove la guida lo cita, una nota dice che quel controllo si fa a mano (leggendo `robots.txt` con il browser o con WebFetch). [INF: è più sicuro che copiarlo, e la guida resta utile.]

### 3.3 Instagram Agent

Plugin dell'autore, preso al commit `d03c56b` nel marketplace locale di Plutonio come le altre voci della base, installato **spento** per tutto Claude Code e acceso solo nei progetti scelti dalla scheda Moduli (`claude plugin enable --scope local`, già provato con Impeccable e security-guidance). I suoi programmi Python partono solo quando usi quelle skill, nel progetto acceso; serve Python, già presente su NZXT.

## 4. Come funziona

- Stesso meccanismo della 1.6.0 e della 1.6.1: plugin di modulo generato, accensione per tutto Claude Code o per progetto, copia di `settings.local.json`, registro.
- `instagram-agent` entra nell'elenco fisso dei plugin altrui accendibili per progetto (oggi `impeccable`, `security-guidance`).
- **Tabella del settore** `documenti-marketing`: una riga «se è disponibile `plutonio-mod-marketing-seo:marketing-seo`, affidagli i piani di contenuto, i testi di pagina, la SEO e i social».
- **Scheda Moduli:** sotto `Marketing e SEO` un avviso «Il plugin `marketing` di claude.ai fa le stesse cose: spegnilo su claude.ai per non avere doppioni» finché risulta acceso. Plutonio non lo spegne (non può: è di claude.ai).

## 5. Spazio

Il modulo aggiunge **una** skill e **un** agente (Design e Web misurato: 387 caratteri) [INF: ≤ 800]. Instagram Agent: 13 descrizioni (~4.500 caratteri secondo il documento 05 [INF]), **solo** nei progetti dove è acceso. Spegnere `marketing` di claude.ai libera spazio in tutti i progetti.

## 6. Rischi

- Instagram Agent ha un solo autore e due commit: rischio di abbandono. Resta fisso al commit letto; non si aggiorna da solo.
- `ig-viral` guarda Instagram con il browser della persona: rischio di blocco dell'account se usato in modo massiccio. Lo specialista lo ricorda; Plutonio non collega nessun browser per questo.
- Le guide citano strumenti e servizi a pagamento facoltativi (sponsor dell'autore): lo specialista non li propone come necessari.

## 7. Prove

| Caso | Che cosa | Dove |
|---|---|---|
| T-107 | Kit di Marketing: sei guide, solo testo, `evals` e programma nominato non copiati, nota al posto del programma, `validate --strict`, peso dichiarato = misurato | cloud, Claude Code vero |
| T-108 | Un programma **non** nominato in `drop` fa ancora rifiutare la guida | cloud |
| T-109 | `instagram-agent` (se V-1 sì): installato spento, acceso solo nel progetto, spento fuori, programmi non eseguiti da Plutonio | cloud, profilo separato |
| T-110 | Avviso doppione nella scheda Moduli quando `marketing` di claude.ai è acceso | cloud, e2e |
| T-111 | Sul PC: Marketing acceso nel progetto di prova (e Instagram Agent lì), niente fuori, Standard invariato | `r162 -Step after` |

Nessuna prova usa l'abbonamento.

## 8. Scelte da approvare

- **V-1. Instagram Agent solo nei progetti social** [consigliata: sì]. È un plugin con programmi (D-54: serve il tuo sì nominato). Gratuito, MIT, programmi senza rete, versione fissata, spento dappertutto tranne dove lo accendi. Senza: il modulo ha solo la guida `social`, generica per tutte le piattaforme.
- **V-2. Spegnere su claude.ai il plugin `marketing`** [consigliata: sì, lo fai tu quando vuoi]. È un doppione del modulo. `small-business` resta, perché ha anche contabilità, fatture e clienti; le sue skill di marketing si sovrappongono in parte, e lo specialista del modulo ha la precedenza nei progetti dove il modulo è acceso.

## 9. Ordine del lavoro

1. Documenti (D-64, FR-067…069, NFR-24, T-107…T-111). 2. Seed del modulo e due regole del riconfezionatore. 3. Instagram Agent nella base e per progetto. 4. Avviso doppione e tabella del settore. 5. Versione 1.6.2, `r162_windows.ps1 -Step update|after`, PR (unione col tuo sì). 6. Sul PC: build, update, «Ripara», Marketing acceso nel progetto di prova, after.

## 10. Come si torna indietro

«Spegni» nella scheda Moduli (stesso ambito); copie di `settings.local.json`; reinstallare la 1.6.1 (conservata in `.tmp\r162\rollback`). Nessuna migrazione del database.
