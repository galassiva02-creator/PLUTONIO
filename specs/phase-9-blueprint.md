# Blueprint della Fase 9 — Più computer, primo avvio guidato e base dell'ecosistema

**Versione:** 0.1 · **Data:** 2026-12-07 · **Stato:** bozza, da approvare (D-33).
**Ramo:** `claude/project-thread-a7h0u9`.
**Origine:** richiesta scritta di Valerio del 2026-12-08 00:43 (ora di Roma) «Installazione multi-computer, tutorial guidato e catalogazione iniziale dei componenti». Scelta D-32: le tre funzioni entrano nella versione 1.0 come Fase 9, prima del collaudo finale.

> Questo documento **progetta**. Niente di quanto descritto qui è già implementato, installato o provato. Lo stato di ogni parte sarà scritto in `docs/phase-9-results.md` solo dopo prove eseguite.

## 1. Che cosa si ottiene alla fine della Fase 9

1. **Più computer, un solo ecosistema.** Plutonio installato su ogni PC dove Valerio usa Claude Code. Al primo avvio su un PC nuovo propone: *collegarsi a un ecosistema esistente* oppure *crearne uno nuovo*. Se si collega, confronta il PC con l'ecosistema e guida l'installazione di ciò che manca.
2. **Primo avvio guidato, ripetibile.** Sei passi (computer, Claude Code, Second Brain, orchestratore, plugin e skill, verifica finale) con domande semplici. Rilanciato, controlla e interviene solo dove serve.
3. **Una base dell'ecosistema già pronta.** Plutonio non parte vuoto: contiene una scheda per ogni skill, plugin e strumento del manuale iniziale (master §5 e §25), con stato di preparazione esplicito. Una scheda non vuol dire mai "installato" né "funzionante".

Fuori dalla Fase 9: sincronizzare i contenuti del Second Brain (documenti, note, lezioni) tra PC; Mac e Linux (D-02); installare sul PC strumenti che non sono skill o plugin (Whisper, FFmpeg, Remotion, servizi come ElevenLabs); firma del programma; aggiornamento automatico di Plutonio. Restano possibili richieste future, non si fanno qui.

## 2. Come si innesta nell'architettura attuale (analisi del 2026-12-07)

| Già esiste (fasi 1-8) | Che cosa si riusa | Che cosa manca |
|---|---|---|
| Dati dell'app in `%LOCALAPPDATA%\dev.plutonio.app\data` (SQLite, migrazioni 0001-0008, backup) | Il database resta locale e separato per PC | Un'identità del PC e dell'ecosistema |
| `adapter-claude/environment.rs`: trova Claude Code, cartella di configurazione, `claude plugin list --json`, controllo di salute | Passo 2 e confronto dei plugin | Stato dell'accesso (`claude auth status`) e versione minima |
| `dist`: chiave Ed25519 protetta con DPAPI, manifesto con impronte SHA-256 e firma, importazione che controlla prima la firma (Fase 8) | Formato e controlli delle "raccolte firmate" per i file dell'ecosistema | Più chiavi (una per PC) e un elenco dei PC membri |
| `installer` + `adapter-claude/plan.rs`: anteprima, backup, installazione con `claude plugin`, annullamento (Fase 5) | Passo 5: ogni installazione passa da qui, con le stesse conferme | Un "piano di allineamento" che raggruppa più installazioni |
| `adapter-skills` (Fase 8): skill nelle cartelle di Gemini/Codex | Invariato | — |
| `embed` + `brain` (Fase 7): modello locale scaricato una volta con conferma | Passo 3 | Controllo "già presente e integro" per non riscaricare |
| `orchestrator` (Fase 6) + profilo di autonomia (D-07) | Passo 4 | Una prova breve di funzionamento |
| `fetch`: GitHub in sola lettura | Riprendere da GitHub i componenti alla versione fissata | — |
| Schermate in `app/ui/src/screens` | Stile e componenti | Schermata "Primo avvio" e "Ecosistema" |

## 3. Funzione 1 — Più computer collegati allo stesso ecosistema

### 3.1 Che cosa si condivide e che cosa no

- **Si condivide la configurazione**: elenco dei componenti approvati con versione e impronte, decisioni di approvazione e limitazioni, profilo di autonomia, regole e sorgenti seguite, automazioni (spente per default sul PC nuovo), elenco dei progetti (solo nome e consensi, non i file), le schede della base (§5).
- **Si copiano i file** solo dei componenti che non si possono riprendere dalla fonte: i plugin creati dal Builder e le raccolte importate da cartella. Gli altri si riprendono da GitHub al commit fissato, controllando le impronte.
- **Non si condivide**: il database SQLite (mai in una cartella sincronizzata: rischio di file rovinato), i backup, i documenti e la memoria del Second Brain, le chiavi private, i registri.

### 3.2 Il "cuore" condiviso

Una cartella `PlutonioEcosistema` con file JSON firmati:

- `ecosystem.json`: nome, identificativo, data di creazione, chiave del PC fondatore.
- `members/<pc-id>.json`: un file per PC (nome del PC, impronta della sua chiave pubblica, versione di Plutonio, ultima visita). **Ogni PC scrive solo i propri file**: così un servizio di sincronizzazione non crea copie in conflitto.
- `changes/<pc-id>/<numero>.json`: cambi di configurazione numerati e firmati dal PC che li fa (per esempio "approvato il componente X alla versione Y"). Lo stato dell'ecosistema è la somma ordinata dei cambi. Due PC che cambiano la stessa cosa: vince l'ultimo per orario, e Plutonio lo mostra.
- `files/<sha256>/…`: i file dei componenti da copiare (§3.1), nel formato delle raccolte firmate della Fase 8.

Ogni file si legge **prima** controllando firma e impronte; un file non firmato da un membro accettato si ignora e si segnala.

### 3.3 Come viaggia la cartella tra i PC (scelta D-34, in attesa)

Opzioni messe davanti a Valerio: (a) una cartella che lui già sincronizza tra i PC, per esempio OneDrive — consigliata: automatica, Plutonio non riceve password né account; (b) un repository GitHub privato — richiederebbe a Plutonio un accesso in scrittura a GitHub, oggi escluso dalle regole (rete solo in lettura); (c) un file esportato portato a mano. La (c) resta comunque disponibile come riserva in tutti i casi.

Rischio noto della (a): i servizi di sincronizzazione creano copie con il nome del PC quando due computer modificano lo stesso file (segnalazioni su Microsoft Q&A, lette il 2026-12-07: https://learn.microsoft.com/en-us/answers/questions/456703/sharepoint-duplicate-files-in-onedrive-with-file-n). Il disegno "un file per PC, mai riscritto da altri" lo evita; Plutonio ignora e segnala ogni file in più.

### 3.4 Fiducia tra PC

- Ogni PC ha la propria chiave (DPAPI la lega a quell'utente su quel PC: non si copia).
- Quando un PC nuovo si collega, Plutonio mostra nome e impronta breve del PC fondatore; Valerio conferma. Il PC nuovo aggiunge il proprio file membro.
- Sugli altri PC, alla prima lettura, compare "Nuovo computer nell'ecosistema: <nome>, impronta …. Lo accetti?". Finché non è accettato, i suoi cambi non contano.
- Un PC si può togliere dall'ecosistema: i suoi cambi futuri vengono ignorati.

### 3.5 Collegarsi a un ecosistema esistente

1. Valerio indica la cartella (o il file).
2. Plutonio controlla firme e impronte, poi calcola il **piano di allineamento**: per ogni componente dell'ecosistema, che cosa c'è su questo PC (nel catalogo di Plutonio, installato in Claude Code, versione) e che cosa manca.
3. Mostra il piano in parole semplici ("12 da prendere da GitHub, 3 da copiare dalla cartella, 2 già a posto, 1 da controllare a mano") con l'anteprima di ogni installazione.
4. Per ogni componente: importazione in sola lettura, verifica (Fase 3) **rifatta su questo PC**, confronto delle impronte con quelle dell'ecosistema; solo se coincidono il componente eredita l'approvazione. Se non coincidono: "da verificare", non si installa.
5. Installazione con l'installatore della Fase 5 (backup, anteprima, annullamento), con le conferme previste dal profilo di autonomia. Le installazioni nuove e quelle che aggiungono permessi chiedono sempre il sì.
6. Le automazioni arrivano **spente**: si accendono solo con il sì su quel PC.

## 4. Funzione 2 — Primo avvio guidato, ripetibile

Plutonio riconosce un'installazione nuova quando la sua cartella dati non ha ancora un'identità del PC. Il percorso si può riaprire dal menu ("Controlla la configurazione") in ogni momento. Ogni passo ha tre esiti: **a posto** (nessuna azione), **da fare** (con il pulsante che lo fa), **non possibile** (con il motivo e che cosa serve).

| Passo | Che cosa controlla | Che cosa fa da solo | Che cosa chiede |
|---|---|---|---|
| 0. Ecosistema | Identità del PC | Crea l'identità del PC | Crea nuovo / collegati a esistente (§3) |
| 1. Computer | Windows 10 1809+ o 11, x64, spazio su disco, WebView2, Git for Windows (facoltativo, consigliato da Claude Code), rete | Solo letture | Nulla, salvo spiegare cosa manca |
| 2. Claude Code | `claude --version` (versione minima fissata da Plutonio), `claude auth status` (JSON, esito 0 = accesso fatto), `claude doctor` | Se manca, **con il sì**: installatore ufficiale via WinGet (`winget install Anthropic.ClaudeCode`) — da verificare sul PC (tappa 9.0) | L'accesso: Plutonio apre `claude auth login`, Valerio accede nel browser; Plutonio non vede mai la password |
| 3. Second Brain | Database pronto (schema), modello locale presente con impronte giuste, `onnxruntime.dll` | Prepara i dati; se il modello manca, lo scarica **con il sì** (circa 510 MB la prima volta, Fase 7) | Il sì al download |
| 4. Orchestratore | Profilo di autonomia, cartella di lavoro, prova breve senza strumenti con il Claude Code del PC | Prepara le impostazioni (profilo dall'ecosistema o "Autonomo controllato", D-07) | Il sì alla prova breve (pochi centesimi sull'abbonamento) |
| 5. Plugin e skill | Componenti previsti (ecosistema o base §5) contro catalogo e Claude Code del PC | Piano di allineamento (§3.5) | I sì richiesti dall'installatore e dal profilo |
| 6. Verifica finale | Claude Code vede i plugin installati (`claude plugin list --json`), controllo di salute della Fase 5, Second Brain risponde a una ricerca, orchestratore pronto | Solo letture | Nulla; mostra un riepilogo "funziona / non funziona / non provato" |

Regole: niente si reinstalla se versione e impronte sono già giuste; nessun dato di Valerio cambia senza anteprima e copia di sicurezza; ogni passo scrive un evento nel registro; testi in italiano semplice, nessun comando da digitare a mano tranne quando un'installazione ufficiale lo impone (allora con un solo comando da copiare).

Nota sui limiti attuali: oggi Plutonio può avviare solo il comando `claude` (ADR-011). Avviare WinGet per installare Claude Code è un **allargamento** di quella regola: è nel perimetro da approvare con questo blueprint, limitato a quel solo pacchetto e solo con il sì. Se Valerio non lo approva, il passo 2 mostra il comando ufficiale da copiare e poi ricontrolla da solo.

## 5. Funzione 3 — Base dell'ecosistema

### 5.1 Contenuto

Un file `app/core/seed/ecosystem-base.json` distribuito con Plutonio, preparato da: master §5.1-§5.7 e §25 (circa 45 voci) e `docs/repository-research.csv` (37 repository già esaminati il 2026-12-07, con commit, licenza e tipo). Per ogni voce:

| Campo | Contenuto | Se non noto |
|---|---|---|
| Scheda | nome, descrizione delle funzioni | — |
| Fonte | indirizzo, commit esaminato, data del controllo | `unknown` |
| Categoria e tipo | tipo tecnico (skill, plugin, agent, hook, MCP, tool, framework, servizio) e ruolo (harness, trasversale, dominio, ambiente, integrazione) | `unknown` |
| Dipendenze e requisiti | runtime, programmi, account, chiavi | `unknown` |
| Compatibilità | con Claude Code (dichiarata / verificata da Plutonio / non compatibile / `unknown`) e con gli altri componenti (rimando ai risultati della verifica) | `unknown` |
| Installazione prevista | plugin dal marketplace locale; skill in cartella; solo esportazione; **non installabile da Plutonio** (tool, framework, servizio esterno); solo riferimento | — |
| Licenza | SPDX | `unknown` |
| Stato di preparazione | vedi §5.2 | — |

### 5.2 Stati di preparazione (per l'ecosistema)

`da_importare` (scheda pronta, nulla scaricato) → `da_verificare` (importato, verifica non finita o con dubbi) → `da_installare` (approvato, non ancora installato su questo PC) → `da_configurare` (installato ma serve un'impostazione, una chiave o un account) → `pronto` (installato e controllo di salute superato su questo PC).
Fuori dal percorso: `solo_riferimento` (per esempio licenza AGPL/GPL, framework, servizi) e `escluso` (scelta di Valerio).

Regole:
- Lo stato "installato/funzionante" non si scrive mai nella base: si **calcola** su ogni PC dai dati veri (installazioni della Fase 5 e controllo di salute). La base parte con `da_importare`, `da_verificare` o `solo_riferimento`.
- Il passaggio a `da_installare` richiede l'approvazione vera di Plutonio (verifica Fase 3 + sì di Valerio): la base non approva nulla.
- Le stelle GitHub non entrano in nessuno stato (invariante 8).

### 5.3 Uso

Alla creazione dell'ecosistema la base diventa l'elenco dei "componenti previsti"; Valerio può togliere voci (`escluso`). Sul PC di oggi, le voci che corrispondono ai 91 componenti già nel catalogo vengono collegate a quelli (stessa fonte), senza toccarli.

## 6. Dati (migrazione 0009, da progettare in dettaglio alla tappa 9.0)

Tabelle nuove: `device` (identità del PC), `ecosystem` e `ecosystem_member` (PC accettati, impronte), `ecosystem_change` (cambi letti e applicati, con firma), `expected_component` (voce della base o dell'ecosistema, stato di preparazione, legame al componente del catalogo), `setup_run` e `setup_step` (ogni giro del primo avvio con esito per passo). Schemi JSON nuovi con esempi validi e non validi: `ecosystem`, `ecosystem-member`, `ecosystem-change`, `ecosystem-base-entry`, `alignment-plan`, `setup-report`.

## 7. Prove previste (casi di accettazione T-28…T-36)

| ID | Prova | Dove |
|---|---|---|
| T-28 | PC nuovo riconosciuto: cartella dati vuota → primo avvio con le due scelte | cloud + PC |
| T-29 | Ecosistema creato su un PC e letto su un secondo "PC" (seconda cartella dati, seconda chiave): firme controllate, membro nuovo da accettare | cloud |
| T-30 | File manomesso o non firmato nella cartella condivisa → ignorato e segnalato, nessun cambio applicato | cloud |
| T-31 | Piano di allineamento: già a posto / da prendere / da copiare / impronta diversa → "da verificare", non installato | cloud + PC (profilo Claude separato) |
| T-32 | Primo avvio ripetuto su un PC già configurato → tutti i passi "a posto", nessuna installazione, nessun download | cloud + PC |
| T-33 | Claude Code assente o accesso non fatto → passo 2 "da fare" con spiegazione; dopo l'accesso, rilancio "a posto" | PC |
| T-34 | Base dell'ecosistema: tutte le voci valide per lo schema, nessuna con stato "pronto" o "installato" nella base; campi ignoti `unknown` | cloud |
| T-35 | Una scheda presente non viene mai mostrata come installata se il controllo di salute non lo conferma | cloud |
| T-36 | Due PC veri: secondo PC di Valerio collegato all'ecosistema, allineato, verifica finale | PC (solo se Valerio ha un secondo PC disponibile; altrimenti "non provato") |

## 8. Ordine di lavoro

| Tappa | Contenuto | Sì di Valerio |
|---|---|---|
| 9.0 | Verifiche alla fonte: WinGet e `claude auth status` sul PC (versione 2.1.332 o successiva), comportamento della cartella sincronizzata, schemi, migrazione 0009 | Sì per una prova di sola lettura sul PC |
| 9.1 | Base dell'ecosistema: file `ecosystem-base.json` dalle fonti, schema e prova T-34 | No |
| 9.2 | Identità del PC, ecosistema, firme multi-PC, cartella condivisa (T-29, T-30) | No |
| 9.3 | Piano di allineamento (T-31, T-35) | No |
| 9.4 | Primo avvio guidato, sei passi, ripetibile (T-28, T-32, T-33) | No |
| 9.5 | Schermate "Primo avvio" ed "Ecosistema", prove nel browser | No |
| 9.6 | Prove sul PC: primo avvio su dati separati, poi (se c'è) secondo PC | Sì, uno alla volta |

Poi si riprende la rifinitura (R.1-R.6 di `specs/release-1.0-blueprint.md`) con tutto dentro.

## 9. Rischi e punti aperti

- **D-34** (in attesa): come viaggia la cartella tra i PC.
- Avviare WinGet allarga ADR-011 (§4): da approvare esplicitamente.
- `claude auth login` apre il browser: da verificare alla 9.0 che Plutonio possa avviarlo senza terminale visibile; altrimenti si mostra il comando.
- Se Valerio ha un solo PC, la T-36 resta "non provata" e lo si scrive.
- Gli strumenti che non sono skill o plugin (Whisper, FFmpeg, Remotion, servizi) restano schede con "non installabile da Plutonio": il passo 5 lo dice invece di provarci.

## 10. Fonti verificate il 2026-12-07

- Installazione di Claude Code su Windows (installatore nativo `irm https://claude.ai/install.ps1 | iex`, WinGet `winget install Anthropic.ClaudeCode` senza aggiornamento automatico, niente amministratore, Git for Windows facoltativo, Windows 10 1809+, `claude --version`, `claude doctor`, binario firmato "Anthropic, PBC"): https://code.claude.com/docs/en/setup
- `claude auth login`, `claude auth status` (JSON, esito 0 se l'accesso è fatto, 1 se no), `claude doctor`, `claude plugin`: https://code.claude.com/docs/en/cli-reference
- Copie in conflitto nei servizi di sincronizzazione: vedi §3.3.
