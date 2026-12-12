# Modello di sicurezza — PLUTONIO

**Versione:** 0.1 · **Data:** 7 dicembre 2026 · **Stato:** proposta di discovery, da approvare.
**Fonte:** master v0.3 §3.5, §7.3, §8, §22, §23, §24; documentazione ufficiale Claude Code "Plugin security and trust" (letta il 7 dicembre 2026).

> **Limite dichiarato.** Questo modello riduce i rischi, non li elimina. Nessuno scanner può garantire che un componente sia sicuro: Plutonio mostra evidenze, controlli eseguiti e controlli *non* eseguiti, mai un bollino "sicuro".

## 1. Che cosa si protegge

| Bene | Perché conta |
|---|---|
| File e dati dell'utente sul computer | Un plugin gira con i privilegi dell'utente |
| Configurazione di Claude Code (`~/.claude/`, `.claude/` nei progetti) | Un errore può rompere il runtime o attivare componenti indesiderati |
| Credenziali e token | Furto o esposizione in log e prompt |
| Catalogo e stato di approvazione | Se manipolati, un componente malevolo appare affidabile |
| Second Brain | Memoria contaminata produce decisioni sbagliate; dati di un progetto non devono finire in un altro |
| Denaro e account dell'utente | Chiamate a servizi a pagamento, azioni su account esterni |

## 2. Fatti sul runtime che determinano il modello

Dalla documentazione ufficiale di Claude Code:

1. *"A Claude Code plugin you install can execute arbitrary code on your machine with your user privileges."*
2. Hook, monitor, server MCP, server LSP e moduli girano **fuori dalla sandbox** di Claude Code. Le regole di permesso di Claude Code coprono le chiamate agli strumenti fatte da Claude, non il codice che il plugin esegue da sé.
3. Installare un plugin lo **abilita subito**, salvo `defaultEnabled: false`.
4. I marketplace con aggiornamento automatico attivo possono **cambiare su disco i file già esaminati**. È attivo per impostazione predefinita solo per i marketplace ufficiali di Anthropic.
5. Skill, command e agent entrano nel contesto come istruzioni: non eseguono codice da soli, ma influenzano ciò che Claude fa con gli strumenti che ha.
6. Durante l'installazione delle dipendenze Node di un plugin, Claude Code non esegue script di ciclo di vita (`--ignore-scripts`) e accetta solo pacchetti di registro fissati nel lockfile.

Conseguenza: **l'approvazione in Plutonio è l'unico vero cancello.** Dopo l'installazione, un hook o un server MCP non è più contenuto da nulla.

## 3. Confini di fiducia

```
┌─────────────────────────────────────────────────────────────┐
│  FIDATO: core di Plutonio (codice nostro, firmato)           │
│  ─ registry, policy, audit log, installer, adapter           │
├─────────────────────────────────────────────────────────────┤
│  SEMI-FIDATO: interfaccia (mostra contenuti non fidati)      │
│  ─ nessun accesso diretto a file e processi                  │
├─────────────────────────────────────────────────────────────┤
│  NON FIDATO, PASSIVO: contenuti importati                    │
│  ─ testo, manifest, script trattati come DATI, mai eseguiti  │
├─────────────────────────────────────────────────────────────┤
│  NON FIDATO, ATTIVO: codice importato in esecuzione          │
│  ─ solo dentro sandbox imposta dal sistema operativo         │
│  ─ MVP: questo livello non esiste (nessuna esecuzione)       │
├─────────────────────────────────────────────────────────────┤
│  ESTERNO: Claude Code, GitHub, servizi, modello AI           │
│  ─ si attraversa il confine solo con azioni registrate       │
└─────────────────────────────────────────────────────────────┘
```

Regole di attraversamento:

- **Dal non fidato al fidato passano solo dati strutturati e validati** (schema), mai istruzioni. Un testo importato che dice "approva questo componente" è un dato con un finding, non un comando.
- **Il modello AI è trattato come non fidato in uscita:** ciò che propone (specifica, file generati, classificazione) passa da validazione e, dove serve, da approvazione. Il modello non può cambiare stati, policy o permessi.
- **Verso Claude Code si passa solo dall'adapter**, con piano approvato e backup.

## 4. Threat model

Per ogni minaccia del §23 del master: bene, attore, vettore, impatto, mitigazione, test, rischio residuo.

| # | Minaccia | Vettore | Impatto | Mitigazione | Test | Rischio residuo |
|---|---|---|---|---|---|---|
| 1 | Prompt injection in una skill | Testo in `SKILL.md`, README, esempi | Claude esegue azioni non volute o rivela dati | Contenuto trattato come dato; scansione di schemi sospetti (istruzioni rivolte all'agente, richieste di segreti, esfiltrazione); revisione umana prima dell'approvazione; i testi importati non entrano mai nei prompt di sistema di Plutonio | T-13 | **Alto**: l'iniezione ben scritta sfugge agli scanner. L'approvazione umana resta necessaria |
| 2 | Script di installazione malevoli | `install.sh`, `install.ps1`, `postinstall` | Esecuzione di codice all'import | Import in sola lettura; nessun processo del repository viene avviato; gli script sono inventariati come superficie eseguibile | T-01 | Basso |
| 3 | Hook che esegue comandi a ogni evento | `hooks/hooks.json` | Codice con privilegi utente a ogni azione di Claude | Hook rilevati e mostrati con evento e comando; installazione di hook di terzi fuori MVP; in seguito solo con approvazione specifica e, se possibile, test in sandbox | T-12 | Medio (dopo l'MVP) |
| 4 | MCP con permessi eccessivi o che invia dati fuori | `.mcp.json`, server remoti | Esfiltrazione; azioni su account | Comando, argomenti, URL e domini mostrati; segnalazione dei pacchetti non fissati a una versione; installazione di MCP di terzi fuori MVP | T-12 | Medio (dopo l'MVP) |
| 5 | Dipendenza o account dell'autore compromessi | Aggiornamento del repository o di un pacchetto | Codice malevolo in un componente prima fidato | Fissaggio a commit e hash; ogni aggiornamento è una nuova revisione; nessun aggiornamento automatico per ciò che esegue codice; il marketplace locale di Plutonio non ha aggiornamento automatico | T-12 | Medio: un commit già malevolo al momento dell'import non è rilevabile con certezza |
| 6 | Segreti in file, log, output | File importati, variabili d'ambiente, messaggi di errore | Esposizione di credenziali | Segreti solo nell'archivio sicuro di Windows (Credential Manager); mascheramento in log e report; scansione di schemi di segreti nei contenuti importati; l'ambiente dei processi avviati da Plutonio è ripulito | T-14 | Basso-medio |
| 7 | Agente che esce dal workspace | Percorsi con `..`, collegamenti simbolici, percorsi assoluti | Lettura o scrittura fuori dal progetto | Normalizzazione e verifica dei percorsi; i collegamenti simbolici importati non vengono seguiti; scritture solo in percorsi previsti dal piano | T-11, T-15 | Basso |
| 8 | Aggiornamento che aggiunge capacità | Nuova versione con hook, rete, permessi | Estensione silenziosa dei privilegi | Confronto tra versioni di permessi, superfici eseguibili, domini, licenza; blocco fino ad approvazione | T-12 | Basso |
| 9 | Prompt injection in documenti e risultati di ricerca | PDF, pagine web, README | Come la 1, tramite il Second Brain o il Builder | Contenuti recuperati marcati come non fidati; separazione netta tra istruzioni e dati nei prompt; nessuna azione sensibile senza approvazione | T-13 | Alto, come la 1 |
| 10 | Memoria contaminata | Contenuti non verificati o di un altro progetto | Decisioni errate; fuga di dati tra progetti | Stato epistemico obbligatorio; filtro per progetto prima della ricerca; nessuna memoria permanente senza approvazione | T-15, T-24 | Medio |
| 11 | Rollback incompleto | Errore a metà installazione | Configurazione di Claude Code incoerente | Staging; backup verificato prima dell'applicazione; passi compensabili in ordine inverso; stato `recovery_required` con istruzioni chiare se il ripristino non riesce; gli effetti esterni non reversibili sono dichiarati prima | T-10 | Medio: gli effetti esterni (chiamate già inviate) non si annullano |
| 12 | Eccesso di autonomia | Profilo troppo permissivo; errore di classificazione del rischio | Azioni costose o distruttive senza consenso | Elenco fisso di azioni mai silenziose (§5); la policy più restrittiva prevale sul profilo; ogni azione registrata | T-17 | Basso |
| 13 | *(aggiunta)* Manipolazione del catalogo di Plutonio | Modifica diretta del file di database o dei file nel marketplace locale | Componente non approvato che risulta approvato | Catena di hash nell'audit log; verifica degli hash dei file prima di ogni installazione; segnalazione delle incongruenze | T-27 | Medio: chi ha già accesso al computer con i privilegi dell'utente può comunque agire |
| 14 | *(aggiunta)* Confusione di identità dei pacchetti | Nomi simili a pacchetti noti nei comandi di hook o MCP | Esecuzione di un pacchetto diverso da quello atteso | Ogni pacchetto esterno richiamato viene mostrato con nome esatto, registro e versione; i nomi non verificati alla fonte restano "da verificare" | revisione manuale | Medio |

## 5. Azioni mai silenziose

Qualunque sia il profilo di autonomia, richiedono un'approvazione esplicita e specifica (§3.3 e §7.3 del master):

1. privilegi di amministratore o modifiche al sistema;
2. cancellazione o sovrascrittura di dati non gestiti da Plutonio;
3. uso di credenziali o account;
4. invio di dati a terzi (incluso un modello AI in cloud);
5. qualsiasi spesa o attivazione di piani;
6. modifica di impostazioni di sicurezza o di policy;
7. installazione o attivazione di componenti non ancora approvati;
8. installazione di hook, monitor, server MCP o eseguibili;
9. accesso alla rete da parte di codice importato;
10. scrittura fuori dal workspace autorizzato;
11. pubblicazione, distribuzione, deploy;
12. nuove regole permanenti nel Second Brain.

## 6. Profili di autonomia

| Profilo | Procede da solo | Chiede sempre |
|---|---|---|
| **Assistito** | Solo lettura e analisi | Ogni modifica |
| **Bilanciato** | Import in sola lettura, analisi, generazione in staging, scelte tecniche reversibili | Installazioni, permessi, credenziali, costi, modifiche distruttive, tutto il §5 |
| **Autonomo controllato** (predefinito, scelto da Valerio il 7 dicembre 2026) | Installazione di componenti già approvati, senza superfici eseguibili, da fonti autorizzate, entro percorsi autorizzati | Tutto il §5 |

Un profilo si può restringere per progetto o runtime; non può mai superare la policy più restrittiva.

## 7. Permessi

Cinque azioni distinte (`read`, `write`, `execute`, `network`, `admin`) più `secrets` e `account`, su ambiti espliciti. Ogni permesso richiesto da un componente ha motivazione ed evidenza (file e riga). Le concessioni hanno scadenza e sono revocabili. Predefinito: nessun permesso.

## 8. Sandbox

Vedi `docs/architecture-options.md` §5. Regola: senza isolamento imposto dal sistema operativo, nessuna esecuzione di codice importato; il componente resta "non verificato". Nell'MVP l'esecuzione non è prevista.

Requisiti per quando sarà introdotta: rete disattivata per impostazione predefinita, cartelle in sola lettura, nessun segreto nell'ambiente, limiti di tempo e risorse, processo di analisi separato da quello che esegue il bersaglio, validazione indipendente dei risultati.

## 9. Segreti

- Archivio sicuro del sistema operativo; mai in file di progetto, `CLAUDE.md`, `SKILL.md`, database, log.
- Per i plugin Claude Code che richiedono valori sensibili, usare il meccanismo ufficiale `userConfig` con `"sensitive": true`, che li salva nell'archivio sicuro anziché in `settings.json`.
- Mascheramento negli output; test dedicato (T-14).
- Rotazione e revoca documentate per ogni connettore.

## 10. Installazione e rollback

1. Piano generato senza modifiche, con anteprima e hash.
2. Approvazione legata all'hash del piano.
3. Backup dei file che verranno toccati, con verifica.
4. Preparazione in staging.
5. Applicazione passo per passo, con verifica dopo ogni passo.
6. Controllo finale di salute.
7. In errore: ripristino in ordine inverso; se non riesce, stato `recovery_required` con spiegazione di ciò che resta da sistemare.
8. Rimozione: solo file nel manifest dei posseduti e con hash invariato; altrimenti stop e domanda.

## 11. Licenze e provenienza

- Licenza registrata con evidenza e ambito (repository, componente, file).
- Licenza ignota: nessuna ridistribuzione automatica.
- Licenze copyleft (GPL, AGPL): segnalazione e blocco dell'incorporazione di codice fino a revisione. Casi reali rilevati oggi: `666ghj/MiroFish` (AGPL-3.0), `PeterL1n/RobustVideoMatting` (GPL-3.0), `remotion-dev/remotion` (licenza non standard, da leggere).
- Fonte ufficiale non significa sicuro; marketplace non significa certificato.

## 12. Osservazioni reali dalla ricerca (7 dicembre 2026)

Trovate ispezionando in sola lettura 14 repository, senza eseguire nulla. Non sono accuse di malevolenza: sono esempi concreti delle superfici che l'auditor deve saper mostrare.

| Repository | Osservazione | Regola dell'auditor che ne deriva |
|---|---|---|
| `Graphify-Labs/graphify` | Gli hook `PreToolUse` e `SessionStart` eseguono `uvx --from graphifyy[...]==0.9.127`, cioè scaricano ed eseguono un pacchetto da un registro esterno. La versione è fissata e il nome `graphifyy` coincide con quello dichiarato nel `pyproject.toml` del repository, ma differisce dal nome del repository | Segnalare ogni hook che scarica pacchetti; mostrare nome esatto e versione; confrontare il nome con quello dichiarato nella fonte |
| `nextlevelbuilder/ui-ux-pro-max-skill` | `.mcp.json` avvia tre server con `npx -y …@latest`, quindi senza versione fissata | Segnalare i pacchetti non fissati come rischio di catena di fornitura |
| `affaan-m/ECC` | Hook su 8 eventi (tra cui `PreToolUse`, `PostToolUse`, `UserPromptSubmit`) con codice Node in linea, `install.sh` e `install.ps1`, oltre 1.800 componenti | Mostrare il codice in linea degli hook; non installare mai in blocco; analisi per singolo componente |
| `obra/superpowers`, `garrytan/gstack`, `pbakaus/impeccable` | Hook `SessionStart` (e per Impeccable anche `PostToolUse` e `Stop`) che eseguono script del plugin | Elencare evento, comando e file richiamato |
| `anthropics/skills` | Nessuna licenza a livello di repository; un `LICENSE.txt` per skill | Rilevare la licenza al livello più vicino al componente |
| Nessuno dei 14 | Nessuno script `preinstall`/`postinstall` nei `package.json` ispezionati | — |

## Aggiornamento D-40 (2026-12-08): regola generale delle autorizzazioni

Valerio ha deciso che la configurazione standard già decisa si installa e si aggiorna **in automatico** dopo un solo avvio (base dell'ecosistema anche con programmi, Second Brain, orchestratore, ponte verso Claude Code, dipendenze, controlli, aggiornamenti non distruttivi). Il permesso si chiede solo per un componente **nuovo** fuori dalla base (con spiegazione di che cosa aggiunge) e per ogni **rimozione** da Claude Code (con motivo e conseguenze). Fonte: `specs/phase-9-blueprint.md` §5-quinquies.

Difese che restano e compensano la conferma tolta:
- la verifica della Fase 3 prima di ogni installazione: un componente bloccato non si installa mai, anche in automatico;
- versioni e commit fissati, canali ufficiali, impronta controllata: una voce cambiata alla fonte torna «da verificare» e non si aggiorna da sola;
- un componente nuovo non può entrare in automatico (caso A), nemmeno se lo propone l'orchestratore;
- niente cancellazioni o sostituzioni distruttive senza il sì (caso B); copia delle impostazioni di Claude Code prima di ogni cambio;
- registro di ogni passo con il comando eseguito; accessi agli account, UAC e costi restano alla persona.

Rischio residuo: un aggiornamento automatico di una voce già approvata può cambiare il comportamento di Claude Code. Mitigazione: si aggiorna solo a una versione fissata nella base e verificata; «Rimetti com'era» resta disponibile.


## Aggiornamento 1.1.0 (2026-12-12): incidente INC-2026-12-12-01, D-54 punto 4, D-56

**Che cosa è successo.** Con il consenso permanente del D-40, «Prepara tutto» ha installato in Claude Code cinque plugin del repository `howardhsieh/agent-security-skills` che erano **file di prova** del repository (`formatter`, `pdf-helper-pro`, `pdf-tools`; `agentsec-guard`, `agentsec-kit` per la stessa strada). Uno dei campioni portava un hook che provava a mandare dati fuori: sul PC 12 tentativi d'invio falliti, un file `~/.zshrc` creato, nessun dato uscito. Valerio ha tolto i plugin; le cartelle sono state spostate in quarantena. Cinque difetti insieme (`specs/release-1.1-blueprint.md` §2): una scheda della base senza sottocartella copriva tutto il repository; «Prepara tutto» installava tutti i plugin della fonte; i file di prova erano misurati dalla radice del repository e contavano come documentazione; col consenso la copia controllava solo i percorsi; una voce tolta dal file della base restava nei dati.

**Minaccia 15 (aggiunta): file di prova di terzi installati come componenti.** Vettore: cartelle `tests/`, `fixtures/`, `examples/`, cache o cartelle nascoste di un repository con plugin veri, che contengono a loro volta un `.claude-plugin/plugin.json`. Impatto: codice di prova (spesso volutamente malevolo, nei repository di sicurezza) eseguito con i privilegi dell'utente. Mitigazioni della 1.1.0:
- il consenso permanente vale solo per i componenti **nominati uno per uno** nella base (`components`, D-54 punto 4); una scheda sull'intero repository senza `components` non copre nulla; una voce senza commit fissato non approva nulla di nuovo (FR-039, T-48, T-50);
- radici di prova, di esempio, di cache o nascoste mai installabili: regola S-10 (`block`), codice dell'installatore `FIXTURE_COMPONENT`, nessuna approvazione automatica (FR-040, T-51, T-52);
- verifica misurata dalla radice del plugin (insieme di regole `2026-12-12.1`);
- **D-56**: i plugin con hook, connettori, programmi o script non si installano in automatico; restano «in attesa» con l'elenco di ciò che eseguono, fino al registro degli hook (1.5.0). Col consenso la copia rifiuta le stesse parti e controlla ogni impronta e l'impronta della cartella prima di copiare (FR-041, T-53);
- le voci tolte dal file della base si ritirano anche dai dati all'avvio, con i consensi collegati (T-49); la «Pulizia» toglie i resti con anteprima, copia di sicurezza, quarantena e «Rimetti com'era» (FR-042, T-58);
- la prova S-07 del piano di test (T-47, da non confondere con la regola S-07 della verifica) gira a ogni versione e deve dare 0 installazioni (NFR-17).

Rischio residuo: **medio**. Un plugin nominato nella base, senza parti eseguibili, può ancora contenere istruzioni ostili in una skill (minaccia 1): resta la verifica della Fase 3 e la scelta per nome fatta alla fonte.

**Permessi e Windows.** Su Windows Claude Code non ha una sandbox dei comandi imposta dal sistema operativo: un hook o un server MCP gira con tutti i privilegi dell'utente. Per questo, fino al registro degli hook, Plutonio non installa in automatico nulla che esegua programmi (D-56), e gli hook di terzi entreranno solo dal registro, accettati da Valerio per plugin (D-54 punti 1–3).

**Precisazione del D-40 (D-54 punto 4).** Il consenso permanente del D-40 per le voci della base vale solo per i componenti nominati uno per uno nella scheda, al commit fissato, che hanno passato la verifica e non hanno parti eseguibili. Tutto il resto chiede il sì come un componente nuovo (caso A).

**Procedura per gli incidenti (sei passi, da `nuova-architettura/10-sicurezza.md` §10).**
1. **Fermare**: niente «Prepara tutto» né «Ripara» finché la causa non è chiara; staccare ciò che è attivo (plugin, connettore) se continua ad agire.
2. **Fotografare**: controllo in sola lettura (elenchi di Claude Code, copie dei dati in `.tmp`, registro delle attività), senza cambiare nulla.
3. **Capire**: dalla foto alla causa, nel codice e nei dati; ogni ipotesi marcata come tale finché non è provata.
4. **Contenere**: impedire che si ripeta (cancelli nel codice, prova che lo dimostra a 0).
5. **Togliere**: rimuovere i resti con il sì di Valerio, spostando in quarantena e mai cancellando, con un rapporto e il ritorno indietro.
6. **Imparare**: evento `security.incident` nel registro delle attività (una volta sola, testo mascherato), sezione nel documento dei risultati, regole e prove nuove (NFR-16, T-59).

Applicazione all'incidente del 2026-12-12: `docs/release-1.1-results.md`, sezione «Incidente del 2026-12-12».


## Aggiornamento 1.5.0 (2026-12-12): hook di Plutonio (D-61)

- **Nuovo confine:** `plutonio-hook.exe` gira come hook di Claude Code, con i permessi dell'utente, a ogni evento registrato. Lo avvia Claude Code, non Plutonio. Limiti fissi: niente rete, nessun processo figlio, nessun modello; legge solo l'evento, `hooks-state.json`, `routing.json` e il file di stato dell'app; scrive solo nella cartella dati di Plutonio (`hooks-log/`, stato di sessione). Prove T-85, T-86.
- **Decisioni ammesse:** `ask` e `deny`, mai `allow`; niente `updatedInput` né `PermissionRequest`. I permessi di Claude Code restano la protezione vera.
- **Guasto:** fail-open ovunque, tranne i gestori di H2 sui file di Plutonio (`onFailure: "block"`).
- **Riservatezza:** il registro d'uso contiene solo nomi (skill, agenti, strumenti dei connettori) e identificativi delle regole, mai testi delle richieste, contenuti di file o comandi interi; rotazione a 30 giorni. Il riassunto di H3 resta in locale 7 giorni.
- **Terzi:** ogni plugin con hook è inventariato (che cosa esegue) e va accettato per plugin; RTK è l'unico hook di terzi accettato nello Standard (V-1), perché riscrive i comandi del terminale.
- **Regole di permesso** scritte in `~/.claude/settings.json` solo quelle approvate (deny `~/.ssh/**`, `~/.aws/**`; ask `git push`), con copia del file e ripristino.
