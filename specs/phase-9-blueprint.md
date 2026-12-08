# Blueprint della Fase 9 — Più computer, primo avvio guidato e base dell'ecosistema

**Versione:** 0.1 · **Data:** 2026-12-07 · **Stato:** approvato da Valerio il 2026-12-08 alle 00:13 UTC (D-33).
**Ramo:** `claude/project-thread-a7h0u9`.
**Origine:** richiesta scritta di Valerio del 2026-12-08 00:43 (ora di Roma) «Installazione multi-computer, tutorial guidato e catalogazione iniziale dei componenti». Scelta D-32: le tre funzioni entrano nella versione 1.0 come Fase 9, prima del collaudo finale.

> Questo documento **progetta**. Niente di quanto descritto qui è già implementato, installato o provato. Lo stato di ogni parte sarà scritto in `docs/phase-9-results.md` solo dopo prove eseguite.

## 1. Che cosa si ottiene alla fine della Fase 9

1. **Più computer, un solo ecosistema.** Plutonio installato su ogni PC dove Valerio usa Claude Code. Al primo avvio su un PC nuovo propone: *collegarsi a un ecosistema esistente* oppure *crearne uno nuovo*. Se si collega, confronta il PC con l'ecosistema e guida l'installazione di ciò che manca.
2. **Primo avvio guidato, ripetibile.** Sei passi (computer, Claude Code, Second Brain, orchestratore, plugin e skill, verifica finale) con domande semplici. Rilanciato, controlla e interviene solo dove serve.
3. **Una base dell'ecosistema già pronta.** Plutonio non parte vuoto: contiene una scheda per ogni skill, plugin e strumento del manuale iniziale (master §5 e §25), con stato di preparazione esplicito. Una scheda non vuol dire mai "installato" né "funzionante".

Fuori dalla Fase 9: sincronizzare i contenuti del Second Brain (documenti, note, lezioni) tra PC; Mac e Linux (D-02); firma del programma; aggiornamento automatico di Plutonio. Restano possibili richieste future, non si fanno qui.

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
- **Non si condivide**: il database SQLite (resta locale: copiarlo tra PC rischia di rovinarlo), i backup, i documenti e la memoria del Second Brain, le chiavi private, i registri.

### 3.2 Il "cuore" condiviso

Un repository GitHub privato (§3.3) con file JSON firmati:

- `ecosystem.json`: nome, identificativo, data di creazione, chiave del PC fondatore.
- `members/<pc-id>.json`: un file per PC (nome del PC, impronta della sua chiave pubblica, versione di Plutonio, ultima visita). **Ogni PC scrive solo i propri file**: così un servizio di sincronizzazione non crea copie in conflitto.
- `changes/<pc-id>/<numero>.json`: cambi di configurazione numerati e firmati dal PC che li fa (per esempio "approvato il componente X alla versione Y"). Lo stato dell'ecosistema è la somma ordinata dei cambi. Due PC che cambiano la stessa cosa: vince l'ultimo per orario, e Plutonio lo mostra.
- `files/<sha256>/…`: i file dei componenti da copiare (§3.1), nel formato delle raccolte firmate della Fase 8.

Ogni file si legge **prima** controllando firma e impronte; un file non firmato da un membro accettato si ignora e si segnala.

### 3.3 Come viaggia tra i PC: repository GitHub privato (D-34)

**Scelta di Valerio (D-34, 2026-12-07 23:46 UTC):** il cuore condiviso sta in un **repository GitHub privato** dedicato (per esempio `plutonio-ecosistema`), con la stessa struttura di cartelle del §3.2. Alternative scartate da lui: cartella sincronizzata (OneDrive) e file portato a mano (quest'ultimo resta come riserva se GitHub non è raggiungibile).

Come funziona:
- **Il repository lo crea Valerio** su GitHub (privato, vuoto). Plutonio non crea repository.
- **Accesso:** un *fine-grained personal access token* creato da Valerio su GitHub (Impostazioni → Developer settings → Fine-grained tokens), limitato a **quel solo repository** («Only select repositories») e al solo permesso **Contents: read and write**, con scadenza (proposta: 1 anno). Fonte: https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/managing-your-personal-access-tokens (copia consultata il 2026-12-07, datata 2026-10-31: da riverificare alla tappa 9.0).
- Il token si incolla **una volta per PC** nel primo avvio; Plutonio lo salva protetto con DPAPI (come la chiave della Fase 8), non lo scrive mai in registri, rapporti, prompt o nel repository, e lo usa solo nel modulo di rete `plutonio-fetch`, solo verso quel repository. Se scade, il primo avvio lo segnala e chiede il nuovo.
- **Letture e scritture** con l'API REST di GitHub per i contenuti dei file (nessun programma `git` avviato). Il controllo di versione di GitHub su ogni file (sha) impedisce di sovrascrivere il lavoro di un altro PC; il disegno "un file per PC" (§3.2) evita comunque i conflitti.
- **Senza rete:** Plutonio lavora con l'ultima copia letta; i cambi del PC aspettano in coda e partono al ritorno della rete, mostrando "da inviare".
- I file restano **firmati** anche su GitHub: chi avesse accesso al repository non può far accettare un cambio senza la chiave di un PC membro.

**Cambio di regola da approvare con questo blueprint:** finora Plutonio usava la rete solo in lettura e senza credenziali. La Fase 9 aggiunge **una sola eccezione**: scrittura sul solo repository dell'ecosistema, con il solo token di Valerio limitato a quel repository. Nient'altro cambia (GitHub resta in sola lettura per tutte le sorgenti importate).

### 3.4 Fiducia tra PC

- Ogni PC ha la propria chiave (DPAPI la lega a quell'utente su quel PC: non si copia).
- Quando un PC nuovo si collega, Plutonio mostra nome e impronta breve del PC fondatore; Valerio conferma. Il PC nuovo aggiunge il proprio file membro.
- Sugli altri PC, alla prima lettura, compare "Nuovo computer nell'ecosistema: <nome>, impronta …. Lo accetti?". Finché non è accettato, i suoi cambi non contano.
- Un PC si può togliere dall'ecosistema: i suoi cambi futuri vengono ignorati.

### 3.5 Collegarsi a un ecosistema esistente

1. Valerio indica il repository dell'ecosistema e incolla il token (o, in riserva, sceglie un file esportato).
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


## 5-bis. Connettori e programmi esterni (D-35, D-36)

Valerio ha deciso (2026-12-08) che il pacchetto iniziale comprende **tutte** le voci della base, non solo skill e plugin. Due modi d'installazione nuovi (dal D-40 senza un sì per voce: vedi §5-quinquies), anteprima, registrazione e disinstallazione:

**Connettori (MCP).** Plutonio li aggiunge a Claude Code con il comando ufficiale `claude mcp add` in ambito `user`, e li toglie con `claude mcp remove` (fonte: https://code.claude.com/docs/en/mcp, letta il 2026-12-08). Server remoti (per esempio Figma: `claude mcp add --transport http figma https://mcp.figma.com/mcp`, fonte https://developers.figma.com/docs/figma-mcp-server/remote-server-installation/, letta il 2026-12-08): nessun codice gira sul PC. L'accesso all'account (Figma, ElevenLabs, Hostinger, n8n) lo fa **la persona dentro Claude Code** con `/mcp`: Plutonio non chiede, non vede e non salva password o chiavi. Server locali (che fanno girare un programma sul PC, per esempio quelli di FFmpeg Skill, n8n o UI UX Pro Max): trattati come programmi esterni (sotto), con versione fissata. Il comando e l'indirizzo esatti di ogni connettore si verificano alla fonte prima di scriverli nella base.

**Programmi esterni** (Whisper, Remotion, Playwright, Browser Use, HyperFrames, Graphify, RTK, Video Use, Wispr Flow, Google Antigravity, Vercel Skills CLI, MiroFish, RobustVideoMatting, FFmpeg come requisito). Plutonio li installa solo con il **canale ufficiale indicato dal progetto** (WinGet, npm, pip in un ambiente Python separato gestito da Plutonio, oppure l'installatore ufficiale), con **versione fissata** e impronta dove il canale la fornisce. Prima di ognuno: scheda con licenza, requisiti (Python, Node.js, FFmpeg, GPU, spazio), rischi e comando esatto; poi il sì. Dopo: controllo che il programma risponda (per esempio la versione), registrazione nel registro, voce in «Installati» con «Disinstalla». Un programma senza canale ufficiale verificabile resta «da verificare» con la spiegazione, e non si installa.

**Avvisi obbligatori nella scheda e nella conferma:** ECC (molto grande: oltre 1.000 skill e molti hook; il manuale consiglia di scegliere le parti), MiroFish (licenza AGPL-3.0), RobustVideoMatting (licenza GPL-3.0, progetto non mantenuto). Il «repository di Claude Code» è Claude Code stesso: lo installa il passo 2 del primo avvio, non una voce a parte.

**Regole che cambiano (solo dalla Fase 9):** Plutonio può avviare, oltre a `claude`, i programmi d'installazione dei canali ufficiali (`winget`, `npm`, `pip` nell'ambiente separato, l'installatore ufficiale), solo per una voce della base, solo con il sì per quella voce, con il comando mostrato prima. Resta vietato eseguire il codice importato fuori da questo percorso, e resta vietato installare qualcosa che la verifica ha bloccato.

Prove aggiunte: T-37 (connettore remoto aggiunto in un profilo Claude separato, visibile con `claude mcp list`, rimosso senza lasciare tracce; nessuna credenziale in Plutonio) e T-38 (programma esterno: anteprima con comando, licenza e requisiti; senza sì nessun comando parte; installazione e disinstallazione registrate; voce senza canale verificato non installabile).

## 5-ter. Il ponte: Claude Code come posto di lavoro (D-38)

Valerio ha deciso (2026-12-08, 00:30 UTC) che lavora **sempre in Claude Code** per progetti e domande. Plutonio installa, aggiorna e controlla; dentro Claude Code arrivano l'orchestratore e il collegamento al Second Brain, in ambito utente (D-37).

**Orchestratore dentro Claude Code: plugin `plutonio`.** Plutonio genera un suo plugin senza codice eseguibile (solo skill e agenti in Markdown, come i plugin del Builder), lo valida con `claude plugin validate --strict` e lo installa con `claude plugin install --scope user` dal marketplace locale `plutonio-local` (regole della Fase 5, invariate). Contiene:
- la skill `orchestratore`: come smistare un lavoro, quando usare quale componente; l'elenco è **generato dal catalogo di Plutonio** con i soli componenti che il controllo di salute dà «pronti» su quel PC (mai le schede solo catalogate, §5.2);
- due agenti, `pianificatore` e `controllore`, con gli stessi compiti della Fase 6 (piano a passi, controllo del risultato), senza strumenti in più di quelli che Claude Code già concede;
- quando cambia ciò che è installato, Plutonio rigenera il plugin con una versione più alta e lo aggiorna (comando `claude plugin update`, già usato in Fase 5).
Fonti: https://code.claude.com/docs/en/plugins-reference (componenti `skills/`, `agents/`, nomi `plugin:agente`, `.mcp.json`; letta il 2026-12-08). L'orchestratore della Fase 6 dentro l'app resta, per chi vuole il lavoro su copia con «Applica».

**Second Brain: resta in Plutonio, con un connettore locale `plutonio-brain`.** Il database, la ricerca per significato e il modello locale restano dove sono. Plutonio aggiunge a Claude Code un server MCP locale **stdio** (nessuna porta aperta, nessun servizio sempre acceso: lo avvia Claude Code a inizio sessione e lo chiude alla fine) con `claude mcp add --scope user plutonio-brain -- "<percorso>\plutonio-mcp.exe"` (fonte: https://code.claude.com/docs/en/mcp, letta il 2026-12-08: «Stdio servers run as local processes», «Everything after `--` is passed to the server untouched», ambito `user` = tutti i progetti, salvato in `~/.claude.json`). Il connettore è **separato dal plugin** così il plugin resta senza codice eseguibile (regola della Fase 5). `plutonio-mcp.exe` è un programma di Plutonio (non di terzi), nell'installatore dell'app.
- Strumenti offerti a Claude: `cerca` (testo e significato, con citazioni), `leggi` (un documento o un pezzo citato), `lezioni` (le lezioni approvate), `componenti` (che cosa è pronto su questo PC), `proponi_nota` (una proposta, **non** salvata: entra nel Second Brain solo dopo il sì di Valerio in Plutonio).
- Solo lettura del database (SQLite in modalità WAL, già attiva: l'app aperta e il connettore convivono), tranne la coda delle proposte.
- Consenso: il connettore manda a Claude solo l'area «Generale» e i progetti col consenso della Fase 7; gli altri non compaiono. Testi passati dal mascheratore dei segreti.
- Nessuna rete nel connettore, nessun modello oltre al calcolo locale dei vettori già approvato in Fase 7.
- La versione esatta del protocollo MCP e il formato dei messaggi si verificano alla fonte alla tappa 9.9 prima del codice.

**Regole che cambiano:** Plutonio aggiunge a Claude Code un connettore **suo** (eseguibile proprio, firmato con l'app) oltre ai connettori della base (D-36), con il comando mostrato prima e un sì. Tutto il resto resta: niente esecuzione di codice importato, niente porte, niente servizi persistenti.

Prove aggiunte: T-39 (plugin `plutonio` generato dal catalogo: valido con `--strict`, elenca solo i componenti pronti, installato e tolto in un profilo Claude separato) e T-40 (connettore `plutonio-brain`: risponde a `initialize`, `tools/list`, `tools/call`; non mostra progetti senza consenso; `proponi_nota` non scrive nel Second Brain finché Valerio non approva; nessun segreto nelle risposte; visibile con `claude mcp list` in un profilo separato).

## 5-quater. Ciò che c'è già in Claude Code: controllo e pulizia (D-39)

Valerio ha deciso (2026-12-08, 00:46 UTC) che Plutonio controlli anche plugin, skill e connettori già presenti in Claude Code che **non** ha installato lui (installati a mano, da Claude Desktop o da altri programmi), e che possa toglierli.

- **Lettura:** con i comandi ufficiali (`claude plugin list --json`, `claude mcp list`) e leggendo le cartelle delle skill di Claude Code (`~/.claude/skills`) e dei plugin già scaricati, senza avviare nulla.
- **Controllo:** ogni voce trovata si importa **in sola lettura** nel catalogo (origine «già presente sul PC») e passa la stessa verifica della Fase 3 (sicurezza, doppioni, contrasti con la base e con ciò che Plutonio installa). Il risultato compare nel passo 5 del primo avvio e nella schermata «Installati», sezione «Altro in Claude Code», con una proposta per voce: tenere, tenere con avviso, togliere.
- **Rimozione:** solo con un sì per ogni voce, mostrando prima che cosa cambia. Plugin con `claude plugin uninstall` (e `claude plugin marketplace remove` se l'elenco resta vuoto), connettori con `claude mcp remove`, skill spostate in una cartella di copia di Plutonio (non cancellate). Prima: copia delle impostazioni di Claude Code; dopo: controllo che Claude Code funzioni. Ogni rimozione si può annullare («Rimetti com'era»).
- **Limiti:** Plutonio non tocca i plugin gestiti dall'organizzazione (ambito `managed`) né i file dei progetti (ambito `project`): li mostra e basta. I connettori aggiunti dentro Claude Desktop o claude.ai e non visibili da `claude mcp list` restano «non verificabili».

Prova aggiunta: T-41 (profilo Claude separato con un plugin, una skill e un connettore messi a mano: Plutonio li trova, li verifica, propone; senza sì non toglie nulla; col sì toglie e salva la copia; «Rimetti com'era» riporta tutto come prima; ambito managed non toccato).

## 5-quinquies. Regola generale delle autorizzazioni (D-40)

Valerio ha deciso (2026-12-08, 00:59 UTC, confermato con la scheda delle 01:08 UTC) che questa è una **regola generale di Plutonio**, non un'opzione del primo avvio.

**Si fa in automatico, senza chiedere a ogni passo:** tutto ciò che appartiene alla configurazione standard già decisa. Cioè: le voci della base dell'ecosistema (skill, plugin, connettori e programmi esterni, anche quelli che contengono programmi), il Second Brain, l'orchestratore, il ponte verso Claude Code (plugin `plutonio` e connettore `plutonio-brain`), le dipendenze necessarie, cartelle e file di Plutonio, i controlli di compatibilità e di salute, gli aggiornamenti e le configurazioni dei componenti già approvati, purché non cancellino né sostituiscano in modo distruttivo qualcosa che c'era.
- La persona avvia il lavoro una volta (per esempio «Prepara tutto» nel primo avvio); poi Plutonio procede da solo, mostra l'avanzamento e alla fine un riepilogo.
- Ogni voce passa prima la verifica della Fase 3: una voce **bloccata** non si installa mai e compare nel riepilogo con il motivo; una voce con avviso si installa e l'avviso resta visibile.
- Ciò che è già installato e in salute non si reinstalla; le dipendenze si risolvono in ordine (per esempio FFmpeg o Node.js prima di chi li usa); lo stato dell'ecosistema e il registro si aggiornano a ogni passo.
- Le versioni restano fissate e i canali restano quelli ufficiali del §5-bis; il comando di ogni passo si vede nel registro, non in una conferma.

**Si chiede il permesso solo in due casi:**
- **(A) Un componente nuovo**, cioè un plugin, una skill o un connettore che **non** è nella base o non è già stato approvato (per esempio uno nuovo da «Crea», da una fonte nuova o proposto dall'orchestratore). Prima del sì Plutonio spiega in parole semplici che cos'è, a che cosa serve e quali capacità aggiunge a Claude Code. Dopo il sì entra nella base e da lì segue la regola automatica.
- **(B) Una rimozione** da Claude Code di un plugin, una skill o un connettore (anche quelli trovati con il §5-quater). Prima del sì Plutonio dice quale, perché e che cosa cambia; la rimozione resta reversibile («Rimetti com'era»).

**Restano sempre alla persona:** gli accessi agli account (Claude, Figma, ElevenLabs, Hostinger, n8n, MaxFusion…) fatti dentro Claude Code, le richieste di Windows (UAC) che alcuni installatori mostrano, i costi (abbonamenti o servizi a pagamento: Plutonio non ne attiva).

**Che cosa cambia rispetto alle regole precedenti:** il «sì per ogni voce» del §5-bis (D-36), il sì per il ponte del §5-ter (D-38) e la conferma della prima installazione della Fase 5 non valgono più per le voci della base e per gli aggiornamenti non distruttivi: li sostituisce l'avvio unico. Restano valide la conferma di D-39 per le rimozioni (caso B) e tutte le conferme dell'app che non riguardano componenti (per esempio «Applica» dei compiti, mandare file a Claude, ripristinare una copia di sicurezza, cancellare dati).

Prova aggiunta: T-42 (profilo Claude separato e base ridotta di prova: un solo avvio installa tutte le voci senza altre conferme e salta quelle già presenti; una voce bloccata non si installa ed è spiegata; un componente nuovo e una rimozione si fermano in attesa del sì con la spiegazione; il registro contiene ogni passo).

## 6. Dati (migrazione 0009, da progettare in dettaglio alla tappa 9.0)

Tabelle nuove: `device` (identità del PC), `ecosystem` e `ecosystem_member` (PC accettati, impronte), `ecosystem_change` (cambi letti e applicati, con firma), `expected_component` (voce della base o dell'ecosistema, stato di preparazione, legame al componente del catalogo), `setup_run` e `setup_step` (ogni giro del primo avvio con esito per passo). Schemi JSON nuovi con esempi validi e non validi: `ecosystem`, `ecosystem-member`, `ecosystem-change`, `ecosystem-base-entry`, `alignment-plan`, `setup-report`.

## 7. Prove previste (casi di accettazione T-28…T-36)

| ID | Prova | Dove |
|---|---|---|
| T-28 | PC nuovo riconosciuto: cartella dati vuota → primo avvio con le due scelte | cloud + PC |
| T-29 | Ecosistema creato su un PC e letto su un secondo "PC" (seconda cartella dati, seconda chiave): firme controllate, membro nuovo da accettare | cloud |
| T-30 | File manomesso o non firmato nel repository dell'ecosistema → ignorato e segnalato, nessun cambio applicato | cloud |
| T-31 | Piano di allineamento: già a posto / da prendere / da copiare / impronta diversa → "da verificare", non installato | cloud + PC (profilo Claude separato) |
| T-32 | Primo avvio ripetuto su un PC già configurato → tutti i passi "a posto", nessuna installazione, nessun download | cloud + PC |
| T-33 | Claude Code assente o accesso non fatto → passo 2 "da fare" con spiegazione; dopo l'accesso, rilancio "a posto" | PC |
| T-34 | Base dell'ecosistema: tutte le voci valide per lo schema, nessuna con stato "pronto" o "installato" nella base; campi ignoti `unknown` | cloud |
| T-35 | Una scheda presente non viene mai mostrata come installata se il controllo di salute non lo conferma | cloud |
| T-39 | Plugin `plutonio` dal catalogo: valido, solo componenti pronti, installato e tolto in profilo separato | cloud + PC |
| T-40 | Connettore `plutonio-brain`: protocollo, consenso, proposte solo con sì, niente segreti | cloud + PC |
| T-41 | Componenti già presenti in Claude Code: trovati, verificati, tolti solo col sì e rimessi com'erano | cloud + PC |
| T-36 | Due PC veri: secondo PC di Valerio collegato all'ecosistema, allineato, verifica finale | PC (solo se Valerio ha un secondo PC disponibile; altrimenti "non provato") |

## 8. Ordine di lavoro

| Tappa | Contenuto | Sì di Valerio |
|---|---|---|
| 9.0 | Verifiche alla fonte: WinGet e `claude auth status` sul PC (versione 2.1.332 o successiva), token a grana fine e API dei contenuti di GitHub (su un repository creato da Valerio), schemi, migrazione 0009 | Sì per una prova di sola lettura sul PC; Valerio crea il repository e il token |
| 9.1 | Base dell'ecosistema: file `ecosystem-base.json` dalle fonti, schema e prova T-34 | No |
| 9.2 | Identità del PC, ecosistema, firme multi-PC, lettura e scrittura sul repository (con un GitHub finto in cloud) (T-29, T-30) | No |
| 9.3 | Piano di allineamento (T-31, T-35) | No |
| 9.4 | Primo avvio guidato, sei passi, ripetibile (T-28, T-32, T-33) | No |
| 9.5 | Schermate "Primo avvio" ed "Ecosistema", prove nel browser | No |
| 9.6 | Connettori (MCP) con `claude mcp add`, verificati in un profilo Claude separato (T-37) | No |
| 9.7 | Programmi esterni: canale ufficiale e versione di ogni voce verificati alla fonte, anteprima, installazione e disinstallazione (T-38) | No in cloud; sì per ogni programma sul PC |
| 9.8 | Prove sul PC: primo avvio su dati separati, connettori e programmi scelti da Valerio, poi (se c'è) secondo PC | Sì, uno alla volta |
| 9.10 | Ciò che c'è già in Claude Code: lettura, verifica, rimozione reversibile col sì (§5-quater, D-39, T-41) | No in cloud; sì per ogni rimozione sul PC |
| 9.9 | Il ponte (§5-ter, D-38): plugin `plutonio` con orchestratore e agenti, connettore locale `plutonio-brain` (T-39, T-40); poi prova sul PC dentro il Claude Code di Valerio | No in cloud; sì per la prova sul PC |

Poi si riprende la rifinitura (R.1-R.6 di `specs/release-1.0-blueprint.md`) con tutto dentro.

## 9. Rischi e punti aperti

- D-34 decisa: repository GitHub privato. Rischi: token scaduto o revocato (il primo avvio lo dice), GitHub non raggiungibile (si lavora con l'ultima copia; riserva: file esportato), limiti di frequenza dell'API (pochi file, letture rare: da misurare alla 9.0).
- Avviare WinGet allarga ADR-011 (§4): da approvare esplicitamente.
- `claude auth login` apre il browser: da verificare alla 9.0 che Plutonio possa avviarlo senza terminale visibile; altrimenti si mostra il comando.
- Se Valerio ha un solo PC, la T-36 resta "non provata" e lo si scrive.
- Programmi esterni (D-36): alcuni richiedono Python, Node.js, FFmpeg o una GPU; altri potrebbero non avere un canale ufficiale per Windows. La verifica alla fonte della 9.7 lo dirà voce per voce.

## 10. Fonti verificate il 2026-12-07

- Installazione di Claude Code su Windows (installatore nativo `irm https://claude.ai/install.ps1 | iex`, WinGet `winget install Anthropic.ClaudeCode` senza aggiornamento automatico, niente amministratore, Git for Windows facoltativo, Windows 10 1809+, `claude --version`, `claude doctor`, binario firmato "Anthropic, PBC"): https://code.claude.com/docs/en/setup
- `claude auth login`, `claude auth status` (JSON, esito 0 se l'accesso è fatto, 1 se no), `claude doctor`, `claude plugin`: https://code.claude.com/docs/en/cli-reference
- Token a grana fine di GitHub (solo repository scelti, permesso Contents read and write, scadenza): https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/managing-your-personal-access-tokens
