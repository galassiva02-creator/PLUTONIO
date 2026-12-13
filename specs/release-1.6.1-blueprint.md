# Blueprint di Plutonio 1.6.1 — Moduli `Sviluppo` e `Sicurezza`, e i rimasti della 1.6.0

**Versione:** 1.0 · **Data:** 2026-12-13 · **Stato:** APPROVATO da Valerio il 2026-12-13 00:38 UTC (D-63), con le scelte consigliate V-1 e V-2.
**Origine:** passo 6 del piano `nuova-architettura/12-piano-di-implementazione.md` («poi 1.6.x per modulo»); blueprint 1.6.0 §1 («`Sviluppo` e `Sicurezza` (1.6.1)», approvato D-62). Valgono la risposta 14 del registro `approvazioni-valerio.md` (moduli come plugin generati, riconfezionamento, prova a tre del browser, Impeccable e security-guidance solo per progetto dopo la prova su Windows), le risposte sui servizi (Expo e Supabase solo scheda), la risposta 8 (superpowers tolto), la scelta del 2026-12-12 16:34 UTC (H6–H11 spenti fino alla Misura), D-40 caso A e caso B.
**Materiale letto (2026-12-13):** `05-pacchetto-avanzato.md` §2.2, §2.7, §7 (decisioni 4–6); esiti della 1.6.0 (`docs/release-1.6-results.md`); i quattro repository al commit fissato (clonati in sola lettura, nessun file eseguito).

> Questo documento **progetta**. Sigle: **[Fatto]** = letto alla fonte o provato, con la data; **[INF]** = inferenza; **[Proposta]** = scelta che aspetta il sì.

## 1. Che cosa si ottiene

1. **Modulo `Sviluppo`** (programmazione seria): uno specialista e un kit con le buone pratiche per i database Postgres (Supabase) e due guide di Sentry (caccia ai bug nel codice cambiato, controllo delle impostazioni di Claude Code di un progetto).
2. **Modulo `Sicurezza`** (prima di pubblicare, su codice con dati o pagamenti): uno specialista revisore di sicurezza e un kit con la revisione delle differenze e gli «spigoli pericolosi» di Trail of Bits e la revisione di sicurezza di Sentry (basata su OWASP).
3. **Plugin già installati accesi solo per progetto:** dalla scheda Moduli si accendono in un progetto **Impeccable** (con `Design e Web`) e **security-guidance** (con `Sicurezza`), che oggi sono spenti dappertutto. Provati su Windows il 2026-12-13 (T-100, 14/14).
4. **Browser per `Design e Web`:** **Playwright MCP**, il vincitore della prova a tre, si collega come connettore **solo nei progetti** dove il modulo è acceso, con versione fissata e profilo del browser temporaneo.
5. **Correzione:** la Panoramica non conta più come «da riparare» le voci che si accendono solo dai Moduli (oggi «Ripara (1)» per `react-best-practices`).

**Fuori:** Marketing e SEO (1.6.2), Video e Audio (1.6.3), Ricerca e Dati (1.6.4); gli hook H6–H11 restano spenti (la Misura viene dopo la 1.7.0).

## 2. Fonti verificate

| Fatto | Fonte |
|---|---|
| Commit e licenze uguali a quelli del documento 05: `trailofbits/skills` `c8b8821` **CC BY-SA 4.0**; `supabase/agent-skills` `c9be0e9` MIT; `getsentry/skills` `c6bfe45` Apache-2.0; `cloudflare/security-audit-skill` `b76cf16` MIT | `git ls-remote` e clone in sola lettura, 2026-12-13 [Fatto] |
| Solo testo (nessuno script nella cartella): `differential-review` (5 file .md), `sharp-edges` (SKILL + 17 riferimenti .md), `security-review` di Sentry (SKILL + riferimenti .md, con LICENSE propria: materiale OWASP **CC BY-SA 4.0**), `find-bugs`, `claude-settings-audit`, `supabase-postgres-best-practices` (SKILL + riferimenti .md) | clone, 2026-12-13 [Fatto] |
| **Esclusi dal kit perché hanno codice:** `supply-chain-risk-auditor` (9 script Python), `insecure-defaults` (è un comando con un programma JavaScript, senza SKILL.md), `skill-scanner` (script Python), l'audit di Cloudflare (decine di programmi Python; costo dichiarato 17–51 $ per audit) | clone, 2026-12-13 [Fatto]; documento 05 §2.7 |
| Lunghezze delle descrizioni originali: differential-review 520, sharp-edges 408, security-review 352, find-bugs 184, claude-settings-audit 258, postgres-best-practices 836 caratteri; nel kit diventano una sola descrizione ≤ 300 | clone, 2026-12-13 [Fatto] |
| `claude mcp add --scope local` (ambito di serie) lanciato dalla cartella del progetto scrive in `~/.claude.json` sotto `projects[<cartella>]`: il connettore c'è («Connected») in quel progetto e **non** fuori | prova in profilo separato, Claude Code 2.1.346, 2026-12-13 [Fatto] |
| Playwright MCP 0.0.87 (Apache-2.0) con `--isolated`: profilo del browser temporaneo; 25 strumenti, 21.838 caratteri di descrizioni, avvio 206 ms sul PC | `r16 -Step browser`, 2026-12-13 [Fatto] |
| Impeccable e security-guidance accesi con `--scope local` solo nella cartella di prova: hook dentro, nessuno fuori, +1,2 s all'avvio | `r16 -Step trial`, 2026-12-13 [Fatto] |
| `feature-dev`, `pr-review-toolkit` (D-44) e Graphify (accettato nella scheda Hook) sono **già installati**; non si toccano | base e scheda Hook, 2026-12-13 [Fatto] |

## 3. Che cosa entra nei due moduli

### 3.1 `Sviluppo` — plugin `plutonio-mod-sviluppo`

| Parte | Contenuto | Note |
|---|---|---|
| Specialista `sviluppatore-esperto` | lavori di codice su più file, database, preparazione di una consegna; strumenti Read, Glob, Grep, Edit, Write, Bash, PowerShell | [Proposta V-1] |
| Kit `kit-sviluppo` | `supabase-postgres-best-practices`, `find-bugs`, `claude-settings-audit` | riconfezionati, provenienza e `LICENSES.md` |
| A richiesta, intero | `plugin-dev` (solo nel progetto Plutonio) | non installato da Plutonio ora |
| Fuori | Expo (solo scheda, tua risposta), Superpowers (tolto, risposta 8), Supabase MCP (Specialistico) | — |

### 3.2 `Sicurezza` — plugin `plutonio-mod-sicurezza`

| Parte | Contenuto | Note |
|---|---|---|
| Specialista `revisore-sicurezza` | solo lettura: Read, Glob, Grep (nessuna modifica, nessun comando) | [Proposta V-1] |
| Kit `kit-sicurezza` | `differential-review`, `sharp-edges` (Trail of Bits), `security-review` (Sentry) | distribuito con citazione e la stessa licenza CC BY-SA 4.0 per le parti che la richiedono |
| Per progetto | `security-guidance` (già installato, spento; ha hook, provati su Windows) | interruttore nella scheda Moduli |
| A richiesta, intero | audit di Cloudflare | costoso; non installato da Plutonio |
| Hook di Plutonio | H6, H10, H11 restano **spenti** fino alla Misura | come deciso il 12 dicembre |

### 3.3 `Design e Web` — aggiunte

- **Impeccable per progetto** (già installato, spento): interruttore nella scheda Moduli.
- **Playwright MCP per progetto:** `claude mcp add playwright --scope local -- cmd /c npx -y @playwright/mcp@0.0.87 --isolated` dalla cartella del progetto (su Windows `npx` passa da `cmd /c`) [Proposta V-2: è un connettore nuovo, caso A].

## 4. Come funziona

- **Plugin altrui per progetto:** Plutonio accende o spegne con `claude plugin enable|disable <id> --scope local` dalla cartella del progetto **solo** plugin già installati e nominati nel campo `per_project` del modulo (oggi `impeccable`, `security-guidance`); stesse regole dei moduli (progetti registrati, copia di `settings.local.json`, registro). Non installa né disinstalla nulla.
- **Connettore per progetto:** `claude mcp add|remove --scope local` dalla cartella del progetto, solo per i connettori nominati nel modulo (oggi `playwright`), versione fissata, nessun dato personale; copia di `~/.claude.json` prima [INF: il file contiene anche la storia dei progetti; si copia intero e non si legge].
- **Correzione della Panoramica:** il blocco `module` non è un errore: queste voci escono da «da riparare» e dal conto di «Ripara»; nella scheda della base si leggono «Nei moduli».
- **Tabella del settore:** nel settore `codice` una riga per `Sviluppo` e una per `Sicurezza` («se è disponibile `plutonio-mod-…:…`, affidagli…»), come per `Design e Web`.

## 5. Spazio

Ogni modulo aggiunge **una** skill e **un** agente: stima ≤ 800 caratteri l'uno (Design e Web misurato: 387) [INF]. Acceso solo nei progetti che lo usano, l'elenco degli altri progetti non cambia.

## 6. Rischi

- Testi CC BY-SA: obbligo di citazione e di stessa licenza per il kit di Sicurezza (gestito da `LICENSES.md` e dall'intestazione di provenienza).
- Nessuno di questi strumenti garantisce l'assenza di problemi di sicurezza (falsa sicurezza): lo specialista lo dice nelle sue risposte.
- `~/.claude.json` è un file grande e personale: Plutonio lo fa cambiare solo da `claude mcp add|remove`, con copia prima.

## 7. Prove

| Caso | Che cosa | Dove |
|---|---|---|
| T-102 | Kit di Sviluppo e Sicurezza: solo testo, licenze, peso dichiarato = misurato, `validate --strict` | cloud |
| T-103 | Plugin altrui per progetto: solo voci nominate e installate, acceso dentro e spento fuori, copia | cloud, Claude Code vero in profilo separato |
| T-104 | Connettore per progetto: c'è dentro, non fuori; rimozione | cloud, profilo separato |
| T-105 | Panoramica: le voci dei moduli non contano come interventi | cloud, e2e |
| T-106 | Sul PC: Sviluppo e Sicurezza accesi nel progetto di prova, Impeccable e Playwright lì, niente fuori, Standard invariato | `r161 -Step after` |

Nessuna prova usa l'abbonamento.

## 8. Scelte da approvare

- **V-1. Uno specialista per modulo** [consigliata: sì]. Il documento 05 proponeva di dare il kit agli agenti dello Standard; ma gli agenti dello Standard non possono caricare un kit solo dove il modulo è acceso. Uno specialista dentro il plugin del modulo si spegne con lui (come `designer`).
- **V-2. Collegare Playwright MCP per progetto** [consigliata: sì]. È un connettore nuovo (caso A): gratuito, Apache-2.0, versione 0.0.87 fissata, profilo temporaneo, solo nei progetti con `Design e Web`. Senza: il modulo resta senza browser fino alla Misura.

## 9. Ordine del lavoro

1. 1.6.1.1 documenti (D-63, requisiti, T-102…T-106). 2. moduli Sviluppo e Sicurezza nel seed e generatore. 3. plugin altrui e connettore per progetto, scheda Moduli. 4. correzione della Panoramica. 5. versione 1.6.1, `r161_windows.ps1 -Step update|after`, PR (unione col tuo sì). 6. Sul PC: build, update, «Ripara», accensioni nel progetto di prova, after.

## 10. Come si torna indietro

«Spegni» nella scheda Moduli (stesso ambito); copie di `settings.local.json` e di `~/.claude.json`; reinstallare la 1.6.0 (conservata in `.tmp\r161\rollback`). Nessuna migrazione del database.
